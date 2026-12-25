//! What a page reads, as typed values: a todo's "Why this number" and the calendar's days.
//!
//! Every datum is a string in the value, read as data, so it is text whatever it spells. The
//! HTML carries classes and no colour, so one render serves both themes.

use prodrome_json::FromJson;
use std::cmp::Ordering;
use std::num::NonZeroU32;

use chrono::{NaiveDateTime, NaiveTime};
use prodrome_data::instant::Instant;
use prodrome_fpl::fpl::{Explanation, Note, Scalar};
use prodrome_fpl::observe::{Observation, Rounding};
use prodrome_reading::groups::{Account, Accounted, Cause, Happened, Located};
use prodrome_term::fpl::{Delta, total_seconds};
use prodrome_term::term::{CurvePoint, KernelF};
use schemars::JsonSchema;
use serde::Serialize;
use suzatary_base::zone::Zone;

use crate::rule::PULLS;

/// What a page shows of a fulfillment: tenths of a percent, to the nearest, so a page's bytes, and
/// the memo that keys a page by them, move only where the observed value does.
pub(crate) const SHOWN: Observation = Observation::new(
    match NonZeroU32::new(1000) {
        Some(levels) => levels,
        None => unreachable!(),
    },
    Rounding::Nearest,
);

/// "62.3%".
fn pct(value: f64) -> String {
    let step = SHOWN.observe(Some(value)).unwrap_or_default();
    format!("{}.{}%", step / 10, step % 10)
}

/// A node's reading: its number, or that it has none, never a number standing in.
fn reads(value: Option<f64>) -> String {
    value.map_or_else(|| "no number".to_owned(), pct)
}

/// The core's explanation of one price, read by its closed shape, so a kind the core gains
/// fails a match here rather than printing its fields.
#[derive(Debug, Clone, PartialEq)]
pub struct Explained(Explanation);

impl Explained {
    #[must_use]
    pub fn of(explanation: Explanation) -> Self {
        Self(explanation)
    }
}

/// Who reads the explanation: the zone its days are in and the titles its todos go by.
#[derive(Clone, Copy)]
struct Reader<'a> {
    zone: Zone,
    titled: &'a dyn Fn(&str) -> String,
}

/// When the first recurrence below `node` was last done, depth first; `None` for a number with
/// no recurrence.
fn pass(z: Zone, node: &Explanation) -> Option<String> {
    match &*node.node {
        KernelF::Recur { .. } => Some(last_done(z, node)),
        _ => parts(node).into_iter().find_map(|(_, kid)| pass(z, kid)),
    }
}

/// A note the core wrote beside a node, by the key it wrote it under.
fn note<'a>(node: &'a Explanation, key: &str) -> Option<&'a Scalar> {
    match node.notes.get(key)? {
        Note::One(scalar) => Some(scalar),
        Note::Many(_) | Note::Maps(_) => None,
    }
}

fn number(node: &Explanation, key: &str) -> Option<f64> {
    match note(node, key)? {
        Scalar::Float(x) => Some(*x),
        #[allow(clippy::cast_precision_loss)]
        Scalar::Int(n) => Some(*n as f64),
        Scalar::Text(_) | Scalar::Bool(_) => None,
    }
}

/// An instant the core noted, which it prints as `fpl::iso`; "" is none.
fn instant(node: &Explanation, key: &str) -> Option<Instant> {
    match note(node, key)? {
        Scalar::Text(t) => NaiveDateTime::parse_from_str(t, "%Y-%m-%dT%H:%M:%S%.f").ok(),
        Scalar::Float(_) | Scalar::Int(_) | Scalar::Bool(_) => None,
    }
}

/// A parameter in [0, 1] as a reader says it: "60%", "12.5%".
fn share(x: f64) -> String {
    let s = format!("{:.1}", x * 100.0);
    format!("{}%", s.strip_suffix(".0").unwrap_or(&s))
}

/// A plain number, "−4", "1.5".
fn plain(x: f64) -> String {
    let s = format!("{:.2}", x.abs());
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if x < 0.0 {
        format!("−{s}")
    } else {
        s.to_owned()
    }
}

/// An instant as a reader says it: "Sep 30, 02:57", or "Sep 30" at midnight.
/// In UTC, the zone every instant on the chain is in.
fn when(z: Zone, t: Instant) -> String {
    let t = z.wall(t);
    if t.time() == NaiveTime::MIN {
        t.format("%b %-d").to_string()
    } else {
        t.format("%b %-d, %H:%M").to_string()
    }
}

/// A deadline as a reader says it: one reached at the owner's midnight is the end of the day
/// before, the day it is due.
fn due(z: Zone, t: Instant) -> String {
    let wall = z.wall(t);
    match wall.date().pred_opt() {
        Some(day) if wall.time() == NaiveTime::MIN => {
            format!("the end of {}", day.format("%b %-d"))
        }
        _ => when(z, t),
    }
}

fn counted(n: f64, one: &str) -> String {
    let s = plain(n);
    if s == "1" {
        format!("1 {one}")
    } else {
        format!("{s} {one}s")
    }
}

/// A span as a reader says it: "40 minutes", "12 hours", "14 days".
fn span(d: Delta) -> String {
    let hours = total_seconds(d).abs() / 3600.0;
    if hours < 1.0 {
        counted((hours * 60.0).round(), "minute")
    } else if hours < 48.0 {
        counted(hours.round(), "hour")
    } else {
        counted((hours / 24.0 * 10.0).round() / 10.0, "day")
    }
}

fn last_done(z: Zone, node: &Explanation) -> String {
    match (instant(node, "tended"), number(node, "agoHours")) {
        (Some(at), Some(ago)) => {
            let days = (ago / 24.0).floor();
            let ago = if days < 1.0 {
                "today".to_owned()
            } else {
                format!("{} ago", counted(days, "day"))
            };
            format!("Last done {}, {ago}.", z.wall(at).format("%b %-d"))
        }
        _ => "Not done yet.".to_owned(),
    }
}

/// Each subterm under the words its slot gives it; "" where the slot is the
/// node's only one and the sentence already says what it is.
fn parts(node: &Explanation) -> Vec<(String, &Explanation)> {
    let one = |kid| vec![(String::new(), kid)];
    match &*node.node {
        KernelF::Flat { .. } | KernelF::Decay { .. } | KernelF::Curve { .. } | KernelF::Absent => {
            Vec::new()
        }
        KernelF::Conj { terms, .. } => numbered("Part", terms.iter()),
        KernelF::Mean { members, .. } => numbered("Part", members.iter().map(|m| &m.term)),
        KernelF::Least { terms } => numbered("Version", terms.iter()),
        KernelF::Offset { term, .. }
        | KernelF::Importance { term, .. }
        | KernelF::Shift { term, .. }
        | KernelF::Within { term, .. }
        | KernelF::Periodic { term, .. } => one(term),
        KernelF::Piecewise(schedule) => parts(schedule.head()),
        KernelF::Gate { gate, body } => vec![
            ("The condition: ".to_owned(), gate),
            ("What waits on it: ".to_owned(), body),
        ],
        KernelF::OffsetBy { delta, term } => vec![
            ("Moved by: ".to_owned(), delta),
            ("What it moves: ".to_owned(), term),
        ],
        KernelF::After { term, pending, .. } => vec![
            ("Once it is done: ".to_owned(), term),
            ("Until then: ".to_owned(), pending),
        ],
        KernelF::Recur { term, pending, .. } => vec![
            ("Since it was last done: ".to_owned(), term),
            ("Until it is first done: ".to_owned(), pending),
        ],
    }
}

fn numbered<'a>(
    what: &str,
    kids: impl Iterator<Item = &'a Explanation>,
) -> Vec<(String, &'a Explanation)> {
    (1..)
        .zip(kids)
        .map(|(n, kid)| (format!("{what} {n}: "), kid))
        .collect()
}

/// A drawn line's points: "80% on Sep 1, then 40% on Oct 1, 09:30 (filing)".
fn through(z: Zone, points: &[CurvePoint]) -> String {
    points
        .iter()
        .map(|pt| {
            let label = if pt.label.is_empty() {
                String::new()
            } else {
                format!(" ({})", pt.label)
            };
            format!("{} on {}{label}", share(pt.value), when(z, pt.at))
        })
        .collect::<Vec<_>>()
        .join(", then ")
}

/// What history says of the todo an `After` waits on.
fn bound(node: &Explanation) -> &'static str {
    match note(node, "bound") {
        Some(Scalar::Text(t)) if t == "completed" => "is done, and this runs from that day",
        Some(Scalar::Text(t)) if t == "cancelled" => {
            "was cancelled, so there is nothing left to do here"
        }
        _ => "is not done yet",
    }
}

/// An `Offset`: the part below, moved toward 0% or 100%.
fn offset_says(v: &str, delta: f64) -> String {
    let (way, to) = if delta < 0.0 {
        ("lowered", "0%")
    } else {
        ("raised", "100%")
    };
    format!(
        "{v}: what is below, {way} {} of the way to {to}.",
        share(delta.abs())
    )
}

/// One node in one plain sentence, its own number first.
fn says(reader: Reader<'_>, node: &Explanation) -> String {
    let z = reader.zone;
    let v = reads(node.value);
    match &*node.node {
        KernelF::Absent => "Nobody has said how urgent this is yet.".to_owned(),
        KernelF::Flat { .. } => format!("{v}, the same whatever the date."),
        KernelF::Decay { end_date, .. } => {
            format!(
                "{v} now, and more urgent each day until {}.",
                due(z, *end_date)
            )
        }
        KernelF::Curve { points } => format!("{v} now, set by date: {}.", through(z, points)),
        KernelF::Least { terms } => format!(
            "{v}. {} versions disagree, and the most urgent one counts until you choose.",
            terms.len()
        ),
        KernelF::Conj { .. } | KernelF::Mean { .. } => format!("{v}. {PULLS}"),
        KernelF::Offset { delta, .. } => offset_says(&v, *delta),
        KernelF::Gate { .. } => {
            format!("{v}. What waits counts only as far as the condition holds.")
        }
        KernelF::Shift { delta, .. } => {
            let at = match delta.cmp(&Delta::zero()) {
                Ordering::Greater => format!("as it will stand in {}", span(*delta)),
                Ordering::Less => format!("as it stood {} earlier", span(*delta)),
                Ordering::Equal => "as it stands now".to_owned(),
            };
            format!("{v}: what is below, {at}.")
        }
        KernelF::Within { window, .. } => {
            let peak = instant(node, "peakAt")
                .map(|t| format!(" It is the most urgent on {}.", when(z, t)))
                .unwrap_or_default();
            format!("{v}: what is below, over the next {}.{peak}", span(*window))
        }
        KernelF::Importance { w, .. } => {
            let how = match w.total_cmp(&1.0) {
                Ordering::Greater => "made more urgent",
                Ordering::Less => "made less urgent",
                Ordering::Equal => "unchanged",
            };
            format!("{v}: what is below, {how}.")
        }
        KernelF::After { event, needs, .. } => {
            let needs = needs
                .map(|n| format!(" It needs {} after that.", span(n)))
                .unwrap_or_default();
            format!(
                "{v}. It waits on “{}”, which {}.{needs}",
                (reader.titled)(&event.to_string()),
                bound(node)
            )
        }
        KernelF::Recur { .. } => format!("{v}. It comes back. {}", last_done(z, node)),
        KernelF::Periodic { period, .. } => {
            let round = instant(node, "cycleStart")
                .map(|t| format!(" This round began {}.", when(z, t)))
                .unwrap_or_default();
            format!("{v}. It comes back every {}.{round}", span(*period))
        }
        KernelF::Piecewise(schedule) => says(reader, schedule.head()),
        KernelF::OffsetBy { .. } => format!("{v}: one part, moved by the other."),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, JsonSchema, ts_rs::TS)]
pub struct Part {
    pub says: String,
    pub parts: Vec<Part>,
}

fn part(reader: Reader<'_>, label: &str, node: &Explanation) -> Part {
    Part {
        says: format!("{label}{}", says(reader, node)),
        parts: parts(node)
            .iter()
            .map(|(label, kid)| part(reader, label, kid))
            .collect(),
    }
}

/// "Why this number": the price in one sentence, then its parts in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, JsonSchema, ts_rs::TS)]
#[serde(tag = "type")]
pub enum Why {
    Unpriced {
        says: String,
    },
    Priced {
        /// The heading, with the price.
        heading: String,
        says: String,
        /// When it was last done, of a todo that comes back.
        pass: Option<String>,
        parts: Vec<Part>,
    },
    /// The plan's level: where it was judged, and the finished todos that moved it since.
    Leveled {
        /// The heading, with the level.
        heading: String,
        says: String,
        steps: Vec<Part>,
    },
}

/// What "Why this number" reads of a todo at an instant: the explanation of its price, or why it
/// has none.
#[derive(Debug, Clone, Copy)]
pub enum Explaining<'a> {
    Tree(&'a Explained),
    /// Leveled by the plan: the number is the level of the account, and the explanation is of the
    /// function that level starts from.
    Planned(&'a Explained, &'a Accounted<Located>),
    /// On a loop, with the Prodrome's sentence for it.
    OnLoop(&'a str),
    Unlinked,
}

/// The function in force: the head of the schedule.
fn head(mut node: &Explanation) -> &Explanation {
    while let KernelF::Piecewise(schedule) = &*node.node {
        node = schedule.head();
    }
    node
}

/// "Why this number" for a todo as `explaining` reads it, its todos named by `titled` and the
/// function of each member of a group given by `explained`.
#[must_use]
pub fn why(
    z: Zone,
    explaining: Explaining<'_>,
    titled: &dyn Fn(&str) -> String,
    explained: &dyn Fn(&Located) -> Option<Explained>,
) -> Why {
    let (Explained(root), account) = match explaining {
        Explaining::Tree(tree) => (tree, None),
        Explaining::Planned(tree, account) => (tree, Some(account)),
        Explaining::OnLoop(text) => {
            return Why::Unpriced {
                says: format!("It has no number: it is {text}."),
            };
        }
        Explaining::Unlinked => {
            return Why::Unpriced {
                says: "Its number depends on a todo that cannot be read, so it has none."
                    .to_owned(),
            };
        }
    };
    if matches!(*root.node, KernelF::Absent) {
        return Why::Unpriced {
            says: "Nobody has said how urgent this is yet.".to_owned(),
        };
    }
    let price = head(root);
    let reader = Reader { zone: z, titled };
    let value = account.map_or(root.value, Accounted::level);
    let heading = format!("Why this number, {}", reads(value));
    match account {
        // Not `says` of the group's own term: its reading holds none of the finished work.
        Some(Accounted::Group { members, .. }) => Why::Leveled {
            heading,
            says: PULLS.to_owned(),
            steps: by_member(reader, members, explained),
        },
        Some(moved @ Accounted::Todo(account)) if moved.moved() => Why::Leveled {
            heading,
            says: judged(reader, account, Some(price)),
            steps: steps(account, titled),
        },
        Some(Accounted::Todo(_)) | None => Why::Priced {
            heading,
            says: says(reader, price),
            pass: pass(z, root),
            parts: parts(price)
                .iter()
                .map(|(label, kid)| part(reader, label, kid))
                .collect(),
        },
    }
}

/// What the level of a todo started from: what its function gives, and the day a person last set
/// it. The steps that moved it follow.
fn judged(
    reader: Reader<'_>,
    account: &Account<Located>,
    function: Option<&Explanation>,
) -> String {
    let moving = function.filter(|node| !matches!(*node.node, KernelF::Flat { .. }));
    let day = account
        .judged
        .map(|at| reader.zone.wall(at).format("%b %-d"));
    let from = reads(account.from);
    let start = match (moving, day) {
        (None, Some(day)) => format!("It was set to {from} on {day}."),
        (None, None) => format!("It started at {from}."),
        (Some(node), Some(day)) => format!("{} It was set on {day}.", says(reader, node)),
        (Some(node), None) => says(reader, node),
    };
    format!("{start} What changed it since:")
}

/// Each todo that changed a level, with the level after it.
fn steps(account: &Account<Located>, titled: &dyn Fn(&str) -> String) -> Vec<Part> {
    account
        .steps
        .iter()
        .map(|Happened { by, cause, level }| {
            let happened = match cause {
                Cause::Done(_) => "done",
                Cause::Missed(_) => "missed",
                Cause::Recurs => "due again",
            };
            Part {
                says: format!(
                    "{}: {happened}, which made it {}.",
                    titled(by.1.as_str()),
                    reads(*level)
                ),
                parts: Vec::new(),
            }
        })
        .collect()
}

/// The members of a group, each with its level and, where finished work moved it, how.
fn by_member(
    reader: Reader<'_>,
    members: &[(Located, Accounted<Located>)],
    explained: &dyn Fn(&Located) -> Option<Explained>,
) -> Vec<Part> {
    members
        .iter()
        .map(|(member, account)| Part {
            says: format!(
                "{}: {}.",
                (reader.titled)(member.1.as_str()),
                reads(account.level())
            ),
            parts: match account {
                Accounted::Todo(own) if account.moved() => {
                    let function = explained(member);
                    vec![Part {
                        says: judged(
                            reader,
                            own,
                            function.as_ref().map(|Explained(root)| head(root)),
                        ),
                        parts: steps(own, reader.titled),
                    }]
                }
                Accounted::Group { members, .. } if account.moved() => {
                    by_member(reader, members, explained)
                }
                Accounted::Todo(_) | Accounted::Group { .. } => Vec::new(),
            },
        })
        .collect()
}

/// The days of the calendar: every title, place and name is data, so a stranger's invite is text
/// whatever it spells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CalendarPage {
    pub days: Vec<CalendarDay>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CalendarDay {
    /// "Monday 5 October".
    pub heading: String,
    pub entries: Vec<CalendarRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CalendarRow {
    /// When, on the owner's clock.
    pub time: String,
    /// Its title, "" for none.
    pub title: String,
    /// Its place, where it has one.
    pub place: Option<String>,
    pub calendar: String,
    /// Its status, as its class.
    pub status: String,
    /// What the reader is told beside it: a status but confirmed, two syncs that disagree.
    pub notes: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    use chrono::Duration;
    use prodrome_fpl::fpl::explained;
    use prodrome_term::fpl::{Env, mk_decay};
    use proptest::prelude::*;

    fn at(s: &str) -> Instant {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").expect("an instant")
    }

    proptest! {
        /// Between an instant and its next change as [`SHOWN`] sees the price, a todo's "Why
        /// this number" is the same value whatever the clock says; at an exact change it is
        /// another.
        #[test]
        fn why_is_the_same_value_until_its_observed_value_moves(
            start in 0.0f64..0.98,
            end in 0.0f64..0.9,
            days in 1i64..30,
            from in 0i64..40 * 24 * 60,
            within in 0.0f64..1.0,
        ) {
            let term = mk_decay(start, end, at("2026-09-30T00:00:00"), Duration::days(days), None)
                .expect("a decay");
            let closed = prodrome_fpl::fpl::Closed::of(&term).expect("closed");
            let env = Env::new();
            let page = |t: Instant| why(Zone::UTC, Explaining::Tree(&Explained::of(explained(&closed, t, &env))), &str::to_owned, &|_| None);
            let t0 = at("2026-09-01T00:00:00") + Duration::minutes(from);
            let next = prodrome_fpl::observe::next_change(&closed, t0, &env, SHOWN);
            let Some(changes) = next.at else {
                prop_assert_eq!(page(t0 + Duration::days(400)), page(t0));
                return Ok(());
            };
            let span = (changes - t0).num_microseconds().expect("a span");
            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
            let t = t0 + Duration::microseconds((within * (span - 1) as f64) as i64);
            prop_assert_eq!(page(t), page(t0));
            prop_assert!(next.exact, "a decay is exact");
            prop_assert_ne!(page(changes), page(t0));
        }
    }
}
