use suzatary_signatures::signatures::Tap;

/// The tap's rule holds on a standing proposal, and its recorded response discharges it: a
/// second outcome and the rule after a restart record nothing.
#[test]
fn a_tap_performs_once_and_its_response_discharges_the_rule() {
    use prodrome_data::literal::Datetime;
    use suzatary_base::conversation_id::ConversationId;
    use suzatary_base::reference::ProposalRef;
    use suzatary_inbox::secretary::inbox;
    use suzatary_inbox::secretary::inbox::Response;
    use suzatary_inbox::secretary::inbox_event::InboxEvent;
    use suzatary_inbox::secretary::proposal::{Draft, Proposal, Reasons};
    use suzatary_inbox::secretary::responded::{Done, Performed};
    use suzatary_inbox::secretary::tapped::Tapped;
    use suzatary_stores::stores::InMemory;
    use suzatary_triage::rule::Rule as _;

    let now = Datetime::new(2026, 10, 5, 9, 0, 0, 0).expect("an instant");
    let store = InMemory::<InboxEvent>::default();
    let asked = inbox::Asked {
        proposer: suzatary_inbox::secretary::proposer::Proposer::Secretary,
        proposal: Proposal::Email(Draft::default()),
        reasons: Reasons::new(
            "He asked for the scan.",
            vec!["mail:a1b2c3d4e5f6".parse().expect("a reference")],
        )
        .expect("reasons"),
        asked: ProposalRef {
            conversation: ConversationId::new("default").expect("a slug"),
            index: 0,
        },
        price: inbox::Price::unpriced(),
    };
    let id = inbox::ask(
        &store,
        asked,
        &suzatary_lines::secretary::transcript::writer(),
        now,
    )
    .expect("filed");
    let rule = Tapped { now };
    let standing = |store: &InMemory<InboxEvent>| {
        inbox::fold(store)
            .expect("reads")
            .get(&id)
            .expect("held")
            .clone()
    };
    assert!(rule.holds(&standing(&store)));

    let tap = Tap::of_stored(prodrome_data::event::Actor::new("ada").expect("an actor"));
    let sent = || {
        Performed::Done(Done::Sent {
            recipients: vec!["a@b.test".to_owned()],
            message_id: "<x@box.example>".to_owned(),
        })
    };
    assert!(matches!(
        inbox::submit(&store, &id, tap.who(), now, sent()).expect("taps"),
        Response::Ran(_)
    ));
    assert!(matches!(
        inbox::submit(&store, &id, tap.who(), now, sent()).expect("taps"),
        Response::Recorded(_)
    ));
    assert!(!rule.holds(&standing(&store)));
    assert!(!Tapped { now }.holds(&standing(&store)));
}
