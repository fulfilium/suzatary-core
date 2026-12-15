//! A measured situation's level: the reading a source gives, and the anchors that turn it into a
//! level.

use serde::{Deserialize, Serialize};

use crate::came_true::CameTrue;

/// The actor a measured level is written as.
pub const ACTOR: &str = "measure";

/// One reading of the contribution component, as a declaration names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Source {
    /// Merged pull requests a day.
    #[serde(rename = "github.merged_per_day")]
    MergedPerDay,
    /// Median hours from a session's launch to its merge.
    #[serde(rename = "reviewer.launch_to_merge")]
    LaunchToMerge,
    /// Median hours from a merge to its live deploy.
    #[serde(rename = "deploy.merge_to_live")]
    MergeToLive,
    /// Share of merged pull requests that no send-back preceded.
    #[serde(rename = "reviewer.no_send_back")]
    NoSendBack,
    /// Share of red gate runs that stayed red on their own commit.
    #[serde(rename = "github.reds_from_change")]
    RedsFromChange,
    /// Share of the moves of actions closed in the window that came true, among those known.
    #[serde(rename = "store.moves_come_true")]
    MovesComeTrue,
}

impl Source {
    /// The name a declaration and a reason give it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Source::MergedPerDay => "github.merged_per_day",
            Source::LaunchToMerge => "reviewer.launch_to_merge",
            Source::MergeToLive => "deploy.merge_to_live",
            Source::NoSendBack => "reviewer.no_send_back",
            Source::RedsFromChange => "github.reds_from_change",
            Source::MovesComeTrue => "store.moves_come_true",
        }
    }

    /// The declaration field that names the log this source reads, or "no log".
    #[must_use]
    pub fn log_field(self) -> &'static str {
        match self {
            Source::MergedPerDay | Source::RedsFromChange | Source::MovesComeTrue => "no log",
            Source::LaunchToMerge | Source::NoSendBack => "reviewer_log",
            Source::MergeToLive => "deploy_log",
        }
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
    #[error("no pull request was merged in the window")]
    NoMerges,
    #[error("no pull request merged in the window has a launch line")]
    NoLaunch,
    #[error("no pull request merged in the window has a live line")]
    NoneLive,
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
    source: Source,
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

/// A pull request's merge, with its number.
#[derive(Debug, Clone, Copy)]
pub struct Merge {
    pub number: u64,
    pub at: i64,
}

/// A line of a log: what happened to a pull request, and when.
#[derive(Debug, Clone, Copy)]
pub struct Logged {
    pub number: u64,
    pub at: i64,
}

/// A gate run on a commit.
#[derive(Debug, Clone)]
pub struct Run {
    pub sha: String,
    pub at: i64,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Green,
    Red,
    Unfinished,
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

/// Median hours from the launch line to the merge, over the pull requests merged in the window
/// that have one.
///
/// # Errors
/// No merged pull request of the window has a launch line.
pub fn launch_to_merge(
    merges: &[Merge],
    launches: &[Logged],
    window: Window,
) -> Result<Reading, Unread> {
    median_gap(merges, launches, window, |merge, line| merge.at - line.at).ok_or(Unread::NoLaunch)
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

/// Share of the pull requests merged in the window that no send-back line precedes.
///
/// # Errors
/// No pull request was merged in the window.
pub fn no_send_back(
    merges: &[Merge],
    send_backs: &[Logged],
    window: Window,
) -> Result<Reading, Unread> {
    let landed: Vec<&Merge> = within(merges, window).collect();
    if landed.is_empty() {
        return Err(Unread::NoMerges);
    }
    let clean = landed
        .iter()
        .filter(|merge| {
            !send_backs
                .iter()
                .any(|line| line.number == merge.number && line.at <= merge.at)
        })
        .count();
    Ok(Reading(count(clean) / count(landed.len())))
}

/// Share of the commits with a red gate run in the window on which no run was green: the red
/// stayed until a new push, so the change caused it and a flake did not.
///
/// # Errors
/// No commit had a red run in the window.
pub fn reds_from_change(runs: &[Run], window: Window) -> Result<Reading, Unread> {
    let seen: Vec<&Run> = runs.iter().filter(|run| window.holds(run.at)).collect();
    let mut red: Vec<&str> = seen
        .iter()
        .filter(|run| run.outcome == Outcome::Red)
        .map(|run| run.sha.as_str())
        .collect();
    red.sort_unstable();
    red.dedup();
    if red.is_empty() {
        return Err(Unread::NoReds);
    }
    let stayed = red
        .iter()
        .filter(|sha| {
            !seen
                .iter()
                .any(|run| run.sha == **sha && run.outcome == Outcome::Green)
        })
        .count();
    Ok(Reading(count(stayed) / count(red.len())))
}

/// Share of the known moves, gains and costs together, that came true.
///
/// # Errors
/// No move is known: none was made, or no level of its situation was written since.
pub fn moves_come_true(came: &CameTrue) -> Result<Reading, Unread> {
    came.overall()
        .pooled()
        .share()
        .and_then(Reading::new)
        .ok_or(Unread::NoMovesKnown)
}
