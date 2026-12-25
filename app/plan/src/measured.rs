//! A measured situation's level: the reading a source gives, and the anchors that turn it into a
//! level.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use prodrome_data::topo::reach;
use serde::{Deserialize, Serialize};
use suzatary_base::repo_ids::RepoName;

use crate::came_true::CameTrue;

/// The actor a measured level is written as.
pub const ACTOR: &str = "measure";

/// What `gate.yml`'s `run-name` puts before the title of a draft's run.
pub const DRAFT_RUN: &str = "draft lanes: ";

/// A source and what it reads, as a declaration spells it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "source", deny_unknown_fields)]
pub enum Source {
    /// Merged pull requests a day.
    #[serde(rename = "github.merged_per_day")]
    MergedPerDay { repository: RepoName },
    /// Median hours from a pull request's first commit to its merge.
    #[serde(rename = "github.first_commit_to_merge")]
    FirstCommitToMerge { repository: RepoName },
    /// Median hours from a merge to its live deploy.
    #[serde(rename = "deploy.merge_to_live")]
    MergeToLive {
        repository: RepoName,
        deploy_log: PathBuf,
    },
    /// Share of merged pull requests that no send-back preceded. `marker` ends a reviewer's comment.
    #[serde(rename = "github.no_send_back")]
    NoSendBack {
        repository: RepoName,
        marker: Marker,
    },
    /// Share of the green gates of pull requests that ended within 20 minutes.
    #[serde(rename = "github.gates_within_20m")]
    GatesWithin20m {
        repository: RepoName,
        workflow: String,
    },
    /// Number of days with a green scheduled run.
    #[serde(rename = "github.green_nights")]
    GreenNights {
        repository: RepoName,
        workflow: String,
    },
    /// Share of red gate runs that the change caused.
    #[serde(rename = "github.reds_from_change")]
    RedsFromChange {
        repository: RepoName,
        workflow: String,
    },
    /// Share of the moves of actions closed in the window that came true, among those known.
    // Braces, so that serde refuses another source's field here too.
    #[serde(rename = "store.moves_come_true")]
    MovesComeTrue {},
}

impl Source {
    /// The name a declaration and a reason give it.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Source::MergedPerDay { .. } => "github.merged_per_day",
            Source::FirstCommitToMerge { .. } => "github.first_commit_to_merge",
            Source::MergeToLive { .. } => "deploy.merge_to_live",
            Source::NoSendBack { .. } => "github.no_send_back",
            Source::GatesWithin20m { .. } => "github.gates_within_20m",
            Source::GreenNights { .. } => "github.green_nights",
            Source::RedsFromChange { .. } => "github.reds_from_change",
            Source::MovesComeTrue {} => "store.moves_come_true",
        }
    }
}

/// The text that ends a reviewer's comment. It is not empty, which would mark every comment.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Marker(String);

impl TryFrom<String> for Marker {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Marker, Self::Error> {
        if text.trim().is_empty() {
            Err("a marker is not empty")
        } else {
            Ok(Marker(text))
        }
    }
}

impl From<Marker> for String {
    fn from(marker: Marker) -> String {
        marker.0
    }
}

/// A number a source read. It is finite, so [`calibrate`] is total.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading(f64);

impl Reading {
    /// The number, or none for NaN and the infinities.
    #[must_use]
    pub fn new(value: f64) -> Option<Reading> {
        value.is_finite().then_some(Reading(value))
    }

    #[must_use]
    pub fn value(self) -> f64 {
        self.0
    }
}

/// Why a source has no number to give. A missing reading is never written as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unread {
    #[error("no pull request merged in the window has commits of its own in the listing")]
    NoneWalked,
    #[error("no pull request merged in the window has a live line")]
    NoneLive,
    #[error("no pull request gate was green in the window")]
    NoGreenGates,
    #[error("no gate run was red in the window")]
    NoReds,
    #[error("no move of an action closed in the window is known yet")]
    NoMovesKnown,
}

/// The two readings that fix a level's scale: `r1` is the reading at the level 0.1, `r9` the
/// reading at 0.9. They differ, and `r9` may be the smaller (lower is better).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchors {
    r1: f64,
    r9: f64,
}

/// Why a reason gives no anchors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unanchored {
    #[error("the reason holds no `anchors <r1> = 0.1, <r9> = 0.9` line")]
    NoLine,
    #[error("the anchors are not two different numbers")]
    NotTwo,
}

impl Anchors {
    /// # Errors
    /// The two readings are equal or not finite.
    pub fn new(r1: f64, r9: f64) -> Result<Anchors, Unanchored> {
        if r1.is_finite() && r9.is_finite() && r1.total_cmp(&r9).is_ne() {
            Ok(Anchors { r1, r9 })
        } else {
            Err(Unanchored::NotTwo)
        }
    }

    /// The anchors of the last `anchors` line in `reason`.
    ///
    /// # Errors
    /// The reason holds no such line, or its readings are not two different numbers.
    pub fn in_reason(reason: &str) -> Result<Anchors, Unanchored> {
        let line =
            &reason[reason.rfind("anchors ").ok_or(Unanchored::NoLine)? + "anchors ".len()..];
        let (first, rest) = line.split_once(" = 0.1, ").ok_or(Unanchored::NoLine)?;
        let (second, _) = rest.split_once(" = 0.9").ok_or(Unanchored::NoLine)?;
        let number = |text: &str| text.trim().parse::<f64>().map_err(|_| Unanchored::NotTwo);
        Anchors::new(number(first)?, number(second)?)
    }
}

impl std::fmt::Display for Anchors {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "anchors {} = 0.1, {} = 0.9", self.r1, self.r9)
    }
}

/// The level of `reading`: 0.1 at `r1`, 0.9 at `r9`, straight between and beyond, held to `[0, 1]`.
#[must_use]
pub fn calibrate(reading: Reading, anchors: &Anchors) -> f64 {
    let Anchors { r1, r9 } = *anchors;
    (0.1 + 0.8 * (reading.0 - r1) / (r9 - r1)).clamp(0.0, 1.0)
}

/// A level and the reason that carries its rule.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub level: f64,
    pub reason: String,
}

/// The level of `reading` under the anchors of `in_force`, the reason now in force, and the
/// reason that keeps those anchors for the next run.
///
/// # Errors
/// `in_force` holds no anchors.
pub fn written(
    reading: Reading,
    days: u32,
    source: &Source,
    in_force: &str,
) -> Result<Written, Unanchored> {
    let anchors = Anchors::in_reason(in_force)?;
    Ok(Written {
        level: calibrate(reading, &anchors),
        reason: format!(
            "measured: {:.2} over {days} days from {}; {anchors}",
            reading.0,
            source.name()
        ),
    })
}

/// The days a reading covers, ending at `end` (epoch seconds).
#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub end: i64,
    pub days: u32,
}

const DAY: i64 = 86_400;
const HOUR: f64 = 3_600.0;

#[expect(clippy::cast_precision_loss, reason = "a count far below 2^53")]
fn count(n: usize) -> f64 {
    n as f64
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a span of seconds far below 2^53"
)]
fn seconds(n: i64) -> f64 {
    n as f64
}

impl Window {
    fn holds(self, at: i64) -> bool {
        at <= self.end && at > self.end - i64::from(self.days) * DAY
    }
}

/// A pull request's merge, with its number and the commit that merged it.
#[derive(Debug, Clone)]
pub struct Merge {
    pub number: u64,
    pub at: i64,
    pub commit: String,
}

/// A commit's parents and author date.
#[derive(Debug, Clone)]
pub struct Commit {
    pub parents: Vec<String>,
    pub at: i64,
}

/// The listed commits, by hash. A listing starts at a date, so a parent may be absent.
pub type Commits = BTreeMap<String, Commit>;

/// An issue comment on a pull request.
#[derive(Debug, Clone)]
pub struct Comment {
    pub number: u64,
    pub at: i64,
    pub body: String,
}

/// A line of a log: what happened to a pull request, and when.
#[derive(Debug, Clone, Copy)]
pub struct Logged {
    pub number: u64,
    pub at: i64,
}

/// A run of the whole of a gate workflow on a commit. A draft's run, of its quick lanes alone, is
/// none.
#[derive(Debug, Clone)]
pub struct Run {
    pub sha: String,
    /// When the run was created, which a second attempt keeps.
    pub at: i64,
    pub event: Event,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    PullRequest,
    Schedule,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Green { ended: i64, attempts: u32 },
    Red,
    Unfinished,
}

/// The listed commits that `from` reaches and `without` does not hold.
fn reached<'a>(commits: &'a Commits, from: &'a str, without: &BTreeSet<&str>) -> BTreeSet<&'a str> {
    let listed = |sha: &&str| commits.contains_key(*sha) && !without.contains(sha);
    reach(Some(from).filter(listed), |sha| {
        let parents = commits
            .get(*sha)
            .into_iter()
            .flat_map(|commit| &commit.parents);
        parents.map(String::as_str).filter(listed)
    })
}

/// The commits a pull request brought: those that its merge's second parent reaches and the first
/// does not. None for a merge commit that is not listed or does not have two parents, and for one
/// with no such commit listed.
///
/// A commit older than the listing is absent, so its pull request reads as younger than it is.
#[must_use]
pub fn own_commits<'a>(commits: &'a Commits, merge: &str) -> Option<Vec<&'a Commit>> {
    let [first, second] = commits.get(merge)?.parents.as_slice() else {
        return None;
    };
    let master = reached(commits, first, &BTreeSet::new());
    let own: Vec<&Commit> = reached(commits, second, &master)
        .into_iter()
        .filter_map(|sha| commits.get(sha))
        .collect();
    (!own.is_empty()).then_some(own)
}

fn within(merges: &[Merge], window: Window) -> impl Iterator<Item = &Merge> {
    merges.iter().filter(move |merge| window.holds(merge.at))
}

/// Merged pull requests a day.
/// A window with no merge reads 0.
#[must_use]
pub fn merged_per_day(merges: &[Merge], window: Window) -> Reading {
    Reading(count(within(merges, window).count()) / f64::from(window.days))
}

/// Median hours from the first commit of a pull request to its merge.
///
/// # Errors
/// No pull request merged in the window has commits of its own.
pub fn first_commit_to_merge(
    merges: &[Merge],
    commits: &Commits,
    window: Window,
) -> Result<Reading, Unread> {
    let firsts: Vec<Logged> = within(merges, window)
        .filter_map(|merge| {
            let at = own_commits(commits, &merge.commit)?
                .iter()
                .map(|commit| commit.at)
                .min()?;
            Some(Logged {
                number: merge.number,
                at,
            })
        })
        .collect();
    median_gap(merges, &firsts, window, |merge, first| merge.at - first.at)
        .ok_or(Unread::NoneWalked)
}

/// Median hours from the merge to the live line.
///
/// # Errors
/// No merged pull request of the window has a live line.
pub fn merge_to_live(
    merges: &[Merge],
    lives: &[Logged],
    window: Window,
) -> Result<Reading, Unread> {
    median_gap(merges, lives, window, |merge, line| line.at - merge.at).ok_or(Unread::NoneLive)
}

/// The median, in hours, of `gap` over each merge of the window and its line in `log`.
fn median_gap(
    merges: &[Merge],
    log: &[Logged],
    window: Window,
    gap: impl Fn(&Merge, &Logged) -> i64,
) -> Option<Reading> {
    let mut hours: Vec<f64> = within(merges, window)
        .filter_map(|merge| {
            let line = log.iter().find(|line| line.number == merge.number)?;
            Some(seconds(gap(merge, line)) / HOUR)
        })
        .collect();
    hours.sort_by(f64::total_cmp);
    let middle = hours.len() / 2;
    let median = match hours.len() {
        0 => return None,
        n if n % 2 == 1 => hours[middle],
        _ => f64::midpoint(hours[middle - 1], hours[middle]),
    };
    Some(Reading(median))
}

/// Share of the pull requests merged in the window that were not sent back. A pull request was
/// sent back if a marked comment before its merge has a later commit of its own that is not a
/// merge: a merge of master answers no comment.
///
/// # Errors
/// No pull request merged in the window has commits of its own.
pub fn no_send_back(
    merges: &[Merge],
    commits: &Commits,
    comments: &[Comment],
    marker: &Marker,
    window: Window,
) -> Result<Reading, Unread> {
    let sent_back: Vec<bool> = within(merges, window)
        .filter_map(|merge| {
            let own = own_commits(commits, &merge.commit)?;
            Some(comments.iter().any(|comment| {
                comment.number == merge.number
                    && comment.at <= merge.at
                    && comment.body.trim_end().ends_with(&marker.0)
                    && (own.iter())
                        .any(|commit| commit.parents.len() == 1 && commit.at > comment.at)
            }))
        })
        .collect();
    if sent_back.is_empty() {
        return Err(Unread::NoneWalked);
    }
    let clean = sent_back.iter().filter(|back| !**back).count();
    Ok(Reading(count(clean) / count(sent_back.len())))
}

const QUICK: i64 = 20 * 60;

/// Share of the green pull request runs created in the window that ended within 20 minutes of
/// their creation. A run started again keeps its creation, so the wait for the second attempt
/// counts.
///
/// # Errors
/// No pull request run of the window was green.
pub fn gates_within_20m(runs: &[Run], window: Window) -> Result<Reading, Unread> {
    let quick: Vec<bool> = (runs.iter())
        .filter(|run| window.holds(run.at) && run.event == Event::PullRequest)
        .filter_map(|run| match run.outcome {
            Outcome::Green { ended, .. } => Some(ended - run.at <= QUICK),
            Outcome::Red | Outcome::Unfinished => None,
        })
        .collect();
    if quick.is_empty() {
        return Err(Unread::NoGreenGates);
    }
    let fast = quick.iter().filter(|quick| **quick).count();
    Ok(Reading(count(fast) / count(quick.len())))
}

/// Number of days (UTC) in the window with a green scheduled run.
#[must_use]
pub fn green_nights(runs: &[Run], window: Window) -> Reading {
    let nights: BTreeSet<i64> = (runs.iter())
        .filter(|run| window.holds(run.at) && run.event == Event::Schedule)
        .filter(|run| matches!(run.outcome, Outcome::Green { .. }))
        .map(|run| run.at.div_euclid(DAY))
        .collect();
    Reading(count(nights.len()))
}

/// Share of the red gates that the change caused: red runs on a commit that no run passed, over
/// the red runs and the green runs that took more than one attempt.
///
/// GitHub keeps one run for all attempts, so a run that a second attempt cured reads as green.
/// Each green run with more than one attempt therefore counts as a cured red. That also counts the
/// few whose earlier attempt was green or cancelled.
///
/// # Errors
/// No gate of the window was red.
pub fn reds_from_change(runs: &[Run], window: Window) -> Result<Reading, Unread> {
    let seen: Vec<&Run> = runs.iter().filter(|run| window.holds(run.at)).collect();
    let passed: BTreeSet<&str> = (seen.iter())
        .filter(|run| matches!(run.outcome, Outcome::Green { .. }))
        .map(|run| run.sha.as_str())
        .collect();
    let (mut reds, mut stayed) = (0, 0);
    for run in &seen {
        match run.outcome {
            Outcome::Red => {
                reds += 1;
                stayed += usize::from(!passed.contains(run.sha.as_str()));
            }
            Outcome::Green { attempts, .. } => reds += usize::from(attempts > 1),
            Outcome::Unfinished => {}
        }
    }
    if reds == 0 {
        return Err(Unread::NoReds);
    }
    Ok(Reading(count(stayed) / count(reds)))
}

/// Share of the known claims that came true.
///
/// # Errors
/// No claim is known: none was made, or no judgment of its goal was written since.
pub fn moves_come_true(came: &CameTrue) -> Result<Reading, Unread> {
    came.overall()
        .share()
        .and_then(Reading::new)
        .ok_or(Unread::NoMovesKnown)
}
