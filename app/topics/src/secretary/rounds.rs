//! A conversation's window grouped into rounds on the owner's days, as its page draws it.
//!
//! The window's turns are divided, in order, into runs: a run begins at the first turn and at every
//! turn that opens (a person's turn, or a current act or box note). A round's opening is its first
//! turn where that turn is current and opens; its answer is its last current turn where that is a
//! model turn with words; its trace is every other current turn; its earlier turns are those a
//! rewind set aside. A card is drawn in the last round begun before the turn it was said after, else
//! in the first. A round's day is the owner's date of its first dated turn, and a separator stands
//! above a round whose day differs from the last dated round's before it.

use prodrome_json::FromJson;
use serde::Serialize;
use suzatary_base::offsets::{self, Offset};
use ts_rs::TS;

use crate::secretary::readings::Window;
use crate::wire::topics::{Attempt, ConversationPayload, ProposalRow, Speaker, TurnRow};

/// A round by its turns' and cards' own indices, never positions: `?about=` leaves gaps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct Round {
    /// The opening's index, else the first trace turn's, else the answer's, else the run's first.
    pub key: usize,
    /// `None` for a round the model opened unasked, as the brief does.
    pub opening: Option<usize>,
    pub trace: Vec<usize>,
    /// `None` while the round is still going, or where the answer has no words.
    pub answer: Option<usize>,
    pub proposals: Vec<usize>,
    /// Turns a rewind set aside; for a question an edit replaced, the whole round.
    pub earlier: Vec<usize>,
    pub above: Above,
}

/// What stands above a round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub enum Above {
    /// The round is undated, or on the day of the dated round before it.
    Continues,
    /// A separator naming the day the round opened on, `Monday 14 September`.
    Day { label: String },
}

/// A window and its rounds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[ts(rename = "GroupedWindow")]
pub struct Grouped {
    #[serde(flatten)]
    pub payload: ConversationPayload,
    pub rounds: Vec<Round>,
}

/// What a window asked about a reference found in the lines held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
#[ts(rename = "WindowAbout")]
pub enum About {
    /// The window asked: the rounds touching its reference, or every round where it names none.
    Asked,
    /// No round touches it, and a pull has ended whole: the whole conversation.
    Quiet,
    /// No round held touches it, and no pull has ended whole yet: the whole conversation so far.
    Unheard,
}

fn opens(turn: &TurnRow) -> bool {
    match turn.who {
        Speaker::Person { .. } => true,
        Speaker::Act { .. } | Speaker::Box { .. } => turn.attempt == Attempt::Current,
        Speaker::Model { .. } | Speaker::Verb { .. } => false,
    }
}

/// The runs of `turns`, each its first turn and the rest.
pub(crate) fn runs(turns: &[TurnRow]) -> Vec<(&TurnRow, &[TurnRow])> {
    let mut out = Vec::new();
    let mut rest = turns;
    while let Some((head, after)) = rest.split_first() {
        let len = after.iter().position(opens).unwrap_or(after.len());
        out.push((head, &after[..len]));
        rest = &after[len..];
    }
    out
}

/// A round of one run, with no cards yet, and the turn that dates it.
fn round<'t>(head: &'t TurnRow, rest: &'t [TurnRow]) -> (Round, Option<&'t TurnRow>) {
    let opening = (head.attempt == Attempt::Current && opens(head)).then_some(head);
    let tail: Vec<&TurnRow> = match opening {
        Some(_) => rest.iter().collect(),
        None => std::iter::once(head).chain(rest).collect(),
    };
    let body: Vec<&TurnRow> = tail
        .iter()
        .copied()
        .filter(|t| t.attempt == Attempt::Current)
        .collect();
    // A trailing model turn made no call, so even without words it never joins the trace.
    let (trace, said) = match body.split_last() {
        Some((last, before)) if matches!(last.who, Speaker::Model { .. }) => (before, Some(*last)),
        Some(_) | None => (&body[..], None),
    };
    let answer = said.filter(|t| !t.text.is_empty());
    let dated = opening.or(trace.first().copied()).or(answer);
    let index = |t: &&TurnRow| t.index;
    (
        Round {
            key: dated.map_or(head.index, |t| t.index),
            opening: opening.map(|t| t.index),
            trace: trace.iter().map(index).collect(),
            answer: answer.map(|t| t.index),
            proposals: Vec::new(),
            earlier: tail
                .iter()
                .filter(|t| t.attempt == Attempt::Earlier)
                .map(index)
                .collect(),
            above: Above::Continues,
        },
        dated,
    )
}

/// The round a card is drawn in: the last begun by turn `turn - 1`, else the first.
fn owner(starts: &[usize], card: &ProposalRow) -> Option<usize> {
    let begun = starts.iter().rposition(|&start| start < card.turn);
    begun.or((!starts.is_empty()).then_some(0))
}

/// `window` as `read` reads it, read again further back where it starts after turn `from`: a page
/// holds one answer and asks for every turn it holds, so its rounds are those turns'. A window
/// about a reference is paged over the turns it keeps, so by count alone.
pub fn covering<E>(
    window: &Window,
    from: Option<usize>,
    mut read: impl FnMut(&Window) -> Result<ConversationPayload, E>,
) -> Result<ConversationPayload, E> {
    let payload = read(window)?;
    match from {
        Some(from) if window.about.is_none() && payload.first > from => read(&Window {
            limit: payload.turns.len() + (payload.first - from),
            ..window.clone()
        }),
        Some(_) | None => Ok(payload),
    }
}

/// The window's rounds on the owner's days under `offsets`.
#[must_use]
pub fn grouped(payload: ConversationPayload, offsets: &[Offset]) -> Grouped {
    let runs = runs(&payload.turns);
    let starts: Vec<usize> = runs.iter().map(|(head, _)| head.index).collect();
    let mut last = None;
    let mut rounds: Vec<Round> = runs
        .into_iter()
        .map(|(head, rest)| {
            let (mut r, dated) = round(head, rest);
            if let Some(day) = dated.and_then(|t| offsets::day(offsets, &t.at)) {
                if last != Some(day) {
                    r.above = Above::Day {
                        label: offsets::day_words(day),
                    };
                }
                last = Some(day);
            }
            r
        })
        .collect();
    for card in &payload.proposals {
        if let Some(r) = owner(&starts, card).and_then(|k| rounds.get_mut(k)) {
            r.proposals.push(card.index);
        }
    }
    Grouped { payload, rounds }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    use proptest::prelude::*;
    use serde_json::json;

    use crate::wire::topics::VerbOutcome;

    #[derive(Debug, Clone, Copy)]
    enum Who {
        Person,
        Model,
        Verb,
        Act,
        Box,
    }

    fn turn(index: usize, who: Who, text: &str, at: &str, attempt: Attempt) -> TurnRow {
        TurnRow {
            index,
            text: text.to_owned(),
            at: at.to_owned(),
            attempt,
            gone: None,
            who: match who {
                Who::Person => Speaker::Person {
                    references: Vec::new(),
                    attachments: Vec::new(),
                    queued: false,
                },
                Who::Model => Speaker::Model { blocks: Vec::new() },
                Who::Verb => Speaker::Verb {
                    verb: "search".to_owned(),
                    outcome: VerbOutcome::Answered,
                },
                Who::Act => Speaker::Act {
                    references: Vec::new(),
                    by: "ada".to_owned(),
                },
                Who::Box => Speaker::Box {
                    references: Vec::new(),
                },
            },
        }
    }

    pub(crate) fn card(index: usize, turn: usize) -> ProposalRow {
        serde_json::from_value(json!({
            "index": index, "proposal": "p0", "decided": {"kind": "undecided"}, "turn": turn,
            "why": "because", "sources": ["briefing:2026-09-02"],
            "at": "2026-09-15T09:00:05", "state": "standing", "outcome": "", "tries": 0,
            "coding": null, "announced": null, "revises": null,
            "act": {"kind": "changes", "chain": "life", "changes": [], "problem": ""},
            "card": {"title": "t", "by": {"kind": "triage"}, "sentence": "", "fields": [], "body": "",
                "rows": [], "files": [], "problem": "", "answers": [], "uncertain": "", "check": "",
                "failed": "", "readonly": "", "link": null, "reaches": {"kind": "nobody"}},
        }))
        .expect("a card in the wire's shape")
    }

    fn window(turns: &[TurnRow], proposals: &[ProposalRow]) -> ConversationPayload {
        let first = turns.first().map_or(0, |t| t.index);
        let total = turns.last().map_or(0, |t| t.index + 1);
        serde_json::from_value(json!({
            "id": "c", "title": "t", "model": "", "opened": "2026-09-10", "turns": turns,
            "lines": [], "waiting": [], "proposals": proposals, "unplaced": [], "state": "idle",
            "first": first, "total": total, "again": null,
        }))
        .expect("a window in the wire's shape")
    }

    fn rounds_of(turns: &[TurnRow]) -> Vec<Round> {
        grouped(window(turns, &[]), &[]).rounds
    }

    const AT: &str = "2026-09-15T09:00:00";

    /// A round's key, opening, trace length, answer and set-aside turns.
    type Shape = (usize, Option<usize>, usize, Option<usize>, Vec<usize>);

    #[test]
    fn a_round_opens_answers_and_sets_aside_as_its_turns_say() {
        use Attempt::{Current as C, Earlier as E};
        let t = |i, who, text| turn(i, who, text, AT, C);
        let e = |i, who, text| turn(i, who, text, AT, E);
        let shape = |r: &Round| (r.key, r.opening, r.trace.len(), r.answer, r.earlier.clone());
        let cases: Vec<(&str, Vec<TurnRow>, Vec<Shape>)> = vec![
            (
                "a bare exchange",
                vec![t(0, Who::Person, "hi"), t(1, Who::Model, "hello")],
                vec![(0, Some(0), 0, Some(1), vec![])],
            ),
            (
                "a round still going ends in its trace",
                vec![
                    t(0, Who::Person, "q"),
                    t(1, Who::Model, "Reading."),
                    t(2, Who::Verb, "3 hits"),
                ],
                vec![(0, Some(0), 2, None, vec![])],
            ),
            (
                "an empty answer is no answer",
                vec![t(0, Who::Person, "q"), t(1, Who::Model, "")],
                vec![(0, Some(0), 0, None, vec![])],
            ),
            (
                "the brief opens unasked",
                vec![t(0, Who::Model, "Your brief.")],
                vec![(0, None, 0, Some(0), vec![])],
            ),
            (
                "an act opens a round",
                vec![
                    t(0, Who::Act, "You did it"),
                    t(1, Who::Model, "Understood."),
                ],
                vec![(0, Some(0), 0, Some(1), vec![])],
            ),
            (
                "a box note opens a round",
                vec![t(3, Who::Box, "Moved"), t(4, Who::Model, "Seen.")],
                vec![(3, Some(3), 0, Some(4), vec![])],
            ),
            (
                "a gap keeps its own indices",
                vec![
                    t(0, Who::Person, "a"),
                    t(1, Who::Model, "b"),
                    t(10, Who::Person, "c"),
                    t(11, Who::Model, "d"),
                ],
                vec![
                    (0, Some(0), 0, Some(1), vec![]),
                    (10, Some(10), 0, Some(11), vec![]),
                ],
            ),
            (
                "a regenerated answer",
                vec![
                    t(0, Who::Person, "q"),
                    e(1, Who::Model, "old"),
                    t(2, Who::Model, "new"),
                ],
                vec![(0, Some(0), 0, Some(2), vec![1])],
            ),
            (
                "an edited question",
                vec![
                    e(0, Who::Person, "q"),
                    e(1, Who::Model, "a"),
                    t(2, Who::Person, "q2"),
                    t(3, Who::Model, "b"),
                ],
                vec![
                    (0, None, 0, None, vec![0, 1]),
                    (2, Some(2), 0, Some(3), vec![]),
                ],
            ),
            (
                "a stop asked again",
                vec![
                    t(0, Who::Person, "q"),
                    e(1, Who::Act, "stopped"),
                    e(2, Who::Model, ""),
                    t(3, Who::Model, "a"),
                ],
                vec![(0, Some(0), 0, Some(3), vec![1, 2])],
            ),
        ];
        for (name, turns, want) in cases {
            let got: Vec<_> = rounds_of(&turns).iter().map(shape).collect();
            assert_eq!(got, want, "{name}");
        }
    }

    fn who() -> impl Strategy<Value = Who> {
        prop_oneof![
            Just(Who::Person),
            Just(Who::Model),
            Just(Who::Verb),
            Just(Who::Act),
            Just(Who::Box)
        ]
    }

    /// Turns with ascending indices and instants over a few days, some undated.
    fn turns(most: usize) -> impl Strategy<Value = Vec<TurnRow>> {
        prop::collection::vec(
            (
                who(),
                any::<bool>(),
                prop::bool::weighted(0.25),
                1..3usize,
                0..9u32,
                prop::bool::weighted(0.05),
            ),
            0..most,
        )
        .prop_map(|rows| {
            let (mut index, mut hour) = (0usize, 0u32);
            rows.into_iter()
                .map(|(who, words, set_aside, step, later, undated)| {
                    index += step;
                    hour += later;
                    let at = if undated {
                        String::new()
                    } else {
                        format!("2026-09-{:02}T{:02}:00:00", 10 + hour / 24, hour % 24)
                    };
                    let attempt = if set_aside {
                        Attempt::Earlier
                    } else {
                        Attempt::Current
                    };
                    turn(index, who, if words { "words" } else { "" }, &at, attempt)
                })
                .collect()
        })
    }

    fn members(r: &Round) -> Vec<usize> {
        let mut all: Vec<usize> = r
            .opening
            .iter()
            .chain(&r.trace)
            .chain(&r.answer)
            .chain(&r.earlier)
            .copied()
            .collect();
        all.sort_unstable();
        all
    }

    /// A round's turns are its run's but at most one: a trailing model turn without words.
    fn law_rounds_partition_the_window(turns: &[TurnRow]) -> Result<(), TestCaseError> {
        let runs = runs(turns);
        let again: Vec<usize> = runs
            .iter()
            .flat_map(|(h, rest)| std::iter::once(*h).chain(*rest).map(|t| t.index))
            .collect();
        prop_assert_eq!(again, turns.iter().map(|t| t.index).collect::<Vec<_>>());
        let rounds = rounds_of(turns);
        prop_assert_eq!(rounds.len(), runs.len());
        for (r, (head, rest)) in rounds.iter().zip(&runs) {
            let run: Vec<&TurnRow> = std::iter::once(*head).chain(*rest).collect();
            let left: Vec<&&TurnRow> = run
                .iter()
                .filter(|t| !members(r).contains(&t.index))
                .collect();
            prop_assert!(members(r).iter().all(|i| run.iter().any(|t| t.index == *i)));
            prop_assert!(left.len() <= 1);
            if let Some(t) = left.first() {
                let empty_answer = matches!(t.who, Speaker::Model { .. }) && t.text.is_empty();
                prop_assert!(empty_answer);
                prop_assert_eq!(
                    Some(t.index),
                    run.iter()
                        .rfind(|t| t.attempt == Attempt::Current)
                        .map(|t| t.index)
                );
            }
            let set_aside = |i: &usize| {
                run.iter()
                    .any(|t| t.index == *i && t.attempt == Attempt::Earlier)
            };
            prop_assert!(r.earlier.iter().all(set_aside));
        }
        Ok(())
    }

    /// Over turns ascending in time, the dated rounds' days ascend, and a separator stands where
    /// the day changes and names it.
    fn law_days_ascend_and_separate(
        turns: &[TurnRow],
        offsets: &[Offset],
    ) -> Result<(), TestCaseError> {
        let at = |i: usize| turns.iter().find(|t| t.index == i).map(|t| t.at.as_str());
        let mut last = None;
        for r in grouped(window(turns, &[]), offsets).rounds {
            let dated = r
                .opening
                .or(r.trace.first().copied())
                .or(r.answer)
                .and_then(at);
            let day = dated.and_then(|at| offsets::day(offsets, at));
            let want = match day {
                Some(d) if last != Some(d) => Above::Day {
                    label: offsets::day_words(d),
                },
                Some(_) | None => Above::Continues,
            };
            prop_assert_eq!(&r.above, &want);
            if let Some(d) = day {
                prop_assert!(last.is_none_or(|l| l <= d), "the days ascend");
                last = Some(d);
            }
        }
        Ok(())
    }

    fn offsets() -> impl Strategy<Value = Vec<Offset>> {
        prop_oneof![
            Just(Vec::new()),
            Just(vec![Offset {
                from: 0,
                minutes: -300
            }]),
            Just(vec![Offset {
                from: 0,
                minutes: 765
            }]),
        ]
    }

    /// The window of the first `total` turns that a store answers: `[before - limit, before)`.
    fn reader(
        turns: &[TurnRow],
        total: usize,
    ) -> impl FnMut(&Window) -> Result<ConversationPayload, ()> {
        let held: Vec<TurnRow> = turns.iter().take(total).cloned().collect();
        move |w: &Window| {
            let before = w.before.unwrap_or(held.len()).min(held.len());
            let first = before.saturating_sub(w.limit);
            let mut p = window(&held[first..before], &[]);
            p.first = first;
            p.total = held.len();
            Ok(p)
        }
    }

    proptest! {
        /// A window asked to reach back to a turn holds every turn from it to the newest.
        #[test]
        fn a_window_reaches_back_to_the_turn_asked(n in 1..300usize, total in 1..300usize, from in 0..300usize, limit in 1..80usize) {
            let turns: Vec<TurnRow> = (0..n).map(|i| turn(i, Who::Person, "q", AT, Attempt::Current)).collect();
            let total = total.min(n);
            let from = from % total;
            let asked = Window { before: None, limit, about: None };
            let p = covering(&asked, Some(from), reader(&turns, total)).expect("a reader that never fails");
            prop_assert!(p.first <= from);
            prop_assert_eq!(p.turns.iter().map(|t| t.index).collect::<Vec<_>>(), (p.first..total).collect::<Vec<_>>());
        }

        #[test]
        fn the_rounds_partition_the_window(turns in turns(40)) {
            law_rounds_partition_the_window(&turns)?;
        }

        #[test]
        fn the_days_ascend_and_a_separator_stands_where_one_changes(turns in turns(40), offsets in offsets()) {
            law_days_ascend_and_separate(&turns, &offsets)?;
        }

        /// Every card is drawn once, in the last round begun before the turn it follows, else
        /// the first; none without a round.
        #[test]
        fn every_card_is_drawn_once_where_it_was_said(turns in turns(16), said in prop::collection::vec(0..40usize, 0..6)) {
            let cards: Vec<ProposalRow> = said.iter().enumerate().map(|(i, t)| card(i, *t)).collect();
            let starts: Vec<usize> = runs(&turns).iter().map(|(h, _)| h.index).collect();
            let rounds = grouped(window(&turns, &cards), &[]).rounds;
            let drawn: usize = rounds.iter().map(|r| r.proposals.len()).sum();
            prop_assert_eq!(drawn, if rounds.is_empty() { 0 } else { cards.len() });
            for (k, r) in rounds.iter().enumerate() {
                let mine: Vec<usize> = cards
                    .iter()
                    .filter(|c| (k == 0 || starts[k] < c.turn) && starts.get(k + 1).is_none_or(|next| *next >= c.turn))
                    .map(|c| c.index)
                    .collect();
                prop_assert_eq!(&r.proposals, &mine);
            }
        }
    }
}
