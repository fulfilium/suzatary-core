//! The settings page's overview over an inbox held in core's memory.

use proptest::prelude::*;
use suzatary_cards::settings::overview::world::{World, account, roster};
use suzatary_cards::settings::overview::*;
use suzatary_connect::connect::Group;
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::slot_consent::SlotConsent;

proptest! {
    /// A draft waiting to be sent from an account never hides its sign-in: whichever was
    /// asked first, the account's line draws the sign-in's card, and the draft's nowhere.
    #[test]
    fn a_waiting_draft_never_hides_the_accounts_sign_in(draft_first in any::<bool>(), kind in 0u8..2) {
        use suzatary_inbox::secretary::inbox;
        use suzatary_cards::secretary::noticed::owing::{at, filed};
        use suzatary_inbox::secretary::proposal::Draft;
        use suzatary_inbox::secretary::proposer::Proposer;
        let email = "ada@example.test";
        let store = suzatary_stores::stores::InMemory::<suzatary_inbox::secretary::inbox_event::InboxEvent>::default();
        let ask = |index: usize, proposal: Proposal, minute: u32| {
            filed(&store, Proposer::Secretary, ("setup", index), proposal, "briefing:2026-10-07", at(minute));
        };
        let (draft, sign_in) = if draft_first { (0, 1) } else { (1, 0) };
        ask(0, Proposal::Email(Draft { account: email.to_owned(), ..Draft::default() }), draft);
        ask(1, Proposal::Act(Act::Consent(SlotConsent {
            slot: suzatary_mail::mail::slot::Slot::Imap,
            account: suzatary_mail::mail::address::EmailAddress::new(email).expect("an address"),
        })), sign_in);
        let mut world = World {
            accounts: roster(vec![account(email, kind)]),
            ..World::empty()
        };
        world.asking = Asking::open(
        &inbox::fold(&store).expect("reads"),
        suzatary_services::plugin::Release::none(),
    );
        let (page, _) = world.wire();
        let mail = page.groups.iter().find(|group| group.group == Group::Mail).expect("a mail group");
        prop_assert_eq!(&mail.lines[0].cards, &vec!["proposal:setup/1".to_owned()]);
    }
}
