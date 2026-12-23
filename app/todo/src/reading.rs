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

/// A node's reading: its number, or `∅` where it has none, never a number standing in.
fn reads(value: Option<f64>) -> String {
    value.map_or_else(|| "∅".to_owned(), pct)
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

    /// The first recurrence's last pass, depth first: "tended Sep 13, 12 days
    /// ago", "not tended yet", or `None` for a price with no recurrence.
    #[must_use]
    pub fn pass(&self, zone: Zone) -> Option<String> {
        pass(zone, &self.0)
    }
}

fn pass(z: Zone, node: &Explanation) -> Option<String> {
    match &*node.node {
        KernelF::Recur { .. } => Some(tended(z, node)),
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

fn shares(node: &Explanation) -> Vec<f64> {
    match node.notes.get("shares") {
        Some(Note::Many(xs)) => xs
            .iter()
            .filter_map(|x| match x {
                Scalar::Float(x) => Some(*x),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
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

fn tended(z: Zone, node: &Explanation) -> String {
    match (instant(node, "tended"), number(node, "agoHours")) {
        (Some(at), Some(ago)) => {
            let days = (ago / 24.0).floor();
            let ago = if days < 1.0 {
                "today".to_owned()
            } else {
                format!("{} ago", counted(days, "day"))
            };
            format!("tended {}, {ago}", z.wall(at).format("%b %-d"))
        }
        _ => "not tended yet".to_owned(),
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
        KernelF::Conj { terms, .. } => {
            let shares = shares(node);
            terms
                .iter()
                .enumerate()
                .map(|(i, kid)| {
                    let pull = shares
                        .get(i)
                        .map(|s| format!(", {} of the pull", share(*s)))
                        .unwrap_or_default();
                    (format!("Part {}{pull}: ", i + 1), kid)
                })
                .collect()
        }
        KernelF::Mean { members, .. } => members
            .iter()
            .enumerate()
            .map(|(i, member)| {
                let weight = if member.weight.total_cmp(&1.0).is_eq() {
                    String::new()
                } else {
                    format!(", weight {}", plain(member.weight))
                };
                (format!("Part {}{weight}: ", i + 1), &member.term)
            })
            .collect(),
        KernelF::Least { terms } => terms
            .iter()
            .enumerate()
            .map(|(i, kid)| (format!("Version {}: ", i + 1), kid))
            .collect(),
        KernelF::Offset { term, .. }
        | KernelF::Importance { term, .. }
        | KernelF::Shift { term, .. }
        | KernelF::Within { term, .. }
        | KernelF::Periodic { term, .. } => one(term),
        KernelF::Piecewise(schedule) => one(schedule.head()),
        KernelF::Gate { gate, body } => vec![
            ("The gate: ".to_owned(), gate),
            ("The body: ".to_owned(), body),
        ],
        KernelF::OffsetBy { delta, term } => vec![
            ("Moved by: ".to_owned(), delta),
            ("The part moved: ".to_owned(), term),
        ],
        KernelF::After { term, pending, .. } => vec![
            ("Once it is done: ".to_owned(), term),
            ("Until then: ".to_owned(), pending),
        ],
        KernelF::Recur { term, pending, .. } => vec![
            ("Since the last pass: ".to_owned(), term),
            ("Before the first pass: ".to_owned(), pending),
        ],
    }
}

/// Which of a todo's specs is in force: "the spec revised on Sep 16 (2
/// revisions in all)", or "the spec as first written".
fn spec(z: Zone, node: &Explanation) -> String {
    instant(node, "since").map_or_else(
        || "the spec as first written".to_owned(),
        |t| {
            format!(
                "the spec revised on {} ({} in all)",
                when(z, t),
                counted(number(node, "pieces").unwrap_or(0.0), "revision")
            )
        },
    )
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

/// What history says of the event an `After` waits on.
fn bound(node: &Explanation) -> &'static str {
    match note(node, "bound") {
        Some(Scalar::Text(t)) if t == "completed" => {
            "is done, so the follow-up runs from when it was"
        }
        Some(Scalar::Text(t)) if t == "cancelled" => "was cancelled, so this is moot",
        _ => "is not done yet",
    }
}

/// A conflict's sentence: `Least` is how the chain prices writes nobody has settled.
fn least(v: &str, versions: usize) -> String {
    format!(
        "{v}: the most urgent of {versions} versions written concurrently, until the next write \
         settles them."
    )
}

/// A `Mean`'s sentence: its parts taken together by weight.
fn weighted(v: &str, parts: usize, p: f64) -> String {
    format!(
        "{v}: {} taken together by weight at strictness {}, the lowest pulling hardest.",
        counted(f64::from(u32::try_from(parts).unwrap_or(u32::MAX)), "part"),
        plain(p)
    )
}

/// An `Offset`: the part below, moved toward 0% or 100%.
fn offset_says(v: &str, delta: f64) -> String {
    let (way, to) = if delta < 0.0 {
        ("lowered", "0%")
    } else {
        ("raised", "100%")
    };
    format!(
        "{v}: the part below, {way} {} of the way to {to}.",
        share(delta.abs())
    )
}

/// One node in one plain sentence, its own fulfillment first.
fn says(z: Zone, node: &Explanation) -> String {
    let v = reads(node.value);
    match &*node.node {
        KernelF::Absent => format!("{v}: nothing prices it, so it has no number."),
        KernelF::Flat { .. } => format!("{v}: the same whatever the date."),
        KernelF::Decay { end_date, .. } => {
            format!("{v} now, falling toward {}.", due(z, *end_date))
        }
        KernelF::Curve { points } => {
            format!("{v} now, along a drawn line: {}.", through(z, points))
        }
        KernelF::Least { terms } => least(&v, terms.len()),
        KernelF::Conj { terms, p } => {
            let floor = number(node, "certifies")
                .map(|c| format!(", so none of them is below {}", share(c)))
                .unwrap_or_default();
            format!(
                "{v}: {} taken together at strictness {}, the lowest pulling hardest{floor}.",
                counted(
                    f64::from(u32::try_from(terms.len()).unwrap_or(u32::MAX)),
                    "part"
                ),
                plain(*p)
            )
        }
        KernelF::Mean { members, p } => weighted(&v, members.len(), *p),
        KernelF::Offset { delta, .. } => offset_says(&v, *delta),
        KernelF::Gate { .. } => {
            format!("{v}: the body counts only as far as its gate is met.")
        }
        KernelF::Shift { delta, .. } => {
            let at = match delta.cmp(&Delta::zero()) {
                Ordering::Greater => format!("as it will stand in {}", span(*delta)),
                Ordering::Less => format!("as it stood {} earlier", span(*delta)),
                Ordering::Equal => "as it stands now".to_owned(),
            };
            format!("{v}: the part below, {at}.")
        }
        KernelF::Within { window, p, .. } => {
            let peak = instant(node, "peakAt")
                .map(|t| format!("; it pulls hardest on {}", when(z, t)))
                .unwrap_or_default();
            format!(
                "{v}: the part below across the next {}, at strictness {}{peak}.",
                span(*window),
                plain(*p)
            )
        }
        KernelF::Importance { w, .. } => {
            let how = if *w > 1.0 {
                "sharpened toward urgent"
            } else if *w < 1.0 {
                "softened toward done"
            } else {
                "unchanged"
            };
            format!("{v}: the part below, weighted {}: {how}.", plain(*w))
        }
        KernelF::After { event, needs, .. } => {
            let needs = needs
                .map(|n| format!(", and needs {} after it", span(n)))
                .unwrap_or_default();
            format!("{v}: waits on {event}, which {}{needs}.", bound(node))
        }
        KernelF::Recur { .. } => format!("{v}: it recurs, {}.", tended(z, node)),
        KernelF::Periodic { period, .. } => {
            let round = instant(node, "cycleStart")
                .map(|t| format!("; this round began {}", when(z, t)))
                .unwrap_or_default();
            format!("{v}: it repeats every {}{round}.", span(*period))
        }
        KernelF::Piecewise { .. } => format!("{v}, by {}.", spec(z, node)),
        KernelF::OffsetBy { .. } => {
            format!("{v}: one part, moved by what the other gives.")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, JsonSchema, ts_rs::TS)]
pub struct Part {
    pub says: String,
    pub parts: Vec<Part>,
}

fn part(z: Zone, label: &str, node: &Explanation) -> Part {
    Part {
        says: format!("{label}{}", says(z, node)),
        parts: parts(node)
            .iter()
            .map(|(label, kid)| part(z, label, kid))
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
        /// Which spec prices it, and its last pass, a line each.
        passes: Vec<String>,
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
                says: format!("It has no number now: it is {text}."),
            };
        }
        Explaining::Unlinked => {
            return Why::Unpriced {
                says: "This todo's price names a todo that cannot be read, so it has no number."
                    .to_owned(),
            };
        }
    };
    if matches!(*root.node, KernelF::Absent) {
        return Why::Unpriced {
            says: "The chain records no priority spec for this todo.".to_owned(),
        };
    }
    let revision = matches!(*root.node, KernelF::Piecewise(_)).then(|| spec(z, root));
    let price = head(root);
    let value = account.map_or(root.value, Accounted::level);
    let heading = format!("Why this number — {}", reads(value));
    if let Some(account) = account.filter(|account| account.moved()) {
        let (says, steps) = match account {
            Accounted::Todo(account) => (judged(z, account, Some(price)), steps(account, titled)),
            // Not `says` of the group's own term: its reading holds none of the finished work.
            Accounted::Group { members, .. } => (
                format!(
                    "{} taken together by weight, the lowest pulling hardest:",
                    counted(
                        f64::from(u32::try_from(members.len()).unwrap_or(u32::MAX)),
                        "part"
                    )
                ),
                by_member(z, members, titled, explained),
            ),
        };
        return Why::Leveled {
            heading,
            says,
            steps,
        };
    }
    Why::Priced {
        heading,
        says: says(z, price),
        passes: revision
            .map(|revision| format!("Priced by {revision}."))
            .into_iter()
            .chain(pass(z, root).map(|pass| format!("Last pass: {pass}.")))
            .collect(),
        parts: parts(price)
            .iter()
            .map(|(label, kid)| part(z, label, kid))
            .collect(),
    }
}

/// What the level of a todo started from: what its function gives, and the day of its last
/// judgment. The steps that moved it follow.
fn judged(z: Zone, account: &Account<Located>, function: Option<&Explanation>) -> String {
    let moving = function.filter(|node| !matches!(*node.node, KernelF::Flat { .. }));
    let day = account.judged.map(|at| z.wall(at).format("%b %-d"));
    let from = reads(account.from);
    match (moving, day) {
        (None, Some(day)) => format!("{from} as judged on {day}. Since then:"),
        (None, None) => format!("{from} to start. Since then:"),
        (Some(node), Some(day)) => format!("{} Judged on {day}. Since then:", says(z, node)),
        (Some(node), None) => format!("{} Since then:", says(z, node)),
    }
}

/// Each todo that changed a level, with the level after it.
fn steps(account: &Account<Located>, titled: &dyn Fn(&str) -> String) -> Vec<Part> {
    account
        .steps
        .iter()
        .map(|Happened { by, cause, level }| {
            let happened = match cause {
                Cause::Done(_) => "",
                Cause::Missed(_) => " missed",
                Cause::Recurs => " recurs",
            };
            Part {
                says: format!("{}{happened}, to {}.", titled(by.1.as_str()), reads(*level)),
                parts: Vec::new(),
            }
        })
        .collect()
}

/// The members of a group, each with its level and, where finished work moved it, how.
fn by_member(
    z: Zone,
    members: &[(Located, Accounted<Located>)],
    titled: &dyn Fn(&str) -> String,
    explained: &dyn Fn(&Located) -> Option<Explained>,
) -> Vec<Part> {
    members
        .iter()
        .map(|(member, account)| Part {
            says: format!("{}: {}.", titled(member.1.as_str()), reads(account.level())),
            parts: if account.moved() {
                match account {
                    Accounted::Todo(own) => {
                        let function = explained(member);
                        vec![Part {
                            says: judged(
                                z,
                                own,
                                function.as_ref().map(|Explained(root)| head(root)),
                            ),
                            parts: steps(own, titled),
                        }]
                    }
                    Accounted::Group { members, .. } => by_member(z, members, titled, explained),
                }
            } else {
                Vec::new()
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
