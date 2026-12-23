//! `suzatary measure`: the level of each situation `[[measures]]` declares, read from its source
//! and written as the actor `measure`.

mod inputs;

use std::path::Path;

use anyhow::Context as _;
use inputs::{Failed, Github};
use prodrome_data::instant::Instant;
use prodrome_data::literal::ProdromeError;
use prodrome_data::policy::Untrusted;
use suzatary_api::authored::{self, Levelling};
use suzatary_base::capability::Clock as _;
use suzatary_inbox::situations::Situation;
use suzatary_io_local::clock::SystemClock;
use suzatary_plan::came_true::{CameTrue, DEFAULT_AFTER, Window as Moves};
use suzatary_plan::ledger::Ledger;
use suzatary_plan::measured::{self, Reading, Source, Unanchored, Unread, Window};
use suzatary_record::level::Level;
use suzatary_record::record::Sides;
use suzatary_secretary::secretary::conditions::{self, Verdict};
use suzatary_secretary::secretary::keep::{Evidence, OnClosed};
use suzatary_signatures::believed::ChainSides as _;

use super::todo::{named, written_by};
use crate::instance::{Instance, Measure};
use suzatary_plan::measured::ACTOR;

/// Why a situation was left as it was.
#[derive(Debug, thiserror::Error)]
enum Unset {
    #[error("the store holds no situation of that key")]
    NotASituation,
    #[error("{0}")]
    NoLevel(String),
    #[error(transparent)]
    Unanchored(#[from] Unanchored),
    #[error(transparent)]
    Unread(#[from] Unread),
    #[error(transparent)]
    Input(#[from] Failed),
    #[error(transparent)]
    Store(#[from] ProdromeError),
}

pub fn run(path: &Path) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    if instance.measures.is_empty() {
        return Ok(());
    }
    let window_end = chrono::Utc::now().timestamp();
    // Widest window first, so that the one fetch of each listing covers every measure.
    let mut measures: Vec<&Measure> = instance.measures.iter().collect();
    measures.sort_by_key(|measure| std::cmp::Reverse(measure.window_days));
    let mut github = Github::new();
    for measure in measures {
        let at = format!("{}/{}", measure.store.as_str(), measure.situation);
        match set(&instance, &mut github, measure, window_end)? {
            Ok(reason) => {
                println!("{at}: {reason}");
                keep(&instance, measure, None)?;
            }
            Err(unset) => {
                println!("{at}: not set, {unset}");
                keep(&instance, measure, Some(&unset))?;
            }
        }
    }
    Ok(())
}

/// The situation set to the level of its reading, with the reason written; or why nothing was
/// written.
fn set(
    instance: &Instance,
    github: &mut Github,
    measure: &Measure,
    window_end: i64,
) -> anyhow::Result<Result<String, Unset>> {
    let chain = instance.chain(Some(measure.store.as_str()))?;
    let keys = &instance.signers();
    let actor = named(chain, Some(ACTOR))?;
    let sides = super::todo::writer(chain, keys, &actor)?
        .sides()
        .context("reading the chain")?;
    let Some(before) =
        suzatary_todo::todos::current(&sides.0, SystemClock.now(), &measure.situation)
            .filter(|before| before.payload.is_situation())
    else {
        return Ok(Err(Unset::NotASituation));
    };
    let window = Window {
        end: window_end,
        days: measure.window_days.get(),
    };
    let reading = match read(github, &chain.policy.untrusted, &sides, measure, window) {
        Ok(reading) => reading,
        Err(unset) => return Ok(Err(unset)),
    };
    let reason = before.payload.rationale.join(" ");
    let wrote =
        match measured::written(reading, measure.window_days.get(), &measure.source, &reason) {
            Ok(wrote) => wrote,
            Err(unanchored) => return Ok(Err(unanchored.into())),
        };
    let level =
        Level::new(wrote.level).map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    let held = Situation::read(
        &sides,
        &before.todo,
        SystemClock.now(),
        &chain.policy.untrusted,
    )
    .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    if let Some(Err(refusal)) = held.map(|held| held.at_level(&level)) {
        return Ok(Err(Unset::NoLevel(refusal.message().to_owned())));
    }
    written_by(chain, keys, &actor, |sides, now| {
        authored::set_level(
            sides,
            &Levelling {
                todo: measure.situation.clone(),
                level: level.clone(),
                why: wrote.reason.clone(),
            },
            now,
            &actor,
            super::todo::writing(instance, chain),
            &suzatary_io_typeset::typeset::Closed::this_binary(),
        )
    })?;
    Ok(Ok(wrote.reason))
}

/// The reading `measure` declares, from the inputs it names.
fn read(
    github: &mut Github,
    untrusted: &Untrusted,
    sides: &Sides,
    measure: &Measure,
    window: Window,
) -> Result<Reading, Unset> {
    Ok(match &measure.source {
        Source::MergedPerDay { repository } => {
            measured::merged_per_day(&github.merges(repository, window)?, window)
        }
        Source::FirstCommitToMerge { repository } => measured::first_commit_to_merge(
            &github.merges(repository, window)?,
            &github.commits(repository, window)?,
            window,
        )?,
        Source::MergeToLive {
            repository,
            deploy_log,
        } => measured::merge_to_live(
            &github.merges(repository, window)?,
            &inputs::live_log(deploy_log)?,
            window,
        )?,
        Source::NoSendBack { repository, marker } => measured::no_send_back(
            &github.merges(repository, window)?,
            &github.commits(repository, window)?,
            &github.comments(repository, window)?,
            marker,
            window,
        )?,
        Source::GatesWithin20m {
            repository,
            workflow,
        } => measured::gates_within_20m(&github.runs(repository, workflow, window)?, window)?,
        Source::GreenNights {
            repository,
            workflow,
        } => measured::green_nights(&github.runs(repository, workflow, window)?, window),
        Source::RedsFromChange {
            repository,
            workflow,
        } => measured::reds_from_change(&github.runs(repository, workflow, window)?, window)?,
        Source::MovesComeTrue {} => measured::moves_come_true(&moves(sides, untrusted, window)?)?,
    })
}

/// The links read in the `window.days` before `window.end`: those of actions closed in the days
/// before that and a week more, read a week after each close.
fn moves(sides: &Sides, untrusted: &Untrusted, window: Window) -> Result<CameTrue, ProdromeError> {
    let until =
        chrono::DateTime::from_timestamp(window.end, 0).map_or(Instant::MAX, |end| end.naive_utc());
    let days = i64::from(window.days) + i64::from(DEFAULT_AFTER.get());
    let moves = Moves {
        from: until
            .checked_sub_signed(chrono::Duration::days(days))
            .unwrap_or(Instant::MIN),
        until,
        after: DEFAULT_AFTER,
    };
    let ledger = Ledger::of(sides, moves.from, until, untrusted)?;
    Ok(CameTrue::of(&ledger, moves))
}

/// The upkeep chain's row of `measure` kept true to this run: broken while its level cannot be
/// set.
fn keep(instance: &Instance, measure: &Measure, unset: Option<&Unset>) -> anyhow::Result<()> {
    let at = format!("{}/{}", measure.store.as_str(), measure.situation);
    let id = format!(
        "measure{}{}",
        measure.store.as_str().replace('-', ""),
        measure.situation
    );
    let verdict = unset.map_or(Verdict::Holds, |unset| {
        Verdict::Broken(Evidence::plain(
            &format!("The measuring job did not set {at}: {unset}."),
            "A level the job cannot read is left as it was, and nobody sees why unless this \
             says so.",
            None,
        ))
    });
    super::secretary::keep(
        instance,
        &conditions::Reading {
            read: format!("The measuring job set {at}."),
            said: [(id, verdict)].into(),
            cleared: Vec::new(),
        },
        OnClosed::Reopens,
    )
}
