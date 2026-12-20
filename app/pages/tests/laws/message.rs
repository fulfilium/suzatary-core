use crate::common::*;

fn message_msg() -> impl Strategy<Value = message::Msg> {
    use message::{Hold, Msg};
    let host = |i: Input<Hold, message::Ask>| Msg::Host(Box::new(i));
    prop_oneof![
        held::<Hold, message::Ask, prosopon::Never>(Hold::Page, page()).prop_map(host),
        held::<Hold, message::Ask, prosopon::Never>(Hold::Fold, list_fold()).prop_map(host),
        any::<bool>().prop_map(move |w| host(Input::Context(context(w)))),
        Just(Msg::Back),
        Just(Msg::Retry),
        (
            prop::sample::select(vec!["a", "b", "z"]),
            prop::sample::select(vec![Verb::Done, Verb::Cancel, Verb::Reopen, Verb::Confirm])
        )
            .prop_map(|(t, v)| Msg::Act(t.to_owned(), v)),
    ]
}

/// A message whose todos are `named`, by the ids and the values the box read; `z` is a decision.
fn named_page(named: &[(&str, Value)]) -> Value {
    let decision = json!({"rich": {"body": null, "detail": null, "rationale": null, "waiting_on": null,
            "keys": {"body": null, "detail": null, "rationale": null, "waiting_on": null}},
        "block": {"kind": "decision"}, "created": "", "body": "Pick one", "text": "Pick one", "detail": "",
        "waiting_on": "", "rationale": [], "spec": null, "actor": "ada", "at": "",
        "source": null, "subtodos": []});
    let todos: Vec<Value> = named
        .iter()
        .map(|(id, value)| {
            let authored = if *id == "z" { decision.clone() } else { Value::Null };
            let unlinked = if value.is_null() { "Ref(\"ghost\") names no known todo" } else { "" };
            json!({"todo": id, "state": "open", "states": ["open"], "at": "", "claimed": "", "value": value, "loop": null, "unlinked": unlinked,
                "moves": [], "recurring": false, "noted": [], "unconfirmed": false, "conflicts": {}, "authored": authored, "candidates": [], "stream": []})
        })
        .collect();
    json!({"row": {"id": "i1@example.test", "hash": "0a1b", "date": "", "sender": "Ada", "subject": "s",
        "account": "", "container": "inbox", "disposition": {"kind": "undecided"}, "held": []},
        "thread": "", "body": "", "truncated": false, "links": [], "headers": [], "todos": todos})
}

/// Each card's todo and the number its row was drawn with, in the order drawn.
fn cards(seen: &[viewtree::dom::Seen], out: &mut Vec<(String, String)>) {
    for s in seen {
        if let viewtree::dom::Seen::Element {
            tag, attrs, kids, ..
        } = s
        {
            if *tag == "article" {
                let todo = attrs.get("data-todo").cloned().unwrap_or_default();
                out.push((todo, format!("{kids:?}")));
            } else {
                cards(kids, out);
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn message_laws(writes: bool, msgs in proptest::collection::vec(message_msg(), 0..10)) {
        page_laws::<message::Message>(|| opened(writes, message::At { id: "i1@example.test".to_owned(), chain: "life".to_owned() }), &msgs);
    }

    /// Law (the message's cards rest on it): a message draws one card for each todo the box
    /// named, in the box's order, each as the tab's fold holds it where it holds it, and none for
    /// a decision.
    #[test]
    fn a_message_draws_the_folds_rows_for_its_names_in_its_order(
        order in Just(vec!["a", "b", "c", "z"]).prop_shuffle(),
        n in 0usize..5,
        fold in list_fold(),
    ) {
        use viewtree::Program;
        let named: Vec<(&str, Value)> = order.iter().take(n).map(|id| (*id, json!(0.11))).collect();
        let (mut m, _) = message::Message::init(opened(true, message::At { id: "i1@example.test".to_owned(), chain: "life".to_owned() }));
        let held = |ask, v: &Value| message::Msg::Host(Box::new(Input::Held {
            at: None,
            ask,
            reading: Reading::Val { v: Answer::Done { body: Text::printed(v) } },
            behind: None,
        }));
        message::Message::update(&mut m, held(message::Hold::Page, &named_page(&named)));
        message::Message::update(&mut m, held(message::Hold::Fold, &fold));
        let mut drawn = Vec::new();
        cards(&viewtree::dom::fresh(&message::Message::view(&m)), &mut drawn);
        let ids: Vec<&str> = drawn.iter().map(|(t, _)| t.as_str()).collect();
        let want: Vec<&str> = named.iter().map(|(id, _)| *id).filter(|id| *id != "z").collect();
        prop_assert_eq!(&ids, &want);
        let folded: Vec<&str> = fold["entries"].as_array().map(|es| es.iter().filter_map(|e| e["todo"].as_str()).collect()).unwrap_or_default();
        for (todo, kids) in &drawn {
            // The box's rows say 11%; the fold's never do.
            prop_assert_eq!(kids.contains("11%"), !folded.contains(&todo.as_str()), "{} {}", todo, kids);
        }
    }
}
