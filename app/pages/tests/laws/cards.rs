use crate::common::*;
use prosopon::kept::{Given, Root};
use prosopon_store::server::Gives;
use suzatary_pages::shared;
use viewtree::live;
use viewtree::program::Program as _;

/// A link to store (a typed value), a grant (a confirmed yes), or an email (a confirmed send),
/// standing, failed, or answered.
pub(crate) fn proposal(index: usize) -> impl Strategy<Value = Value> {
    (
        prop::sample::select(vec!["secret", "grant", "email"]),
        prop::sample::select(vec![
            "standing",
            "failed",
            "refused",
            "unfinished",
            "unknown",
            "sent",
            "doneelsewhere",
        ]),
        prop::sample::select(vec![json!({"kind": "setup"}), json!({"kind": "secretary"}), json!({"kind": "triage"})]),
        prop::sample::select(vec!["", "This changeset no longer applies"]),
        prop::sample::select(vec![
            json!(null),
            json!({"kind": "page", "label": "Where to get it", "href": "https://example.test/token"}),
            json!({"kind": "fix", "label": "Set up Google", "then": {"kind": "place", "href": "#/settings"}}),
            json!({"kind": "fix", "label": "Connect me@example.test", "then": {"kind": "leave", "href": "/api/oauth/consent/p1"}}),
        ]),
    )
        .prop_map(move |(kind, state, by, problem, link)| {
            let (act, answer, reaches) = match kind {
                "secret" => (
                    json!({"kind": "secret", "label": "the calendar's link", "found": null, "link": null}),
                    json!({"verb": "store", "label": "Store", "asks": "value", "input": "The link"}),
                    json!({"kind": "nobody"}),
                ),
                "grant" => (
                    json!({"kind": "grant", "plugin": "ics", "called": "the calendar", "origin": "https://cal.example.test", "sentence": "Allow it."}),
                    json!({"verb": "allow", "label": "Allow", "asks": "confirm", "question": "Allow it?", "yes": "Allow"}),
                    json!({"kind": "nobody"}),
                ),
                _ => (
                    json!({"kind": "email", "account": "me@example.test", "to": ["ada@example.test"], "cc": [], "subject": "Hello", "body": "Dear Ada", "reply_to": null, "attachments": [], "held": {"type": "Read", "values": []}, "sentence": "Send it."}),
                    json!({"verb": "send", "label": "Send", "asks": "confirm", "question": "Send to ada@example.test?", "yes": "Send"}),
                    json!({"kind": "mail", "from": "me@example.test", "to": ["ada@example.test"], "cc": [], "subject": {"kind": "new", "subject": "Hello"}}),
                ),
            };
            json!({"index": index, "act": act, "why": "Because", "sources": ["todo:life/renewcard"], "at": "2026-10-05T04:00:00",
                "proposal": "p0", "over": suzatary_taps::drawn::over("p0"), "state": state, "outcome": "", "tries": 0, "turn": 1, "coding": null, "announced": null, "revises": null,
                "card": {"title": "A card", "by": by, "sentence": "Do it.", "fields": [{"label": "To", "value": "ada@example.test"}],
                    "body": "", "rows": [], "files": [], "problem": problem, "answers": [answer], "uncertain": "Check Sent.", "failed": "Not sent",
                    "readonly": "You may read this.", "link": link, "reaches": reaches}})
        })
}

/// The Inbox of a page of a person who writes, where the box asked `cards`.
pub(crate) fn opening(cards: &[&str]) -> Value {
    suzatary_taps::drawn::opening(cards)
}

/// What the box said to the page, as the page hears it.
pub(crate) fn letter<M>(answer: &Value) -> shared::Msg<M> {
    shared::Msg::Heard(Box::new(live::Spoken::Other(
        "server".to_owned(),
        live::Heard::Took(prodrome_json::from_str(&answer.to_string()).expect("an answer")),
    )))
}

/// What the page gives its device to keep.
fn given<P: shared::Shares<Msg: 'static>>(rt: &Runtime<shared::Sharing<P>>) -> Vec<Given> {
    let given = |source: &shared::Sub<_>| {
        let shared::Sub::Shared(source) = source else {
            return Vec::new();
        };
        match &**source {
            live::Source::Store(live::Telling {
                syncing:
                    live::Syncing::Send {
                        letter: Gives::Device(given),
                        ..
                    },
                ..
            }) => given.clone(),
            live::Source::Store(_) | live::Source::Undo(_) | live::Source::Waits(_) => Vec::new(),
        }
    };
    let sources = shared::Sharing::<P>::subscriptions(rt.model());
    sources
        .iter()
        .flat_map(|(_, source)| given(source))
        .collect()
}

/// The holds of the taps that wait for their Undo, each with its tap beneath it, that the device does not keep yet.
pub(crate) fn holds<P: shared::Shares<Msg: 'static>>(
    rt: &Runtime<shared::Sharing<P>>,
) -> Vec<Root> {
    let roots = given(rt).into_iter().filter_map(|given| match given {
        Given::Root(root) => (!root.rests.is_empty()).then_some(root),
        Given::Unsigned(_) | Given::Replace { .. } => None,
    });
    roots.collect()
}

fn asked(proposal: &str) -> suzatary_inbox::secretary::inbox::ProposalId {
    suzatary_inbox::secretary::inbox::ProposalId::new(proposal).expect("an id")
}

/// The tap on the card `key` that waits for its value to be sealed.
pub(crate) fn sealing(key: card::Key, proposal: &str) -> card::Asking {
    let proposal = asked(proposal);
    card::Asking::Sealed { key, proposal }
}

/// The tap on the card `key` that waits for its instant.
pub(crate) fn moment(key: card::Key, proposal: &str) -> card::Asking {
    let proposal = asked(proposal);
    card::Asking::Moment { key, proposal }
}

/// A value sealed for its card.
pub(crate) fn a_sealed_value() -> Value {
    json!({"type": "Value", "sealed": "00".repeat(100)})
}

pub(crate) fn proposals() -> impl Strategy<Value = Vec<Value>> {
    (0usize..3).prop_flat_map(|shown| (0..shown).map(proposal).collect::<Vec<_>>())
}

/// The cards of a conversation as the box draws them, each with its price.
pub(crate) fn drawn_cards(title: &str, cards: &[(Value, Option<f64>)]) -> Value {
    let cards: Vec<Value> = cards
        .iter()
        .map(|(row, value)| json!({"row": row, "value": value}))
        .collect();
    json!({"title": title, "proposals": cards})
}

fn conversation_cards(id: &'static str) -> impl Strategy<Value = Value> {
    let value = prop::sample::select(vec![Some(0.4), None, Some(0.8)]);
    proposals()
        .prop_flat_map(move |rows| {
            rows.into_iter()
                .map(|row| (Just(row), value.clone()))
                .collect::<Vec<_>>()
        })
        .prop_map(move |cards| drawn_cards(id, &cards))
}

pub(crate) fn inbox_read() -> impl Strategy<Value = Value> {
    proptest::collection::vec(
        (
            prop::sample::select(vec!["setup", "talk"]),
            0usize..3,
            prop::sample::select(vec![json!({"kind": "open"}), json!({"kind": "completed", "at": "2026-10-05T04:00:00"}), json!({"kind": "unreadable", "reason": "garbled"})]),
        ),
        0..4,
    )
    .prop_map(|ps| {
        let proposals: Vec<Value> = ps
            .into_iter()
            .enumerate()
            .map(|(n, (c, i, state))| {
                json!({"id": format!("p{n}"), "asked": format!("proposal:{c}/{i}"), "serves": "todo:life/renewcard",
                    "headline": "A card", "by": {"kind": "setup"}, "why": "Because", "state": state,
                    "at": "2026-10-05T04:00:00"})
            })
            .collect();
        json!({"at": "2026-10-05T04:00:00", "proposals": proposals})
    })
}

pub(crate) fn watched() -> impl Strategy<Value = (Watched, Value)> {
    prop_oneof![
        inbox_read().prop_map(|v| (Watched::Proposals, v)),
        conversation_cards("setup").prop_map(|v| (Watched::Cards("setup".to_owned()), v)),
        conversation_cards("talk").prop_map(|v| (Watched::Cards("talk".to_owned()), v)),
        Just((Watched::Waiting, json!(null))),
        Just((
            Watched::Waiting,
            json!({"count": 1, "unplaced": {"talk": [{"index": 2, "why": "notHeld"}]}})
        )),
    ]
}

pub(crate) fn card_ev() -> impl Strategy<Value = (card::Key, card::Ev)> {
    (
        prop::sample::select(vec!["setup", "talk"]),
        0u32..3,
        prop_oneof![
            Just(card::Ev::Open(card::Step::Confirming {
                verb: "allow".to_owned()
            })),
            Just(card::Ev::Open(card::Step::Confirming {
                verb: "send".to_owned()
            })),
            Just(card::Ev::Open(card::Step::Saying {
                verb: "dismiss".to_owned()
            })),
            prop::sample::select(vec!["", "not yet"]).prop_map(|t| card::Ev::Typed(t.to_owned())),
            Just(card::Ev::Close),
            Just(card::Ev::Details(components::Fold::Open)),
            (0usize..2).prop_map(card::Ev::Yes),
            Just(card::Ev::Dismiss),
            Just(card::Ev::Reply),
            Just(card::Ev::Fix),
        ],
    )
        .prop_map(|(c, index, ev)| {
            (
                card::Key {
                    conversation: c.to_owned(),
                    index,
                },
                ev,
            )
        })
}
