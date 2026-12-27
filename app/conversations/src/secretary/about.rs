//! The conversation about a thing: a query over the one transcript, not a second chat.

use crate::secretary::model::Turn;
use crate::secretary::store::{Said, Stored};
use crate::secretary::turn_shape::TurnShape;
use suzatary_base::reference::{self, ProposalRef, Reference};

/// The rounds of `turns`, each the inclusive `[start, end]` of its turns' indices: a round is the
/// longest run in which no turn but the first [opens](Turn::opens_round) one.
#[must_use]
pub fn round_spans(turns: &[Said]) -> Vec<(usize, usize)> {
    let mut next = 0;
    turns
        .chunk_by(|_, said| !said.turn.opens_round())
        .map(|round| {
            let start = next;
            next += round.len();
            (start, next - 1)
        })
        .collect()
}

/// Which rounds of `stored`, in the order of [`round_spans`], are talk about `reference`: those
/// whose words touch it and, where it names a card of this conversation, the one that made it.
#[must_use]
pub fn talk(stored: &Stored, reference: &Reference) -> Vec<bool> {
    let spans = round_spans(&stored.turns);
    let made = stored
        .proposals
        .iter()
        .find(|asking| names(reference, stored, asking.index))
        .and_then(|asking| owner(spans.iter().map(|&(start, _)| start), asking.after_turn));
    spans
        .iter()
        .enumerate()
        .map(|(n, &span)| made == Some(n) || round_touches(&stored.turns, span, reference))
        .collect()
}

/// Whether `reference` is the card `index` of `stored`.
#[must_use]
pub fn names(reference: &Reference, stored: &Stored, index: usize) -> bool {
    *reference
        == Reference::Proposal(ProposalRef {
            conversation: stored.id.clone(),
            index,
        })
}

/// Whether the round at `span` touches `reference`: its opening turn carries it, or a model
/// turn in it names it in prose.
fn round_touches(turns: &[Said], span: (usize, usize), reference: &Reference) -> bool {
    let (start, end) = span;
    let opens_on_it = match &turns[start].turn {
        Turn::Person { references, .. }
        | Turn::Act { references, .. }
        | Turn::Erased {
            shape: TurnShape::Person { references, .. } | TurnShape::Act { references },
            ..
        } => references.contains(reference),
        Turn::Model { .. }
        | Turn::Tool { .. }
        | Turn::Erased {
            shape: TurnShape::Model { .. } | TurnShape::Tool { .. },
            ..
        } => false,
    };
    opens_on_it
        || turns[start..=end].iter().any(|said| match &said.turn {
            Turn::Model { text, .. } => reference::mentions(text).contains(reference),
            _ => false,
        })
}

/// Which of the rounds that start at `starts` a card said after `after_turn` turns stands in: the
/// last begun by then; `None` for a card filed before any round, as the triage agent files its own.
#[must_use]
pub fn owner(
    mut starts: impl DoubleEndedIterator<Item = usize> + ExactSizeIterator,
    after_turn: usize,
) -> Option<usize> {
    starts.rposition(|start| start < after_turn)
}

/// The round a card is drawn in: its [`owner`], or the first for a card filed before any round.
#[must_use]
pub fn drawn_in(
    starts: impl DoubleEndedIterator<Item = usize> + ExactSizeIterator,
    after_turn: usize,
) -> usize {
    owner(starts, after_turn).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secretary::turn_shape::shape;
    use serde::Deserialize;
    use suzatary_base::reference::Reference;

    /// One row of `app/conversations/tests/about-fixture.json`.
    #[derive(Deserialize)]
    struct FixtureTurn {
        who: String,
        text: String,
        references: Vec<String>,
        at: String,
    }

    fn said(row: &FixtureTurn) -> Said {
        let references: Vec<Reference> = row
            .references
            .iter()
            .map(|text| text.parse().expect("a reference in the fixture"))
            .collect();
        let turn = match row.who.as_str() {
            "person" => Turn::Person {
                text: row.text.clone(),
                references,
                attachments: Vec::new(),
            },
            "act" => Turn::Act {
                text: row.text.clone(),
                references,
            },
            "model" => Turn::Model {
                text: row.text.clone(),
                calls: Vec::new(),
            },
            "verb" => Turn::Tool {
                verb: "todo_show".into(),
                answer: row.text.clone(),
                outcome: crate::secretary::outcome::Outcome::Answered,
                files: Vec::new(),
            },
            other => panic!("the fixture named an unknown turn kind {other:?}"),
        };
        Said {
            at: crate::secretary::store::instant(&row.at),
            turn,
            by: None,
        }
    }

    /// Three rounds: the first opens on `todo:life/x`, the second names `mail:a1b2c3d4e5f6` only in
    /// prose, the third touches neither.
    fn fixture() -> Vec<Said> {
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/about-fixture.json"),
        )
        .expect("app/conversations/tests/about-fixture.json reads");
        let rows: Vec<FixtureTurn> = serde_json::from_str(&text).expect("the fixture parses");
        rows.iter().map(said).collect()
    }

    #[test]
    fn round_spans_partitions_on_person_and_act_openings() {
        let spans = round_spans(&fixture());
        assert_eq!(spans, vec![(0, 3), (4, 5), (6, 7)]);
    }

    /// A round touches a reference its opening carries or a model turn names in prose, and only
    /// that round; a reference no round was asked about touches none.
    #[test]
    fn a_round_touches_what_its_opening_carries_or_its_prose_names() {
        let turns = fixture();
        let spans = round_spans(&turns);
        for (reference, touched) in [
            ("todo:life/x", [true, false, false]),
            ("mail:a1b2c3d4e5f6", [false, true, false]),
            ("todo:life/somethingelse", [false, false, false]),
        ] {
            let parsed: Reference = reference.parse().expect("a reference");
            for (span, touches) in spans.iter().zip(touched) {
                assert_eq!(
                    round_touches(&turns, *span, &parsed),
                    touches,
                    "{reference} in {span:?}"
                );
            }
        }
    }

    /// The round a card was made in is talk about it, and only in the card's own conversation.
    #[test]
    fn the_round_that_made_a_card_is_talk_about_it() {
        let at = crate::secretary::store::instant("2026-08-01T12:00:00");
        let id = "default".to_owned().try_into().expect("a conversation");
        let mut stored = Stored::empty(&id, crate::secretary::store::Kind::Topic, at);
        stored.turns = fixture();
        let asked = |index, after_turn| crate::secretary::store::Asking {
            index,
            at,
            object: suzatary_inbox::secretary::inbox::ProposalId::new(
                "p0123456789abcdef0123456789abcdef",
            )
            .expect("an id"),
            after_turn,
            revises: None,
        };
        // The second was filed before anyone spoke: no round made it.
        stored.proposals = vec![asked(0, 6), asked(1, 0)];
        for (card, touched) in [
            ("proposal:default/0", [false, true, false]),
            ("proposal:default/1", [false, false, false]),
            ("proposal:other/0", [false, false, false]),
        ] {
            let card: Reference = card.parse().expect("a card");
            assert_eq!(talk(&stored, &card), touched, "{card:?}");
        }
    }

    /// Erasing every turn's words moves no round, and a question still touches what it named.
    #[test]
    fn an_erasure_moves_no_round() {
        let whole = fixture();
        let erased: Vec<Said> = whole
            .iter()
            .map(|said| Said {
                turn: Turn::Erased {
                    shape: shape(&said.turn),
                    words: Vec::new(),
                },
                ..said.clone()
            })
            .collect();
        let spans = round_spans(&erased);
        assert_eq!(spans, round_spans(&whole));
        let named: Reference = "todo:life/x".parse().expect("a reference");
        assert!(round_touches(&erased, spans[0], &named));
    }
}
