//! `suzatary measure`: the level of each situation `[[measures]]` declares, read from its source
//! and written as the actor `measure`.

mod inputs;

use std::path::Path;

use anyhow::Context as _;
use inputs::{Failed, Github};
use suzatary_api::authored::{self, Levelling};
use suzatary_base::capability::Clock as _;
use suzatary_io_local::clock::SystemClock;
use suzatary_plan::measured::{self, Reading, Unanchored, Unread, Window};
use suzatary_record::level::Level;
use suzatary_record::role::Role;
use suzatary_record::todo::TodoFields;
use suzatary_signatures::believed::ChainSides as _;

use super::todo::{Added, filed_on_upkeep, named, written_by};
use crate::instance::measures::ACTOR;
use crate::instance::{Instance, Measure, Reads};

/// The secret that reads GitHub, resolved by its name.
const TOKEN: &str = "SUZATARY_MEASURE_TOKEN";

/// Why a situation was left as it was.
#[derive(Debug, thiserror::Error)]
enum Unset {
    #[error("the store holds no situation of that key")]
    NotASituation,
    #[error(transparent)]
    Unanchored(#[from] Unanchored),
    #[error(transparent)]
    Unread(#[from] Unread),
    #[error(transparent)]
    Input(#[from] Failed),
}

pub fn run(path: &Path) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    if instance.measures.is_empty() {
        return Ok(());
    }
    let token = (instance.secrets())
        .get(TOKEN, "the daily measuring job reading GitHub")
        .context("resolving the measuring job's GitHub token")?
        .with_context(|| format!("{TOKEN} does not resolve on this box"))?;
    let github = Github::new(token);
    let window_end = chrono::Utc::now().timestamp();
    for measure in &instance.measures {
        let at = format!("{}/{}", measure.store.as_str(), measure.situation);
        match set(&instance, &github, measure, window_end)? {
            Ok(reason) => println!("{at}: {reason}"),
            Err(unset) => {
                println!("{at}: not set, {unset}");
                file(&instance, measure, &unset)?;
            }
        }
    }
    Ok(())
}

/// The situation set to the level of its reading, with the reason written; or why nothing was
/// written.
fn set(
    instance: &Instance,
    github: &Github,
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
            .filter(|before| before.payload.role() == Role::Situation)
    else {
        return Ok(Err(Unset::NotASituation));
    };
    let window = Window {
        end: window_end,
        days: measure.window_days,
    };
    let reading = match read(github, measure, window) {
        Ok(reading) => reading,
        Err(unset) => return Ok(Err(unset)),
    };
    let reason = before.payload.rationale.join(" ");
    let wrote = match measured::written(
        reading,
        measure.window_days,
        measure.reads.source(),
        &reason,
    ) {
        Ok(wrote) => wrote,
        Err(unanchored) => return Ok(Err(unanchored.into())),
    };
    let level =
        Level::new(wrote.level).map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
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
fn read(github: &Github, measure: &Measure, window: Window) -> Result<Reading, Unset> {
    let repo = &measure.repository;
    Ok(match &measure.reads {
        Reads::MergedPerDay => measured::merged_per_day(&github.merges(repo, window)?, window),
        Reads::LaunchToMerge { reviewer_log } => measured::launch_to_merge(
            &github.merges(repo, window)?,
            &inputs::log(reviewer_log, "launch")?,
            window,
        )?,
        Reads::MergeToLive { deploy_log } => measured::merge_to_live(
            &github.merges(repo, window)?,
            &inputs::log(deploy_log, "live")?,
            window,
        )?,
        Reads::NoSendBack { reviewer_log } => measured::no_send_back(
            &github.merges(repo, window)?,
            &inputs::log(reviewer_log, "sendback")?,
            window,
        )?,
        Reads::RedsFromChange => measured::reds_from_change(&github.runs(repo, window)?, window)?,
    })
}

/// File the refusal on the upkeep chain, once for each situation: a todo filed by an earlier run
/// stands.
fn file(instance: &Instance, measure: &Measure, unset: &Unset) -> anyhow::Result<()> {
    let at = format!("{}/{}", measure.store.as_str(), measure.situation);
    let id = format!(
        "measure{}{}",
        measure.store.as_str().replace('-', ""),
        measure.situation
    );
    let fields = TodoFields {
        body: format!("The measuring job did not set {at}: {unset}."),
        rationale: "A level the job cannot read is left as it was, and nobody sees why unless \
                    this says so."
            .to_owned(),
        kind: "todo".to_owned(),
        category: String::new(),
        price: None,
        detail: String::new(),
        waiting_on: String::new(),
    };
    match filed_on_upkeep(instance, id, fields)?.1 {
        Added::Filed | Added::Taken(_) => Ok(()),
    }
}
