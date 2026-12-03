//! The name of the effect a proposal asks for is a function of the proposal alone, and two
//! proposals never share one: a sink that performs a proposal again then finds its first effect,
//! and never takes another proposal's effect for its own.

use proptest::prelude::*;
use suzatary_base::capability::Datetime;
use suzatary_base::effect_name::EffectName;
use suzatary_inbox::coding::Link;
use suzatary_inbox::drawn::asked;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::message_id::{MessageId, Named};

fn proposal(minute: u32, index: usize) -> ProposalId {
    let at = Datetime::new(2026, 10, 1, minute / 60, minute % 60, 0, 0).expect("an instant");
    let mut asked = asked();
    asked.asked.index = index;
    ProposalId::of(&asked, at)
}

/// Every name a sink carries for `proposal`'s effect, from a fresh parse of its id.
fn names(proposal: &ProposalId) -> (EffectName, MessageId, Link) {
    let effect = ProposalId::new(proposal.as_str())
        .expect("an id reads back")
        .effect();
    let sender = EmailAddress::new("ada@example.test").expect("an address");
    let message = MessageId::of(&Named::Effect(effect.clone()), &sender);
    (effect.clone(), message, Link::of(&effect))
}

proptest! {
    #[test]
    fn an_effects_name_is_its_proposals_alone(
        one in (0u32..1440, 0usize..8),
        other in (0u32..1440, 0usize..8),
    ) {
        let (a, b) = (proposal(one.0, one.1), proposal(other.0, other.1));
        let (effect, message, link) = names(&a);
        prop_assert_eq!(names(&a), (effect.clone(), message.clone(), link));
        prop_assert!(effect.as_str().len() == 33 && effect.as_str().starts_with('e'));
        prop_assert!(
            effect.as_str()[1..]
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        prop_assert_eq!(message.as_str(), format!("{effect}@example.test"));
        if a != b {
            let (other_effect, other_message, _) = names(&b);
            prop_assert_ne!(effect, other_effect);
            prop_assert_ne!(message, other_message);
        }
    }
}
