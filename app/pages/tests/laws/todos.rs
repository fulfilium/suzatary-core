use crate::common::*;

/// The worker's tree, answering one of the page's first asks: the generated fold's todos under
/// their groups, each node with one of the generated prices.
fn list_prices() -> impl Strategy<Value = Input<todos::Hold, todos::Ask, todos::Listen>> {
    (
        proptest::collection::vec(
            prop_oneof![
                Just(json!({"type": "Value", "v": 0.4})),
                Just(json!({"type": "Value", "v": null})),
                Just(json!({"type": "Refused", "why": "no"}))
            ],
            6,
        ),
        1u32..4,
    )
        .prop_map(|(p, n)| {
            let node = |place: Value, priced: &Value, children: Vec<Value>| {
                json!({"place": place, "term": {"kind": "ref", "todo": "a"}, "rule": [], "priced": priced, "children": children})
            };
            let todo = |t: &str, i: usize| node(json!({"type": "Todo", "v": t}), &p[i], Vec::new());
            let home = node(
                json!({"type": "Unattached"}),
                &p[1],
                vec![todo("a", 2), node(json!({"type": "Todo", "v": "b"}), &p[3], vec![todo("a", 4)])],
            );
            let work = node(json!({"type": "Unattached"}), &p[5], vec![todo("c", 0)]);
            Input::Answered {
                ask: todos::Ask::Tree { n },
                answer: Answer::Done {
                    body: Text::printed(&node(json!({"type": "All"}), &p[0], vec![home, work])),
                },
            }
        })
}

/// What the tab has not handed the box: nothing, or one act on `a`.
fn list_unsent() -> impl Strategy<Value = Value> {
    prop::sample::select(vec!["", "a"]).prop_map(|t| {
        let (todos, acts) = if t.is_empty() {
            (json!({}), json!([]))
        } else {
            (
                json!({t: "Sending"}),
                json!([{"todo": t, "name": "n", "at": "2026-09-04T12:00:00"}]),
            )
        };
        json!({"todos": todos, "acts": acts, "refused": [], "stranded": 0, "losses": [], "waiting": 0})
    })
}

fn list_host() -> impl Strategy<Value = todos::Msg> {
    use suzatary_pages::todoparts::Acting;
    use todos::{Ask, Hold, Kept, Listen, Msg};
    type In = Input<Hold, Ask, Listen>;
    let host = |i: In| Msg::Host(Box::new(i));
    let done = |ask: Ask, body: Value| Input::Answered {
        ask,
        answer: Answer::Done {
            body: Text::printed(&body),
        },
    };
    let route = (prop::sample::select(vec!["", "a", "b"]), prop::sample::select(vec!["", "Shared words"]))
        .prop_map(|(selected, shared)| json!({"page": "todos", "conversation": null, "selected": selected, "shared": shared}));
    let kept = prop_oneof![
        Just((Kept::Filter, json!({"state": "all", "query": "do"}))),
        Just((Kept::Filter, json!("{not json"))),
        Just((Kept::By, json!("urgency"))),
        Just((Kept::By, json!("flat"))),
        Just((Kept::Folds, json!({"unattached": false, "t:b": true}))),
        Just((Kept::Opened, json!("a"))),
        Just((Kept::Sheet, json!(true))),
        Just((Kept::Group, json!("work"))),
    ];
    let read = prop_oneof![
        Just(json!({"held": ["life"], "read": {"type": "Unheld"}})),
        Just(
            json!({"held": ["life"], "read": {"type": "Read", "reading": {"chain": "life", "set": "s", "at": "2026-09-04T12:00:00"},
            "at": "2026-09-04T12:00:00", "specs": {"b": [{"kind": "ref", "todo": "a"}]}, "functions": {"a": {"kind": "flat", "value": 0.4}}}})
        ),
    ];

    let keys = prop_oneof![
        (-2i32..3).prop_map(|by| json!({"type": "Move", "by": by})),
        Just(json!({"type": "Open"})),
        Just(json!({"type": "Close"})),
        Just(json!({"type": "Act", "name": "done"})),
        Just(json!({"type": "Search"})),
        Just(json!({"type": "Add"})),
        Just(json!({"type": "Escape"})),
    ];
    prop_oneof![
        held::<Hold, Ask, Listen>(Hold::Fold, list_fold()).prop_map(host),
        held::<Hold, Ask, Listen>(Hold::Unsent, list_unsent()).prop_map(host),
        held::<Hold, Ask, Listen>(Hold::Route, route).prop_map(host),
        kept.prop_map(move |(k, v)| host(Input::Held {
            whose: viewtree::Whose::Outside,
            at: None,
            ask: Hold::Kept(k),
            reading: Reading::Val {
                v: Answer::Done {
                    body: Text::printed(&v)
                }
            },
            behind: None
        })),
        read.prop_map(move |r| host(done(
            Ask::Reading {
                at: "2026-09-04T12:00:00".to_owned()
            },
            r
        ))),
        list_prices().prop_map(host),
        Just(host(done(Ask::Added, json!({"todo": "x"})))),
        Just(host(done(
            Ask::Act(suzatary_pages::todoparts::Asked::Act {
                todo: "a".to_owned(),
                acting: Acting::Verb(Verb::Done),
                title: String::new()
            }),
            json!({"type": "Answered", "answer": {"type": "Taken"}, "held": false})
        ))),
        keys.prop_map(move |k| host(Input::Heard {
            whose: viewtree::Whose::Person,
            at: None,
            id: String::new(),
            ask: Listen::Keys,
            frame: k.to_string()
        })),
        any::<bool>().prop_map(move |w| host(Input::Context(context(w)))),
    ]
}

fn list_person() -> impl Strategy<Value = todos::Msg> {
    use todos::{Choice, Grouping, Msg, Narrow, SheetMsg, States};
    prop_oneof![
        (
            prop::sample::select(vec!["unattached", "t:b", "all"]),
            prop::sample::select(vec![components::Fold::Shut, components::Fold::Open])
        )
            .prop_map(|(k, o)| Msg::Fold(k.to_owned(), o)),
        prop::sample::select(vec!["a", "b"])
            .prop_map(|t| Msg::Tap(t.to_owned(), format!("unattached/t:{t}"))),
        Just(Msg::Find),
        prop::sample::select(vec![Grouping::Groups, Grouping::Urgency, Grouping::Flat])
            .prop_map(Msg::By),
        words().prop_map(|q| Msg::Narrow(Narrow::Query(q))),
        prop::sample::select(vec![States::Open, States::Done, States::All])
            .prop_map(|s| Msg::Narrow(Narrow::States(s))),
        Just(Msg::Narrow(Narrow::Attention)),
        Just(Msg::Narrow(Narrow::Section(Choice::Is("work".to_owned())))),
        Just(Msg::Narrow(Narrow::Section(Choice::Any))),
        Just(Msg::Act("a".to_owned(), Verb::Done)),
        Just(Msg::Under("b".to_owned())),
        Just(Msg::Sheet(SheetMsg::Handle)),
        words().prop_map(|w| Msg::Sheet(SheetMsg::Body(w))),
        Just(Msg::Sheet(SheetMsg::Group("work".to_owned()))),
        Just(Msg::Sheet(SheetMsg::Add)),
        Just(Msg::Retry),
    ]
}

fn list_msg() -> impl Strategy<Value = todos::Msg> {
    prop_oneof![list_host(), list_person()]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn list_laws(writes: bool, beside: bool, msgs in proptest::collection::vec(list_msg(), 0..24)) {
        let opens = if beside { suzatary_pages::runtime::Opens::Beside } else { suzatary_pages::runtime::Opens::Over };
        page_laws::<todos::Todos>(|| todos::Flags {
            context: Context { opens, ..context(writes) },
            chain: "life".to_owned(),
            served: Vec::new(),
            now: 1_788_000_000_000,
        }, &msgs);
    }
}

proptest! {
    /// Law: the cursor is focus, so no answer that only adds a line above the list may draw the
    /// list again. A briefing for today, or setup's notice, answers after the list is drawn and a
    /// key has moved the cursor; the step that draws it removes nothing and makes no row anew.
    #[test]
    fn a_notice_above_the_list_never_draws_the_list_again(entry in list_entry("c", &[])) {
        let held = |ask: todos::Hold, v: Value| todos::Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside,
            at: None,
            ask,
            reading: Reading::Val { v: Answer::Done { body: Text::printed(&v) } },
            behind: None,
        }));
        let (mut page, _) = Runtime::<todos::Todos>::start(todos::Flags {
            context: context(true),
            chain: "life".to_owned(),
            served: Vec::new(),
            now: 1_788_000_000_000,
        });
        let (_, asked) = page.step(held(todos::Hold::Fold, json!({"entries": [entry], "at": "2026-08-29T10:00:00"})));
        let n = asked
            .iter()
            .find_map(|e| match e {
                Effect::Other(AppEffect::Core { ask: todos::Ask::Tree { n }, .. }) => Some(*n),
                _ => None,
            })
            .expect("the page asks for its tree");
        let node = |place: Value, children: Vec<Value>| {
            json!({"place": place, "term": {"kind": "ref", "todo": "c"}, "rule": [], "priced": {"type": "Value", "v": 0.4}, "children": children})
        };
        let tree = node(json!({"type": "All"}), vec![node(
            json!({"type": "Unattached"}),
            vec![node(json!({"type": "Todo", "v": "c"}), Vec::new())],
        )]);
        page.step(todos::Msg::Host(Box::new(Input::Answered {
            ask: todos::Ask::Tree { n },
            answer: Answer::Done { body: Text::printed(&tree) },
        })));
        let (_, moved) = page.step(todos::Msg::Host(Box::new(Input::Heard { whose: viewtree::Whose::Person, at: None, id: String::new(),
            ask: todos::Listen::Keys,
            frame: json!({"type": "Move", "by": 1}).to_string(),
        })));
        let field = moved
            .iter()
            .find_map(|e| match e {
                Effect::Focus { field } => Some(field.clone()),
                _ => None,
            })
            .expect("j moves the cursor");
        let days: Vec<Value> = ["2026-08-28", "2026-08-29", "2026-08-30"]
            .map(|date| json!({"date": date, "title": "Today", "words": 10}))
            .into();
        let briefed = json!({"briefings": days, "briefs": []});
        let (patches, _) = page.step(held(todos::Hold::Briefings, briefed));
        let drawn = format!("{patches:?}");
        prop_assert!(drawn.contains("todaybriefing"), "the notice is drawn: {drawn}");
        prop_assert!(!drawn.contains("Remove"), "nothing is removed: {drawn}");
        prop_assert!(!drawn.contains(&format!("{field:?}")), "the cursor's row is not made anew: {drawn}");
    }
}

/// The page answers Escape only while it has something to close, so its keys are one source whose
/// value moves with the cursor, and a move that leaves them as they were restarts nothing.
#[test]
fn the_keys_are_a_source_that_moves_with_the_cursor() {
    let (mut page, first) = Runtime::<todos::Todos>::start(todos::Flags {
        context: context(true),
        chain: "life".to_owned(),
        served: Vec::new(),
        now: 1_788_000_000_000,
    });
    let keys = Slot::Streamed(todos::Listen::Keys);
    let has_escape = |page: &Runtime<todos::Todos>| {
        let source = page.active().get(&keys).expect("the keys are a source");
        printed(source)["keys"]
            .as_array()
            .is_some_and(|keys| keys.iter().any(|k| k == "Escape"))
    };
    assert!(!has_escape(&page), "nothing to close");
    assert!(first.subs.iter().any(|s| matches!(s, viewtree::SubPatch::Start { slot, source: Sub::Keys { .. } } if *slot == keys)));
    let tapped = page.send(todos::Msg::Tap("a".to_owned(), "a".to_owned()));
    assert!(has_escape(&page), "a todo is open, so Escape closes it");
    assert_eq!(tapped.subs.len(), 1, "only the keys moved");
    let again = page.send(todos::Msg::Fold(
        "urgent".to_owned(),
        components::Fold::Open,
    ));
    assert_eq!(again.subs, Vec::new(), "keys the same restart nothing");
    page.send(todos::Msg::Tap("a".to_owned(), String::new()));
    assert!(!has_escape(&page), "closed again");
}

/// A node of the worker's tree, standing for `c`.
fn tree_node(place: &Value, priced: &Value, children: &[Value]) -> Value {
    json!({"place": place, "term": {"kind": "ref", "todo": "c"}, "rule": [], "priced": priced, "children": children})
}

/// The list drawn for one open, unconfirmed todo `c` that the worker priced at `priced` and
/// placed at `place`, as the DOM shows it.
fn drawn_row(entry: Value, priced: &Value, place: &Value) -> Vec<viewtree::dom::Seen> {
    drawn_tree(entry, priced, &[tree_node(place, priced, &[])])
}

/// The list drawn for `c` as above, the worker's tree holding `tops` under the todos that no
/// situation is moved by.
fn drawn_tree(mut entry: Value, priced: &Value, tops: &[Value]) -> Vec<viewtree::dom::Seen> {
    entry["state"] = json!("open");
    entry["states"] = json!(["open"]);
    // Shown as source, so the line's title is its text.
    entry["unconfirmed"] = json!(true);
    // A todo has a price where the box says what it moves; its own term orders nothing.
    let sent = match (priced["v"].as_f64(), entry["loop"].is_null()) {
        (Some(price), true) => {
            vec![json!({"todo": "c", "price": {"type": "Open", "price": price}, "moves": ["calm"]})]
        }
        (Some(_) | None, _) => Vec::new(),
    };
    drawn_list(&[entry], &sent, priced, tops)
}

/// The list drawn for `entries`, the box's prices `sent` for them, and the worker's tree holding
/// `tops` under the todos that no situation is moved by, each group node at `priced`.
fn drawn_list(
    entries: &[Value],
    sent: &[Value],
    priced: &Value,
    tops: &[Value],
) -> Vec<viewtree::dom::Seen> {
    let (mut page, _) = Runtime::<todos::Todos>::start(todos::Flags {
        context: context(true),
        chain: "life".to_owned(),
        served: Vec::new(),
        now: 1_788_000_000_000,
    });
    if !sent.is_empty() {
        page.step(todos::Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside,
            at: None,
            ask: todos::Hold::Prices,
            reading: Reading::Val {
                v: Answer::Done {
                    body: Text::printed(
                        &json!({"at": "2026-08-29T10:00:00", "read": {}, "prices": sent, "works": []}),
                    ),
                },
            },
            behind: None,
        })));
    }
    let (_, asked) = page.step(todos::Msg::Host(Box::new(Input::Held {
        whose: viewtree::Whose::Outside,
        at: None,
        ask: todos::Hold::Fold,
        reading: Reading::Val {
            v: Answer::Done {
                body: Text::printed(&json!({"entries": entries, "at": "2026-08-29T10:00:00"})),
            },
        },
        behind: None,
    })));
    let n = asked
        .iter()
        .find_map(|e| match e {
            Effect::Other(AppEffect::Core {
                ask: todos::Ask::Tree { n },
                ..
            }) => Some(*n),
            _ => None,
        })
        .expect("the page asks for its tree");
    let tree = tree_node(
        &json!({"type": "All"}),
        priced,
        &[tree_node(&json!({"type": "Unattached"}), priced, tops)],
    );
    page.step(todos::Msg::Host(Box::new(Input::Answered {
        ask: todos::Ask::Tree { n },
        answer: Answer::Done {
            body: Text::printed(&tree),
        },
    })));
    // A folded card shows only its most urgent line's pie and title: open it for the row.
    page.step(todos::Msg::Fold(
        "unattached".to_owned(),
        components::Fold::Open,
    ));
    viewtree::dom::fresh(&<todos::Todos as viewtree::program::Program>::view(
        page.model(),
    ))
}

proptest! {
    /// Law: a todo on a loop draws its line with the loop's mark, which carries the Prodrome's
    /// sentence byte for byte, and no number, whatever the worker priced its `Ref(todo)` at.
    #[test]
    fn a_line_on_a_loop_shows_the_loop_and_no_number(
        on_loop in crate::common::a_loop(),
        entry in list_entry("c", &[]),
        priced in prop::sample::select(vec![json!({"type": "Value", "v": 0.4}), json!({"type": "Value", "v": null})]),
    ) {
        let mut entry = entry;
        entry["value"] = json!("absent");
        entry["loop"] = printed(&on_loop);
        let seen = drawn_row(entry, &priced, &json!({"type": "Todo", "v": "c"}));
        let line = line_of(&seen, "on a loopDo c").expect("the line is drawn");
        let marks = marks(std::slice::from_ref(line));
        prop_assert!(marks.iter().any(|(class, title)| class.contains("onloop") && title.as_deref() == Some(on_loop.text.as_str())), "{:?}", marks);
        prop_assert!(!marks.iter().any(|(class, _)| class.split(' ').any(|w| w == "pie")), "{:?}", marks);
    }

    /// Law: a priced todo draws its line with the gain of doing it in thousandths, not a pie and a
    /// percent, since a number kept in a hover title never reaches a phone.
    #[test]
    fn a_priced_line_draws_its_gain(entry in list_entry("c", &[]), percent in 0u32..=100) {
        let share = f64::from(percent) / 100.0;
        let mut entry = entry;
        entry["value"] = json!(share);
        entry["loop"] = Value::Null;
        entry["unlinked"] = json!("");
        let seen = drawn_row(entry, &json!({"type": "Value", "v": share}), &json!({"type": "Todo", "v": "c"}));
        prop_assert!(line_of(&seen, &format!("{}Do c", suzatary_todo::shown::gain(share))).is_some(), "{:?}", text_of(&seen));
    }

    /// Law: a todo that moves two situations is drawn under each, in the last section, which says
    /// it moves no situation. A situation under Fine is folded, so the levels stay below it.
    #[test]
    fn a_todo_is_drawn_under_each_situation_it_moves(entry in list_entry("c", &[]), percent in 0u32..70) {
        let share = f64::from(percent) / 100.0;
        let mut entry = entry;
        entry["loop"] = Value::Null;
        let priced = json!({"type": "Value", "v": share});
        let under = |situation: &str| tree_node(
            &json!({"type": "Situation", "v": situation}),
            &priced,
            &[tree_node(&json!({"type": "Todo", "v": "c"}), &priced, &[])],
        );
        let seen = drawn_tree(entry, &priced, &[under("calm"), under("quiet")]);
        prop_assert_eq!(rows_of(&seen, "c"), 2, "{:?}", text_of(&seen));
        prop_assert!(line_of(&seen, "Moves no situation").is_some(), "{:?}", text_of(&seen));
    }

    /// Law: the page asks the worker to stand a todo under each situation its record moves, whether
    /// or not the box priced it, so a todo with a move and no price is never put under "Moves no
    /// situation".
    #[test]
    fn a_move_without_a_price_still_places_the_todo(
        entry in list_entry("c", &[]),
        moves in prop::sample::subsequence(vec!["calm", "quiet"], 1..=2),
    ) {
        let mut entry = entry;
        entry["state"] = json!("open");
        entry["states"] = json!(["open"]);
        entry["moves"] = json!(moves);
        let (mut page, _) = Runtime::<todos::Todos>::start(todos::Flags {
            context: context(true),
            chain: "life".to_owned(),
            served: Vec::new(),
            now: 1_788_000_000_000,
        });
        let (_, asked) = page.step(todos::Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside,
            at: None,
            ask: todos::Hold::Fold,
            reading: Reading::Val {
                v: Answer::Done {
                    body: Text::printed(&json!({"entries": [entry], "at": "2026-08-29T10:00:00"})),
                },
            },
            behind: None,
        })));
        let question = asked.iter().find_map(|e| match e {
            Effect::Other(AppEffect::Core { ask: todos::Ask::Tree { .. }, .. }) => Some(format!("{e:?}")),
            _ => None,
        }).expect("the page asks for its tree");
        prop_assert!(question.contains(&format!("moves: {moves:?}")), "{question}");
    }

    /// Law: a situation draws its level as its pie and whole percent, with the mark "situation",
    /// and never a chip that says a price moved it.
    #[test]
    fn a_situation_is_never_a_priced_row(entry in list_entry("c", &[]), percent in 0u32..=100) {
        let share = f64::from(percent) / 100.0;
        let mut entry = entry;
        entry["value"] = json!(share);
        entry["loop"] = Value::Null;
        entry["unlinked"] = json!("");
        let seen = drawn_row(entry, &json!({"type": "Value", "v": share}), &json!({"type": "Situation", "v": "c"}));
        prop_assert!(line_of(&seen, &format!("{percent}%Do csituation")).is_some(), "{:?}", text_of(&seen));
        prop_assert!(!marks(&seen).iter().any(|(class, _)| class.split(' ').any(|w| w == "raised")));
    }
}

/// An open action `id` at the own fulfillment `value`, shown as its source.
fn action(id: &str, value: f64) -> Value {
    json!({
        "todo": id, "state": "open", "states": ["open"], "at": "", "claimed": "", "value": value,
        "loop": Value::Null, "unlinked": "", "moves": [], "recurring": false, "noted": [], "unconfirmed": true, "conflicts": {},
        "authored": {
            "rich": {"body": {"kind": "source"}, "detail": {"kind": "source"}, "rationale": {"kind": "source"}, "waiting_on": {"kind": "source"}},
            "block": {"kind": "todo", "name": "todo"}, "created": "2026-08-01", "body": format!("Do {id}"), "text": format!("Do {id}"),
            "detail": "", "waiting_on": "", "rationale": [], "spec": {"kind": "flat", "value": value},
            "actor": "ada", "at": "2026-08-01T09:00:00", "source": Value::Null, "subtodos": [],
        },
        "candidates": [], "stream": [],
    })
}

/// The todos of the list's rows, in the order they are drawn.
fn row_order(seen: &[viewtree::dom::Seen]) -> Vec<String> {
    seen.iter()
        .flat_map(|node| match node {
            viewtree::dom::Seen::Element { attrs, kids, .. } => {
                let is_row = attrs
                    .get("class")
                    .is_some_and(|c| c.split(' ').any(|w| w == "row"));
                attrs
                    .get("data-todo")
                    .filter(|_| is_row)
                    .cloned()
                    .into_iter()
                    .chain(row_order(kids))
                    .collect()
            }
            _ => Vec::new(),
        })
        .collect()
}

proptest! {
    /// Law (the owner's list on the phone rests on it): in a store that prices, the page draws its
    /// rows in the order of `todos open`, `suzatary_plan::listed::by_number` over each row's price:
    /// two prices one whole percent cannot tell apart stand in price order, and an action that moves
    /// no situation stands below every price whatever its own fulfillment.
    #[test]
    fn a_priced_list_stands_in_the_order_of_todos_open(
        prices in proptest::collection::btree_set(9500u32..10000, 2..7),
        own in 0u32..100,
        reversed in any::<bool>(),
    ) {
        let priced: Vec<(String, Option<f64>)> = prices
            .iter()
            .enumerate()
            .map(|(at, p)| (format!("t{at}"), Some(f64::from(*p) / 10000.0)))
            .chain([("n".to_owned(), None)])
            .collect();
        let entries: Vec<Value> = priced
            .iter()
            .map(|(id, _)| action(id, f64::from(own) / 100.0))
            .collect();
        let wire: Vec<Value> = priced
            .iter()
            .filter_map(|(id, price)| Some(json!({"todo": id, "price": {"type": "Open", "price": (*price)?}, "moves": ["calm"]})))
            .collect();
        let mut tops: Vec<Value> = priced
            .iter()
            .map(|(id, _)| tree_node(&json!({"type": "Todo", "v": id}), &json!({"type": "Value", "v": 0.5}), &[]))
            .collect();
        if reversed {
            tops.reverse();
        }
        let seen = drawn_list(&entries, &wire, &json!({"type": "Value", "v": null}), &tops);
        let mut want = priced.clone();
        want.sort_by(|(_, a), (_, b)| suzatary_plan::listed::by_number(*a, *b));
        let want: Vec<String> = want.into_iter().map(|(id, _)| id).collect();
        prop_assert_eq!(row_order(&seen), want);
    }
}

/// The smallest element whose text holds `title`, depth first.
fn line_of<'s>(seen: &'s [viewtree::dom::Seen], title: &str) -> Option<&'s viewtree::dom::Seen> {
    seen.iter().find_map(|node| match node {
        viewtree::dom::Seen::Element { kids, .. } => line_of(kids, title).or_else(|| {
            text_of(std::slice::from_ref(node))
                .contains(title)
                .then_some(node)
        }),
        _ => None,
    })
}

/// Every element's class and title beneath `seen`.
fn marks(seen: &[viewtree::dom::Seen]) -> Vec<(String, Option<String>)> {
    seen.iter()
        .flat_map(|node| match node {
            viewtree::dom::Seen::Element { attrs, kids, .. } => {
                let mut out = vec![(
                    attrs.get("class").cloned().unwrap_or_default(),
                    attrs.get("title").cloned(),
                )];
                out.extend(marks(kids));
                out
            }
            _ => Vec::new(),
        })
        .collect()
}

proptest! {
    /// Law: the Flat grouping draws every open todo as a row and no group head or peek.
    #[test]
    fn flat_draws_every_open_todo_as_a_row_and_no_group_head(
        a in list_entry("a", &[]),
        c in list_entry("c", &[]),
    ) {
        let open = |mut e: Value| {
            e["state"] = json!("open");
            e["states"] = json!(["open"]);
            e["unconfirmed"] = json!(true);
            e
        };
        let (mut page, _) = Runtime::<todos::Todos>::start(todos::Flags {
            context: context(true),
            chain: "life".to_owned(),
            served: Vec::new(),
            now: 1_788_000_000_000,
        });
        page.step(todos::Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside,
            at: None,
            ask: todos::Hold::Fold,
            reading: Reading::Val { v: Answer::Done { body: Text::printed(&json!({"entries": [open(a), open(c)], "at": "2026-08-29T10:00:00"})) } },
            behind: None,
        })));
        let (_, asked) = page.step(todos::Msg::By(todos::Grouping::Flat));
        let n = asked
            .iter()
            .find_map(|e| match e {
                Effect::Other(AppEffect::Core { ask: todos::Ask::Tree { n }, .. }) => Some(*n),
                _ => None,
            })
            .expect("the page asks for its tree");
        let node = |place: Value, children: Vec<Value>| {
            json!({"place": place, "term": {"kind": "ref", "todo": "a"}, "rule": [], "priced": {"type": "Value", "v": 0.4}, "children": children})
        };
        let todo = |t: &str| node(json!({"type": "Todo", "v": t}), Vec::new());
        page.step(todos::Msg::Host(Box::new(Input::Answered {
            ask: todos::Ask::Tree { n },
            answer: Answer::Done { body: Text::printed(&node(json!({"type": "All"}), vec![todo("a"), todo("c")])) },
        })));
        let seen = viewtree::dom::fresh(&<todos::Todos as viewtree::program::Program>::view(page.model()));
        prop_assert!(line_of(&seen, "Do a").is_some() && line_of(&seen, "Do c").is_some());
        prop_assert!(!marks(&seen).iter().any(|(class, _)| class.split(' ').any(|w| w == "groupfold" || w == "peek")));
    }
}

/// How many rows of the list stand for `todo`.
fn rows_of(seen: &[viewtree::dom::Seen], todo: &str) -> usize {
    seen.iter()
        .map(|node| match node {
            viewtree::dom::Seen::Element { attrs, kids, .. } => {
                usize::from(attrs.get("data-todo").is_some_and(|t| t == todo)) + rows_of(kids, todo)
            }
            _ => 0,
        })
        .sum()
}

/// Another device's reading is not the answer to this device's act. The act's change is pending; a prices
/// reading whose heads do not hold it is a reading, held behind what the person sees, and the one whose heads
/// do hold it is the person's and ends the write.
#[test]
fn another_devices_prices_are_not_the_answer_to_an_act() {
    use std::collections::BTreeSet;
    use viewtree::state::ObjectKey;
    use viewtree::{At, Hearing, Whose};
    let (mut page, _) = Runtime::<todos::Todos>::start(todos::Flags {
        context: context(true),
        chain: "life".to_owned(),
        served: Vec::new(),
        now: 1_788_000_000_000,
    });
    let prices = || {
        todos::Msg::Host(Box::new(Input::Held {
            whose: viewtree::Whose::Outside,
            at: None,
            ask: todos::Hold::Prices,
            reading: Reading::Val {
                v: Answer::Done {
                    body: Text::printed(
                        &json!({"at": "2026-08-29T10:00:00", "read": {}, "prices": [], "works": []}),
                    ),
                },
            },
            behind: None,
        }))
    };
    let state = |heads: &[&str]| At {
        read: [(
            "life".to_owned(),
            heads.iter().map(|h| (*h).to_owned()).collect(),
        )]
        .into(),
        waiting: Vec::new(),
        refused: Vec::new(),
    };
    let write = ObjectKey("mine".to_owned());
    let mine = BTreeSet::from([write.clone()]);
    page.pend(write.clone(), []);
    let prices_source = <todos::Todos as viewtree::Program>::holds(&prices());
    let theirs = state(&["theirs"]).named(&mine);
    let (_, whose) = page.hear(prices(), Hearing::Reading, &theirs);
    assert_eq!(whose, Whose::Outside);
    assert!(
        page.pending(prices_source.as_ref()).any(|w| *w == write),
        "their fold does not end my write"
    );
    let joined = state(&["theirs", "mine"]).named(&mine);
    let (_, whose) = page.hear(prices(), Hearing::Reading, &joined);
    assert_eq!(whose, Whose::Person);
    assert!(
        page.pending(prices_source.as_ref()).next().is_none(),
        "the state that holds my write ends it"
    );
}
