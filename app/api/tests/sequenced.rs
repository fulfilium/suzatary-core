//! A tab orders a conversation's lines as the box does ([`suzatary_lines::secretary::sequence`]).

use prodrome_data::change::mk_change;
use prodrome_data::event::{Actor, Envelope, Hash, canonical_envelope, seal_hash};
use prodrome_data::literal::Datetime;
use suzatary_conversations::secretary::store::Entry;
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_lines::secretary::spoken::Spoken;
use suzatary_lines::secretary::transcript;
use suzatary_memory::secretary::words::Words;
use suzatary_store::store::{Doc as _, Prodrome as _, Reads as _};
use suzatary_stores::stores::conversations::InMemory;

/// One step of a generated conversation: the box appends a person's turn over every line it
/// holds, or a tab posts one resting on some earlier lines, at its own clock.
#[derive(Debug, Clone)]
enum Step {
    Box,
    Tab {
        rests_on: Vec<proptest::sample::Index>,
        second: u32,
    },
}

fn steps() -> impl proptest::strategy::Strategy<Value = Vec<Step>> {
    use proptest::prelude::*;
    proptest::collection::vec(
        prop_oneof![
            Just(Step::Box),
            (
                proptest::collection::vec(any::<proptest::sample::Index>(), 1..3),
                0u32..60
            )
                .prop_map(|(rests_on, second)| Step::Tab { rests_on, second }),
        ],
        0..14,
    )
}

/// A conversation written by `steps`, each turn the box writes dated after every earlier line.
fn written(steps: &[Step]) -> InMemory {
    let lines = InMemory::default();
    let id = crate::known_pull::id(0);
    let at = |second: u32| {
        Datetime::new(2026, 11, 18, 9, second / 60, second % 60, 0).expect("an instant")
    };
    let said = |second: u32, text: &str| Entry::Said {
        at: at(second),
        turn: Spoken::person(text.to_owned(), Vec::new(), Vec::new()),
        by: None,
    };
    transcript::start(
        lines.conversations(),
        &id,
        &Entry::Opened {
            at: at(0),
            title: Words::kept("Permits".to_owned()),
            model: "a-cli/small".to_owned(),
            kind: suzatary_conversations::secretary::store::Kind::Topic,
        },
    )
    .expect("opened");
    for (n, step) in steps.iter().enumerate() {
        let n = u32::try_from(n).expect("small");
        match step {
            Step::Box => {
                transcript::push(lines.conversations(), &id, &said(60 + n, "From the box."))
                    .expect("pushed");
            }
            Step::Tab { rests_on, second } => {
                let objects = lines.lines.objects().expect("reads");
                let held: Vec<&Hash> = objects
                    .iter()
                    .filter(|(_, object)| object.event().is_some())
                    .map(|(name, _)| name)
                    .collect();
                let genesis = objects
                    .iter()
                    .find(|(_, object)| matches!(object, Envelope::Genesis(_)))
                    .map(|(name, _)| *name)
                    .expect("a genesis");
                let mut parents: Vec<Hash> = rests_on
                    .iter()
                    .map(|i| *held[i.index(held.len())])
                    .collect();
                // A tab writes over lines it holds as heads: none of them is beneath another.
                let dag: prodrome_dag::dag::Dag<LineEvent> = objects.iter().cloned().collect();
                let beneath =
                    dag.closure(parents.iter().flat_map(|parent| {
                        prodrome_data::event::parents_of(&dag.objects()[parent])
                    }));
                parents.retain(|parent| !beneath.contains(parent));
                parents.sort();
                parents.dedup();
                let (line, keys) = LineEvent::write(
                    id.clone(),
                    Actor::new("ada").expect("an actor"),
                    n,
                    &said(*second, "From a tab."),
                    &lines.entropy,
                )
                .expect("a line");
                for key in &keys {
                    lines.keys.set(&key.name(), key).expect("kept");
                }
                let change = Envelope::Change(mk_change(genesis, parents, line).expect("a change"));
                lines
                    .lines
                    .accept(&[(seal_hash(&change), canonical_envelope(&change))])
                    .expect("taken");
            }
        }
    }
    lines
}

proptest::proptest! {
    /// THE WINDOW LAW: a tab orders a conversation from the skeleton, which it holds whole, so the
    /// turns its outline folds are the box's turns, each at the box's index, and any lines of them
    /// it holds the content of read in the box's order, restricted to them.
    #[test]
    fn the_tab_orders_the_lines_it_holds_as_the_box_does(
        steps in steps(),
        subset in proptest::collection::vec(proptest::prelude::any::<bool>(), 14),
    ) {
        use suzatary_lines::secretary::outlines::{Outlines, Parsed};
        let lines = written(&steps);
        let id = crate::known_pull::id(0);
        let read = transcript::read(lines.conversations(), &id).expect("reads");
        let the_box: Vec<(usize, Hash)> = (0..read.stored().turns.len())
            .map(|turn| (turn, read.lines()[read.line_of(turn).expect("a line")].name))
            .collect();
        let nodes: Vec<Parsed> = lines
            .lines
            .objects()
            .expect("reads")
            .iter()
            .map(|(name, object)| {
                let sent = serde_json::to_string(&suzatary_api::routes::skeleton_node(name, object)).expect("prints");
                Parsed::of(serde_json::from_str(&sent).expect("reads back")).expect("a node")
            })
            .collect();
        let mut held = Outlines::default();
        held.hold(nodes, &[]);
        let (_, outline) = held.outlines().next().expect("one conversation");
        let the_tab: Vec<(usize, Hash)> = outline
            .as_ref()
            .expect("an outline")
            .rounds()
            .iter()
            .flat_map(|round| round.turns.iter().copied())
            .collect();
        proptest::prop_assert_eq!(&the_tab, &the_box);
        let window = |turns: &[(usize, Hash)]| -> Vec<Hash> {
            turns
                .iter()
                .zip(subset.iter().cycle())
                .filter(|(_, fetched)| **fetched)
                .map(|((_, name), _)| *name)
                .collect()
        };
        proptest::prop_assert_eq!(window(&the_tab), window(&the_box));
    }
}
