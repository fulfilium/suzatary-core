//! What a page draws of its own tap before the box has heard it ([`Taps`]).

use prodrome_data::event::{Envelope, Hash, seal_hash};
use proptest::prelude::*;
use proptest::sample::subsequence;
use suzatary_inbox::drawn::{a_response, asked};
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::inbox::{Asked, ProposalId};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_taps::drawn::{at, change, office};
use suzatary_taps::{Tap, Taps};
use viewtree::state::Part;

/// An email, and the restoring of a withdrawn card, which sends nothing.
fn cards() -> [(ProposalId, Asked); 2] {
    let restores = Asked {
        proposal: Proposal::Act(Act::Restore {
            card: "proposal:default/1".parse().expect("a ref"),
        }),
        ..asked()
    };
    [asked(), restores].map(|asked| (ProposalId::of(&asked, at(0)), asked))
}

fn asking() -> [(ProposalId, Envelope<InboxEvent>); 2] {
    cards().map(|(card, asked)| {
        let said = Said::Asked(Box::new(asked));
        let asking = change(Vec::new(), "assistant", &card, 0, said);
        (card, asking)
    })
}

fn perform() -> TapAnswer {
    TapAnswer::Perform {
        note: String::new(),
        always: false,
    }
}

fn dismiss() -> TapAnswer {
    TapAnswer::Dismiss {
        reason: "not now".to_owned(),
    }
}

/// One write of a drawn history: on which card, over which of the writes before it, saying what.
fn a_write() -> impl Strategy<Value = (usize, Vec<usize>, Said)> {
    let said = prop_oneof![
        3 => prop_oneof![Just(perform()), Just(dismiss())].prop_map(Said::Tapped),
        3 => a_response().prop_map(Said::Responded),
        1 => Just(Said::Removed),
    ];
    let over = subsequence((0..8).collect::<Vec<_>>(), 0..4);
    (0_usize..2, over, said)
}

/// A history of both cards, each write over the asking and the drawn ones of its card before it.
fn history(writes: Vec<(usize, Vec<usize>, Said)>) -> [Vec<Envelope<InboxEvent>>; 2] {
    let mut held = asking().map(|(_, asking)| vec![asking]);
    for (second, (card, over, said)) in (1..).zip(writes) {
        let next = resting(&held, card, &over, second, said);
        held[card].push(next);
    }
    held
}

fn resting(
    held: &[Vec<Envelope<InboxEvent>>; 2],
    card: usize,
    over: &[usize],
    second: u32,
    said: Said,
) -> Envelope<InboxEvent> {
    let before = &held[card];
    let over = over.iter().filter_map(|n| before.get(*n));
    let deps = std::iter::once(&before[0]).chain(over);
    let deps: std::collections::BTreeSet<Hash> = deps.map(seal_hash).collect();
    let by = match said {
        Said::Tapped(_) => "device0",
        Said::Asked(_) | Said::Responded(_) | Said::Removed => "assistant",
    };
    change(
        deps.into_iter().collect(),
        by,
        &cards()[card].0,
        second,
        said,
    )
}

proptest! {
    /// What a page draws of its own tap before the box has it is what the box's history reads once it
    /// has, where the tap rests on all that is said of the card.
    #[test]
    fn a_tap_drawn_early_is_the_tap_read(
        writes in prop::collection::vec(a_write(), 0..8),
        card in 0_usize..2,
        answer in prop_oneof![Just(perform()), Just(dismiss())],
    ) {
        let held = history(writes);
        let tap = resting(&held, card, &(0..9).collect::<Vec<_>>(), 30, Said::Tapped(answer.clone()));
        let mut early = office(held.concat()).read::<Taps>().expect("reads");
        Taps::apply(&mut early, &Tap { proposal: cards()[card].0.clone(), answer });
        let after = [held.concat(), vec![tap]].concat();
        prop_assert_eq!(early, office(after).read::<Taps>().expect("reads"));
    }
}
