//! The settings page's overview over an inbox held in core's memory.

use prodrome_data::sign::PublicKey;
use proptest::prelude::*;
use std::collections::BTreeMap;
use suzatary_cards::settings::overview::world::{World, account, roster};
use suzatary_cards::settings::overview::*;
use suzatary_cards::wire::cards::{Phone, PhoneApp, PhoneWord, Said};
use suzatary_connect::connect::{Group, Standing};
use suzatary_connect::secrets::SecretState;
use suzatary_health::health::{Failure, Healths, Outcome, SourceKey};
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

/// A box that sends pushes, whose one registered phone `key` has the address "held" and last said `app`.
fn phone_world(app: PhoneApp, key: &str) -> World {
    let mut world = World {
        plugins: vec![suzatary_services::plugin::Manifest::of_nothing(
            "fcm",
            &["PLUGIN_FCM_KEY"],
        )],
        secrets: BTreeMap::from([("PLUGIN_FCM_KEY".to_owned(), SecretState::Set)]),
        sender: Some("100000000000".to_owned().try_into().expect("a sender")),
        phones: vec![Phone {
            key: key.to_owned(),
            token: "held".to_owned(),
        }],
        ..World::empty()
    };
    let at = chrono::NaiveDateTime::default();
    world.words.insert(key.to_owned(), PhoneWord { at, app });
    world
}

/// The line drawn for a phone whose last word is `app`: its detail and what it needs.
fn line_of_phone(app: PhoneApp) -> Option<(String, String)> {
    let (page, _) = phone_world(app, "abcdef012345").wire();
    let line = page
        .groups
        .into_iter()
        .flat_map(|group| group.lines)
        .find(|line| line.key == "phone:abcdef012345")?;
    let Standing::Missing { what } = line.standing else {
        panic!("a phone's line is missing something: {:?}", line.standing);
    };
    Some((line.detail.expect("a detail"), what.join("; ")))
}

fn spoke(version: Option<&str>, said: Said) -> PhoneApp {
    PhoneApp::Spoke {
        version: version.map(str::to_owned),
        said,
    }
}

#[test]
fn each_reason_a_phone_gets_no_notifications_has_its_words() {
    let holding = |digest: &str| Said::Holding {
        digest: digest.to_owned(),
    };
    let denied = Said::Denied {
        e: "SERVICE_NOT_AVAILABLE".to_owned(),
    };
    let update = "an updated app on that phone";
    let allow = "notifications allowed in that phone's settings";
    let google = "the app closed and opened again on that phone, since Google gave it no address \
                  (SERVICE_NOT_AVAILABLE)";
    let register = "its address registered: open Settings on that phone and register it";
    let old = "its app is too old to say its version.";
    let other = "its app speaks another way than this box reads.";
    let google_yet = "the app opened again on that phone, since Google has not given it an address";
    let new = "version 2.1.";
    for (app, ends, needs) in [
        (PhoneApp::Outdated, other, update),
        (spoke(Some("2.1"), Said::Awaited), new, google_yet),
        (spoke(Some("2.1"), Said::Refused), new, allow),
        (spoke(Some("2.1"), denied), new, google),
        (spoke(None, holding("unsent")), old, register),
    ] {
        let (detail, what) = line_of_phone(app).expect("a line");
        assert!(detail.ends_with(ends), "{detail}");
        assert_eq!(what, needs);
    }
    assert_eq!(line_of_phone(spoke(Some("2.1"), holding("held"))), None);
}

/// Held answers and no notifications are two facts about one device, and it has a line for each.
#[test]
fn a_device_that_holds_answers_and_gets_no_notifications_keeps_both_lines() {
    let key = PublicKey::new(format!("58{}", "6".repeat(62))).expect("a key");
    let mut world = phone_world(spoke(Some("2.1"), Said::Refused), key.as_str());
    world.links = Healths::one(
        SourceKey::Device(key.clone()),
        chrono::NaiveDateTime::default(),
        Outcome::Failed(Failure::of_status(500)),
        "3 answers it could not make",
    );
    let (page, _) = world.wire();
    let said: Vec<String> = page
        .groups
        .into_iter()
        .flat_map(|group| group.lines)
        .filter(|line| line.key.ends_with(key.as_str()))
        .map(|line| format!("{} {:?}", line.detail.unwrap_or_default(), line.standing))
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    for fact in ["3 answers it could not make", "notifications allowed"] {
        assert!(
            said.iter().any(|line| line.contains(fact)),
            "{fact}: {said:?}"
        );
    }
}
