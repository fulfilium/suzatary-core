use crate::cards::*;
use crate::common::*;

fn thing() -> impl Strategy<Value = Value> {
    (
        prop::sample::select(vec!["Refused", "Unsaved", "NotSent"]),
        0..4_u8,
        words(),
    )
        .prop_map(|(kind, n, words)| {
            json!({
                "kind": kind,
                "key": format!("{kind}{n}"),
                "words": words,
                "about": null,
                "typed": [],
                "ways": [{ "type": "LetGo", "held": "h" }, { "type": "Reset", "copy": "chain/life", "drops": n }],
            })
        })
}

/// A move, a held change, a line to the box and a build, each on its own.
pub fn facts() -> impl Strategy<Value = Value> {
    (
        prop::sample::select(vec!["#life", "#mail"]),
        prop::sample::select(vec![
            json!({ "type": "Here" }),
            json!({ "type": "Opens", "to": "#/aside" }),
        ]),
        prop::sample::select(vec![
            json!([]),
            json!([{ "label": "Inbox", "to": "#/inbox" }, { "label": "Mail", "to": "#/mail" }]),
        ]),
        prop::sample::select(vec![json!([]), json!(["todo:life/x"])]),
        prop::sample::select(vec![
            json!({ "type": "Quiet" }),
            json!({ "type": "Connected" }),
            json!({ "type": "Off" }),
        ]),
        prop::collection::vec(thing(), 0..4),
        prop::option::of(words()),
    )
        .prop_map(|(place, secretary, beside, talks, link, held, unsigning)| {
            json!({
                "place": place, "secretary": secretary, "beside": beside, "talks": talks,
                "link": link, "held": held,
                "syncing": [], "left": [], "unsigning": unsigning,
                "build": { "type": "Ready", "version": "2.3.0" },
            })
        })
}

fn strip_msg() -> impl Strategy<Value = strip::Msg> {
    let host = |i: strip::Input| strip::Msg::Host(Box::new(i));
    prop_oneof![
        1 => inbox_read()
            .prop_flat_map(move |v| held(strip::Hold::Rows(Watched::Proposals), Just(v)))
            .prop_map(host),
        1 => held(
            strip::Hold::Route,
            prop::sample::select(vec![
                json!({"page": "inbox", "conversation": null}),
                json!({"page": "todos", "conversation": null}),
                json!({"page": "conversation", "conversation": "talk"})
            ])
        )
        .prop_map(host),
        3 => held(strip::Hold::Shell, facts()).prop_map(host),
        1 => held(
            strip::Hold::Heard,
            prop::sample::select(vec![
                Value::Null,
                json!([{ "key": "Refused1", "reading": "Unread" }, { "key": "Unsaved2", "reading": "Read" }]),
            ])
        )
        .prop_map(host),
        3 => Just(strip::Msg::Flip),
        1 => Just(strip::Msg::Keep),
        1 => Just(strip::Msg::Beside),
        1 => Just(strip::Msg::Reset("chain/life".to_owned())),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn strip_laws(msgs in proptest::collection::vec(strip_msg(), 0..12)) {
        page_laws::<strip::Strip>(|| strip::Flags { context: context(true) }, &msgs);
    }
}
