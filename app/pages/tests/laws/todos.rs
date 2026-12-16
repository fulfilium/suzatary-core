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
                acting: Acting::Verb(Verb::Done)
            }),
            json!({"type": "Answered", "answer": {"type": "Taken"}, "held": false})
        ))),
        keys.prop_map(move |k| host(Input::Heard {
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
        let held = |ask: todos::Hold, v: Value| todos::Msg::Host(Box::new(Input::Held {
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
        let (_, moved) = page.step(todos::Msg::Host(Box::new(Input::Heard {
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

/// One step of the world one todo's line lives in: this tab seals its next act, the box takes the
/// oldest act it has not taken, the tab drops the newest act it holds (a reset, or a store the box
/// no longer serves), a reading of the tab's replica arrives `later` steps of five seconds after
/// the last, or the worker answers the last tree asked.
#[derive(Debug, Clone, Copy)]
enum World {
    Seal,
    Take,
    Drop,
    Read { later: u32 },
    Grow,
}

#[derive(Debug, Clone, Copy, Default)]
struct Act {
    taken: bool,
    dropped: bool,
}

fn drawn(page: &Runtime<todos::Todos>, todo: &str) -> bool {
    fn row(seen: &viewtree::dom::Seen, todo: &str) -> bool {
        match seen {
            viewtree::dom::Seen::Element { attrs, kids, .. } => {
                (attrs
                    .get("class")
                    .is_some_and(|c| c.split(' ').any(|w| w == "row"))
                    && attrs.get("data-todo").is_some_and(|t| t == todo))
                    || kids.iter().any(|k| row(k, todo))
            }
            _ => false,
        }
    }
    viewtree::dom::fresh(&<todos::Todos as viewtree::program::Program>::view(
        page.model(),
    ))
    .iter()
    .any(|s| row(s, todo))
}

/// The price a tree question's members give `a`, printed as the page asks it; `None` when it does not
/// ask for `a`.
fn priced_a(asked: &str) -> Option<f64> {
    let member = &asked[asked.find("todo: \"a\"")?..];
    let worth =
        &member[member.find("worth: Value { v: Some(")? + "worth: Value { v: Some(".len()..];
    worth[..worth.find(')')?].parse().ok()
}

/// The instant `step` five-second steps after the first reading.
fn instant(step: u32) -> String {
    let t = 5 * step;
    format!("2026-09-04T12:{:02}:{:02}.000000", t / 60, t % 60)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Law: this tab's acts on todo `a` alternate Done and Undo by their index, each stamped ten
    /// seconds after the one before, so a reading can name an act it does not yet believe. A reading
    /// is folded from the tab's replica, so it names every act the tab holds and none it dropped.
    /// Whatever order the seals, the box's takings, the drops, the readings and the trees come in,
    /// `a`'s line is in sight from the seal of an act that leaves it open until the next seal or
    /// drop, and out of sight once the box has every act the tab holds and a current tree drawn from
    /// a reading that believes the newest of them, a Done, whatever was dropped after it.
    #[test]
    fn a_line_an_act_leaves_open_never_leaves_the_list(
        entry in list_entry("a", &[]),
        world in proptest::collection::vec(prop_oneof![
            Just(World::Seal),
            Just(World::Take),
            Just(World::Drop),
            Just(World::Grow),
            (0u32..4).prop_map(|later| World::Read { later }),
        ], 1..32),
    ) {
        let act_at = |k: usize| instant(2 * u32::try_from(k).expect("few acts") + 1);
        let opens = |k: usize| k % 2 == 1;
        let held = |ask: todos::Hold, v: Value| todos::Msg::Host(Box::new(Input::Held {
            ask,
            reading: Reading::Val { v: Answer::Done { body: Text::printed(&v) } },
            behind: None,
        }));
        let live = |acts: &[Act]| (0..acts.len()).filter(|k| !acts[*k].dropped).collect::<Vec<_>>();
        let price = |open: bool| if open { 0.4 } else { 1.0 };
        let open_at = |acts: &[Act], step: u32| {
            live(acts).into_iter().rev().find(|k| act_at(*k) <= instant(step)).is_none_or(opens)
        };
        let reading = |acts: &[Act], step: u32| {
            let open = open_at(acts, step);
            let state = if open { "open" } else { "completed" };
            let mut e = entry.clone();
            e["value"] = json!(price(open));
            e["loop"] = Value::Null;
            e["state"] = json!(state);
            e["states"] = json!([state]);
            e["stream"] = json!(live(acts).into_iter().map(|k| format!("n{k}")).collect::<Vec<_>>());
            held(todos::Hold::Fold, json!({"entries": [e], "at": instant(step)}))
        };
        let unsent = |acts: &[Act]| {
            let acts: Vec<Value> = live(acts).into_iter().filter(|k| !acts[*k].taken).map(|k| json!({"todo": "a", "name": format!("n{k}"), "at": act_at(k)})).collect();
            let todos = if acts.is_empty() { json!({}) } else { json!({"a": "Sending"}) };
            held(todos::Hold::Unsent, json!({"todos": todos, "acts": acts, "refused": [], "stranded": 0, "losses": [], "waiting": 0}))
        };
        let (mut page, _) = Runtime::<todos::Todos>::start(todos::Flags { context: context(true), chain: "life".to_owned(), served: Vec::new(), now: 1_788_000_000_000 });
        // The worker answers each tree asked: `a` under a section when asked for, priced as the
        // question's members price it, so a line a Done prices whole sits in a card folded by default.
        let node = |place: Value, v: f64, children: Vec<Value>| {
            json!({"place": place, "term": {"kind": "ref", "todo": "a"}, "rule": [], "priced": {"type": "Value", "v": v}, "children": children})
        };
        let grown = |a: Option<f64>| {
            let lines = a.map_or_else(Vec::new, |v| {
                vec![node(json!({"type": "Unattached"}), v, vec![node(json!({"type": "Todo", "v": "a"}), v, Vec::new())])]
            });
            Text::printed(&node(json!({"type": "All"}), a.unwrap_or(1.0), lines))
        };
        let mut acts: Vec<Act> = Vec::new();
        let mut step = 0u32;
        // The last tree asked and not yet answered: its number, and the price its members give `a`
        // when it asks for `a`, which is all the worker prices it from.
        let mut asked: Option<(u32, Option<f64>)> = None;
        let tree = |effects: Vec<Effect<todos::Ask>>| {
            effects.into_iter().filter_map(|e| match e {
                Effect::Other(AppEffect::Core { ask: todos::Ask::Tree { n }, .. }) => Some((n, priced_a(&format!("{e:?}")))),
                _ => None,
            }).next_back()
        };
        let grow = |page: &mut Runtime<todos::Todos>, (n, a): (u32, Option<f64>)| {
            page.send(todos::Msg::Host(Box::new(Input::Answered { ask: todos::Ask::Tree { n }, answer: Answer::Done { body: grown(a) } }))).effects
        };
        let first = page.send(reading(&acts, 0)).effects;
        if let Some(t) = tree(first) {
            prop_assert!(tree(grow(&mut page, t)).is_none());
        }
        // Whether the line has been in sight since the last seal or drop, whether a reading came
        // since then, and whether a drop waits for the reading of the replica it moved, which the
        // tab always folds: until it comes, the reading drawn still names the dropped act.
        let (mut back, mut read, mut dropping) = (true, true, false);
        for w in world {
            let effects = match w {
                World::Seal => {
                    acts.push(Act::default());
                    (back, read) = (false, false);
                    page.send(unsent(&acts)).effects
                }
                World::Take => match live(&acts).into_iter().find(|k| !acts[*k].taken) {
                    Some(k) => {
                        acts[k].taken = true;
                        page.send(unsent(&acts)).effects
                    }
                    None => Vec::new(),
                },
                World::Drop => match live(&acts).last() {
                    Some(&k) => {
                        acts[k].dropped = true;
                        (back, read, dropping) = (false, false, true);
                        page.send(unsent(&acts)).effects
                    }
                    None => Vec::new(),
                },
                World::Read { later } => {
                    step += later;
                    (read, dropping) = (true, false);
                    page.send(reading(&acts, step)).effects
                }
                World::Grow => asked.take().map(|t| grow(&mut page, t)).unwrap_or_default(),
            };
            asked = tree(effects).or(asked);
            let pending = asked;
            let shown = drawn(&page, "a");
            let held_acts = live(&acts);
            let last = held_acts.last().copied();
            let said = format!("{w:?} acts {acts:?} at {step}");
            if dropping {
                back = false;
            } else if last.is_none_or(opens) {
                prop_assert!(shown || !back, "once back, a's line stays in sight until the next seal or drop: {said}");
                prop_assert!(shown || pending.is_some(), "a tree drawn after an act that leaves a open shows its line: {said}");
                back = shown;
            } else if let Some(k) = last.filter(|k| read && pending.is_none() && held_acts.iter().all(|k| acts[*k].taken) && act_at(*k) <= instant(step)) {
                prop_assert!(!shown, "a Done the box took and the reading believes takes {k}'s line out of sight, whatever was dropped: {said}");
            }
        }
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
        page.step(todos::Msg::Host(Box::new(Input::Held {
            ask: todos::Hold::Prices,
            reading: Reading::Val {
                v: Answer::Done {
                    body: Text::printed(&json!({"at": "2026-08-29T10:00:00", "prices": sent})),
                },
            },
            behind: None,
        })));
    }
    let (_, asked) = page.step(todos::Msg::Host(Box::new(Input::Held {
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
        let (_, asked) = page.step(todos::Msg::Host(Box::new(Input::Held {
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
            "rich": {"body": Value::Null, "detail": Value::Null, "rationale": Value::Null, "waiting_on": Value::Null,
                "keys": {"body": Value::Null, "detail": Value::Null, "rationale": Value::Null, "waiting_on": Value::Null}},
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
        page.step(todos::Msg::Host(Box::new(Input::Held {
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

proptest! {
    /// Law: a group's line shows the rule `Group::rule` words for its term, under the line.
    #[test]
    fn a_group_line_shows_its_rule(entry in list_entry("c", &[])) {
        use prodrome_term::term::{KernelF, Term, TermF};
        let member = |entity: &str| prodrome_term::term::Member {
            weight: 1.0,
            term: Term::new(TermF::Ref { store: None, entity: entity.to_owned() }),
        };
        let term = Term::new(TermF::Kernel(KernelF::Mean { members: vec![member("a"), member("b")], p: -4.0 }));
        let rule = suzatary_record::group::Group::of(&term).expect("a group").rule(&|id| id.to_owned());
        let mut entry = entry;
        entry["state"] = json!("open");
        entry["states"] = json!(["open"]);
        entry["value"] = json!("absent");
        entry["unconfirmed"] = json!(true);
        let (mut page, _) = Runtime::<todos::Todos>::start(todos::Flags {
            context: context(true),
            chain: "life".to_owned(),
            served: Vec::new(),
            now: 1_788_000_000_000,
        });
        let (_, asked) = page.step(todos::Msg::Host(Box::new(Input::Held {
            ask: todos::Hold::Fold,
            reading: Reading::Val { v: Answer::Done { body: Text::printed(&json!({"entries": [entry], "at": "2026-08-29T10:00:00"})) } },
            behind: None,
        })));
        let n = asked
            .iter()
            .find_map(|e| match e {
                Effect::Other(AppEffect::Core { ask: todos::Ask::Tree { n }, .. }) => Some(*n),
                _ => None,
            })
            .expect("the page asks for its tree");
        let node = |place: Value, rule: &[String], children: Vec<Value>| {
            json!({"place": place, "term": {"kind": "ref", "todo": "c"}, "rule": rule, "priced": {"type": "Value", "v": 0.4}, "children": children})
        };
        let tree = node(json!({"type": "All"}), &[], vec![node(
            json!({"type": "Unattached"}),
            &[],
            vec![node(json!({"type": "Todo", "v": "c"}), &rule, Vec::new())],
        )]);
        page.step(todos::Msg::Host(Box::new(Input::Answered {
            ask: todos::Ask::Tree { n },
            answer: Answer::Done { body: Text::printed(&tree) },
        })));
        let seen = viewtree::dom::fresh(&<todos::Todos as viewtree::program::Program>::view(page.model()));
        let shown = text_of(&seen);
        // The first line lists every member by id; the heading stands over them.
        for line in rule.iter().skip(1) {
            prop_assert!(shown.contains(line.as_str()), "{} in {}", line, shown);
        }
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
