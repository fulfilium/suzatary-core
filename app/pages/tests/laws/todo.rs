use crate::common::*;

fn todo_entry() -> impl Strategy<Value = Value> {
    (
        prop::sample::select(vec!["open", "completed"]),
        any::<bool>(),
        any::<bool>(),
        standing(),
        0usize..3,
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(|(state, unconfirmed, rendered, (value, on_loop, unlinked), subs, waiting, conflicted)| {
            let drawing = |field: &str, v: &str| match (unconfirmed, rendered) {
                (true, true | false) => json!({"kind": "source"}),
                (false, true) => json!({"kind": "drawn", "name": format!("k-{field}"), "html": format!("<p>{v}</p>")}),
                (false, false) => json!({"kind": "awaited", "name": format!("k-{field}")}),
            };
            json!({
                "todo": "renewcard", "state": state, "states": if conflicted { json!([state, "open"]) } else { json!([state]) },
                "at": if state == "open" { "" } else { "2026-09-02T10:00:00" }, "claimed": "", "value": value,
                "loop": on_loop, "unlinked": unlinked, "moves": [], "recurring": false, "noted": [], "unconfirmed": unconfirmed,
                "conflicts": if conflicted { json!({"Authored": ["a1", "a2"]}) } else { json!({}) },
                "authored": {
                    "rich": {"body": drawing("body", "Renew"), "detail": drawing("detail", "Soon"),
                        "rationale": {"kind": "source"}, "waiting_on": {"kind": "source"}},
                    "block": {"kind": "todo", "name": "todo"}, "created": "2026-08-01", "body": "*Renew* the card", "text": "Renew the card",
                    "detail": "Soon", "waiting_on": if waiting { "the bank" } else { "" }, "rationale": ["it expires"],
                    "spec": {"kind": "recur", "todo": "renewcard", "term": {"kind": "curve", "points": [
                        {"at": "2026-09-01T00:00:00", "value": 0.7}, {"at": "2026-09-15T00:00:00", "value": 0.3}]}},
                    "actor": "ada", "at": "2026-08-01T09:00:00", "source": Value::Null,
                    "subtodos": (0..subs).map(|i| json!({"body": format!("step {i}"), "done": i == 0})).collect::<Vec<_>>(),
                },
                "candidates": [], "stream": ["a1"],
            })
        })
}

fn todo_payload() -> impl Strategy<Value = Value> {
    (todo_entry(), any::<bool>(), any::<bool>()).prop_map(|(entry, priced, builder)| {
        json!({
            "todo": "renewcard", "at": "2026-09-04T12:00:00", "entry": entry,
            "why": if priced {
                json!({"type": "Priced", "heading": "Why this number, 30.0%", "says": "30.0%: a ramp.",
                    "parts": [{"says": "a: 30.0%", "parts": []}]})
            } else {
                json!({"type": "Unpriced", "says": "Nobody has said how urgent this is yet."})
            },
            "stream": [
                {"hash": "a1", "parents": [], "literal": "Created(...)", "holds": "event", "kind": "Created", "todo": "renewcard",
                    "actor": "ada", "at": "2026-08-01T09:00:00", "note": "", "reverses": {"kind": "nothing"}},
                {"hash": "a2", "parents": ["a1"], "literal": "Completed(...)", "holds": "event", "kind": "Completed", "todo": "renewcard",
                    "actor": "ada", "at": "2026-08-02T09:00:00", "note": "", "reverses": {"kind": "undo", "of": "a1"}},
            ],
            "diffs": {"a1": [{"field": "body", "before": "", "after": "'Renew'"}]},
            "parts": [{"todo": "a", "title": "A", "counts": {"type": "Most"}},
                {"todo": "b", "title": "B", "counts": {"type": "LessThan", "title": "A"}}],
            "moves": [], "context": [],
            "calibrated": [{"group": "g", "object": "g1", "actor": "ada", "at": "2026-08-03T09:00:00", "changes": [{"field": "weight of renewcard", "before": "1", "after": "2"}]}],
            "links": {"out": [{"todo": "other", "state": "open", "value": 0.5, "loop": Value::Null, "unlinked": "", "unconfirmed": false}], "in": []},
            "builder": if builder { json!("build") } else { Value::Null },
        })
    })
}

fn todo_answer() -> impl Strategy<Value = Input<todo::Hold, todo::Ask>> {
    todo_asked().prop_map(|(ask, answer)| Input::Answered { ask, answer })
}

fn todo_heard() -> impl Strategy<Value = todo::Msg> {
    use todo::Msg;
    let fold = (todo_entry(), 0u8..3).prop_map(|(e, held)| match held {
        0 => Value::Null,
        1 => json!({"entries": [], "at": "2026-09-04T12:00:00"}),
        _ => json!({"entries": [e], "at": "2026-09-04T12:00:00"}),
    });
    let unsent = (0u32..2).prop_map(|waiting| {
        json!({"todos": {}, "acts": [], "refused": [], "stranded": 0, "losses": ["h1"], "waiting": waiting})
    });
    prop_oneof![
        held::<todo::Hold, todo::Ask, prosopon::Never>(todo::Hold::Page, todo_payload())
            .prop_map(|i| Msg::Host(Box::new(i))),
        held::<todo::Hold, todo::Ask, prosopon::Never>(todo::Hold::Fold, fold)
            .prop_map(|i| Msg::Host(Box::new(i))),
        held::<todo::Hold, todo::Ask, prosopon::Never>(todo::Hold::Unsent, unsent)
            .prop_map(|i| Msg::Host(Box::new(i))),
        todo_answer().prop_map(|i| Msg::Host(Box::new(i))),
    ]
}

fn todo_msg() -> impl Strategy<Value = todo::Msg> {
    use todo::{DeferMsg, EditMsg, Msg};
    prop_oneof![
        4 => todo_heard(),
        1 => any::<bool>().prop_map(|w| Msg::Host(Box::new(Input::Context(context(w))))),
        1 => prop::sample::select(vec![Verb::Done, Verb::Cancel, Verb::Reopen, Verb::Confirm])
            .prop_map(Msg::Run),
        1 => words().prop_map(Msg::Note),
        1 => any::<bool>().prop_map(|o| Msg::Edit(EditMsg::Toggle(o))),
        1 => words().prop_map(|w| Msg::Edit(EditMsg::Body(w))),
        1 => words().prop_map(|w| Msg::Edit(EditMsg::Waiting(w))),
        1 => Just(Msg::Edit(EditMsg::Reprice)),
        1 => Just(Msg::Edit(EditMsg::Price(
            suzatary_pages::form::PriceMsg::Kind(suzatary_pages::form::Kind::Periodic)
        ))),
        1 => Just(Msg::Edit(EditMsg::Save)),
        1 => Just(Msg::Edit(EditMsg::Cancel)),
        1 => any::<bool>().prop_map(|o| Msg::Defer(DeferMsg::Toggle(o))),
        1 => prop::sample::select(vec!["2026-10-01", "not a day"])
            .prop_map(|d| Msg::Defer(DeferMsg::Day(d.to_owned()))),
        1 => Just(Msg::Defer(DeferMsg::Send)),
        1 => (0usize..3).prop_map(Msg::Tick),
        1 => Just(Msg::Retry),
        1 => Just(Msg::Build),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn todo_laws(writes: bool, msgs in proptest::collection::vec(todo_msg(), 0..16)) {
        page_laws::<todo::Todo>(|| todo::Flags {
            context: context(writes),
            chain: "life".to_owned(),
            id: "renewcard".to_owned(),
            now: 1_788_000_000_000,
        }, &msgs);
    }
}

proptest! {
    /// Law: the thirty days stand only under a number, draw a placeholder only while an ask for them is open,
    /// and once drawn leave only with the number or by their own next answer.
    #[test]
    fn the_thirty_days_wait_only_while_they_are_asked_for(
        msgs in proptest::collection::vec(prop_oneof![3 => todo_heard(), 1 => todo_msg()], 0..24),
    ) {
        let (mut page, asked) = Runtime::<todo::Todo>::start(todo::Flags {
            context: context(true),
            chain: "life".to_owned(),
            id: "renewcard".to_owned(),
            now: 1_788_000_000_000,
        });
        let asks = |effects: &[Effect<todo::Ask>]| {
            effects.iter().filter(|e| matches!(e, Effect::Other(AppEffect::Core { ask: todo::Ask::Thirty, .. }))).count()
        };
        let mut open = asks(&asked.effects);
        let mut drawn = false;
        for msg in msgs {
            let answers = matches!(&msg, todo::Msg::Host(input) if matches!(**input, Input::Answered { ask: todo::Ask::Thirty, .. }));
            if answers {
                open = open.saturating_sub(1);
            }
            open += asks(&page.step(msg).1);
            let seen = viewtree::dom::fresh(&<todo::Todo as viewtree::program::Program>::view(page.model()));
            let place = classed(&seen, "curvebox");
            let waits = place.is_some_and(|b| classed(std::slice::from_ref(b), "placeholder").is_some());
            let numbered = classed(&seen, "todopct").is_some_and(|n| text_of(std::slice::from_ref(n)).ends_with('%'));
            prop_assert!(!waits || open > 0, "a placeholder with no ask open: {:?}", page.model());
            prop_assert!(place.is_none() || numbered, "a box under no number: {:?}", page.model());
            let stands = place.is_some() && !waits;
            prop_assert!(!drawn || stands || answers || !numbered, "a drawn curve went and its number did not: {:?}", page.model());
            drawn = stands;
        }
    }
}

/// Law: a goal's lines are drawn beside its numbers only when both were read from the same events
/// of the todo, whichever of the two is the older.
#[test]
fn a_goals_lines_stand_only_beside_numbers_of_the_same_events() {
    use proptest::strategy::ValueTree as _;

    let lines = |numbers: &[&str], days: &[&str]| {
        let (now, later) = (
            json!({"t": 1_788_000_000.0, "v": 0.6}),
            json!({"t": 1_789_296_000.0, "v": 0.4}),
        );
        let left = json!({
            "window": {"from": 1_786_704_000.0, "now": 1_788_000_000.0, "to": 1_789_296_000.0},
            "past": [], "now": now, "after": [later], "label": "If you do it, 60%."
        });
        let said = json!({"stream": days, "own": {"type": "Nothing"},
            "goals": [{"goal": "tidiness", "fork": {"left": left, "done": [now]}}]});
        let mut payload = todo_payload()
            .new_tree(&mut proptest::test_runner::TestRunner::deterministic())
            .expect("a payload")
            .current();
        payload["entry"]["stream"] = json!(numbers);
        payload["entry"]["state"] = json!("open");
        payload["entry"]["states"] = json!(["open"]);
        payload["moves"] = json!([{"due": "2026-09-10", "goals": [
            {"goal": "tidiness", "now": 0.6, "done": 0.7, "missed": 0.4, "left": 0.4}]}]);
        let fold = json!({"entries": [payload["entry"]], "at": "2026-09-04T12:00:00"});
        let held = |ask, body: &Value| {
            todo::Msg::Host(Box::new(Input::Held {
                whose: viewtree::Whose::Outside,
                at: None,
                ask,
                reading: Reading::Val {
                    v: Answer::Done {
                        body: Text::printed(body),
                    },
                },
                behind: None,
            }))
        };
        let (mut page, _) = Runtime::<todo::Todo>::start(todo::Flags {
            context: context(true),
            chain: "life".to_owned(),
            id: "renewcard".to_owned(),
            now: 1_788_000_000_000,
        });
        page.step(held(todo::Hold::Fold, &fold));
        page.step(held(todo::Hold::Page, &payload));
        page.step(todo::Msg::Host(Box::new(Input::Answered {
            ask: todo::Ask::Thirty,
            answer: Answer::Done {
                body: Text::printed(&said),
            },
        })));
        let seen = viewtree::dom::fresh(&<todo::Todo as viewtree::program::Program>::view(
            page.model(),
        ));
        let goal = classed(&seen, "goalwork").expect("the goal's numbers stand");
        classed(std::slice::from_ref(goal), "goalleft").is_some()
    };
    assert!(lines(&["a1", "a2"], &["a1", "a2"]));
    assert!(
        !lines(&["a1", "a2"], &["a1"]),
        "lines from before the numbers"
    );
    assert!(
        !lines(&["a1"], &["a1", "a2"]),
        "numbers from before the lines"
    );
}

/// The first element of `seen` whose class holds `class`, depth first.
fn classed<'s>(seen: &'s [viewtree::dom::Seen], class: &str) -> Option<&'s viewtree::dom::Seen> {
    seen.iter().find_map(|node| match node {
        viewtree::dom::Seen::Element { attrs, kids, .. } => attrs
            .get("class")
            .is_some_and(|c| c.split(' ').any(|w| w == class))
            .then_some(node)
            .or_else(|| classed(kids, class)),
        _ => None,
    })
}

proptest! {
    /// Law: a todo on a loop shows, where its number stands, the Prodrome's sentence for the loop
    /// byte for byte, and no number anywhere on its page.
    #[test]
    fn a_todo_on_a_loop_shows_the_loop_and_no_number(
        on_loop in a_loop(),
        payload in todo_payload(),
        writes: bool,
    ) {
        let mut payload = payload;
        payload["entry"]["value"] = json!("absent");
        payload["entry"]["loop"] = printed(&on_loop);
        payload["links"] = json!({"out": [], "in": []});
        payload["why"] = json!({"type": "Unpriced", "says": format!("It has no number now: it is {}.", on_loop.text)});
        let (mut page, _) = Runtime::<todo::Todo>::start(todo::Flags {
            context: context(writes),
            chain: "life".to_owned(),
            id: "renewcard".to_owned(),
            now: 1_788_000_000_000,
        });
        page.step(todo::Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside,
            at: None,
            ask: todo::Hold::Page,
            reading: Reading::Val { v: Answer::Done { body: Text::printed(&payload) } },
            behind: None,
        })));
        let seen = viewtree::dom::fresh(&<todo::Todo as viewtree::program::Program>::view(page.model()));
        let shown = classed(&seen, "todopct").expect("the page draws its standing");
        prop_assert_eq!(text_of(std::slice::from_ref(shown)), on_loop.text.clone());
        prop_assert!(classed(&seen, "pie").is_none(), "no number is drawn: {:?}", seen);
    }

    /// Law: a todo that does not link draws the library's sentence byte for byte (an unknown
    /// todo, a call that did not expand, a term deeper than the bound) and no number.
    #[test]
    fn a_todo_that_does_not_link_shows_the_librarys_sentence_and_no_number(
        why in crate::common::an_unlinked(),
        payload in todo_payload(),
        writes: bool,
    ) {
        let mut payload = payload;
        payload["entry"]["value"] = Value::Null;
        payload["entry"]["loop"] = Value::Null;
        payload["entry"]["unlinked"] = json!(why);
        payload["links"] = json!({"out": [], "in": []});
        let (mut page, _) = Runtime::<todo::Todo>::start(todo::Flags {
            context: context(writes),
            chain: "life".to_owned(),
            id: "renewcard".to_owned(),
            now: 1_788_000_000_000,
        });
        page.step(todo::Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside,
            at: None,
            ask: todo::Hold::Page,
            reading: Reading::Val { v: Answer::Done { body: Text::printed(&payload) } },
            behind: None,
        })));
        let seen = viewtree::dom::fresh(&<todo::Todo as viewtree::program::Program>::view(page.model()));
        let shown = classed(&seen, "todopct").expect("the page draws its standing");
        prop_assert_eq!(text_of(std::slice::from_ref(shown)), why);
        prop_assert!(classed(&seen, "pie").is_none(), "no number is drawn: {:?}", seen);
    }
}

proptest! {
    /// Law: two checklist lines ticked before the first tick is answered both end up done and drawn done,
    /// whichever is ticked first and whether the box has answered the first and the page has read it again, in either order or neither.
    #[test]
    fn two_quick_ticks_keep_both(payload in todo_payload(), first in 0usize..2, kept: bool, read: bool) {
        let mut payload = payload;
        payload["entry"]["authored"]["subtodos"] = json!([
            {"body": "step 0", "done": false}, {"body": "step 1", "done": false}
        ]);
        payload["links"] = json!({"out": [], "in": []});
        let (mut page, _) = Runtime::<todo::Todo>::start(todo::Flags {
            context: context(true),
            chain: "life".to_owned(),
            id: "renewcard".to_owned(),
            now: 1_788_000_000_000,
        });
        page.step(todo::Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside,
            at: None,
            ask: todo::Hold::Page,
            reading: Reading::Val { v: Answer::Done { body: Text::printed(&payload) } },
            behind: None,
        })));
        // After the first tick the box may answer it, and the page may read the box's page again, already holding
        // that tick, in either order or neither.
        let mut reread = payload.clone();
        reread["entry"]["authored"]["subtodos"][first]["done"] = json!(true);
        let mut writes: Vec<String> = Vec::new();
        let mut act = |page: &mut Runtime<todo::Todo>, line: usize| {
            writes.extend(
                page.step(todo::Msg::Tick(line))
                    .1
                    .into_iter()
                    .filter(|e| matches!(e, Effect::Other(AppEffect::Act { .. })))
                    .map(|e| format!("{e:?}")),
            );
        };
        act(&mut page, first);
        if kept {
            page.step(todo::Msg::Host(Box::new(Input::Answered {
                ask: todo::Ask::Written { write: todo::Write::Tick { line: first } },
                answer: Answer::Done { body: Text::printed(&json!({})) },
            })));
        }
        if read {
            page.step(todo::Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside,
            at: None,
                ask: todo::Hold::Page,
                reading: Reading::Val { v: Answer::Done { body: Text::printed(&reread) } },
                behind: None,
            })));
        }
        act(&mut page, 1 - first);
        let seen = viewtree::dom::fresh(&<todo::Todo as viewtree::program::Program>::view(page.model()));
        let boxes = format!("{:?}", classed(&seen, "checklist").expect("the page draws its checklist"));
        prop_assert_eq!(boxes.matches("\"aria-checked\": \"true\"").count(), 2, "drawn: {}", boxes);
        let last = writes.last().expect("a tick writes");
        prop_assert_eq!(last.matches("done: true").count(), 2, "the writes were {:?}", writes);
        prop_assert_eq!(last.matches("done: false").count(), 0, "the writes were {:?}", writes);
    }
}

/// The page of `payload` with the fold holding `entry` for the todo, drawn.
fn drawn_with_fold(payload: &Value, entry: &Value) -> String {
    text_of(&seen_with_fold(payload, entry, "2026-09-04T13:00:00", None).0)
}

fn hold(page: &mut Runtime<todo::Todo>, ask: todo::Hold, body: &Value) -> Vec<Effect<todo::Ask>> {
    page.step(todo::Msg::Host(Box::new(Input::Held {
        whose: viewtree::Whose::Outside,
        at: None,
        ask,
        reading: Reading::Val {
            v: Answer::Done {
                body: Text::printed(body),
            },
        },
        behind: None,
    })))
    .1
}

fn nothing_unsent() -> Value {
    json!({"todos": {}, "acts": [], "refused": [], "stranded": 0, "losses": [], "waiting": 0})
}

fn opened_on(payload: &Value) -> Runtime<todo::Todo> {
    let (mut page, _) = Runtime::<todo::Todo>::start(todo::Flags {
        context: context(true),
        chain: "life".to_owned(),
        id: "renewcard".to_owned(),
        now: 1_788_000_000_000,
    });
    hold(&mut page, todo::Hold::Page, payload);
    hold(&mut page, todo::Hold::Unsent, &nothing_unsent());
    page
}

/// The page of `payload` with the fold read at `at` holding `entry`, then the prices the box
/// `sent`, if it has answered: as drawn, and what the page asked the host at the fold.
fn seen_with_fold(
    payload: &Value,
    entry: &Value,
    at: &str,
    sent: Option<&Value>,
) -> (Vec<viewtree::dom::Seen>, Vec<Effect<todo::Ask>>) {
    let mut page = opened_on(payload);
    let asked = hold(
        &mut page,
        todo::Hold::Fold,
        &json!({"entries": [entry], "at": at}),
    );
    if let Some(prices) = sent {
        hold(
            &mut page,
            todo::Hold::Prices,
            &json!({"at": at, "read": {}, "prices": prices, "works": []}),
        );
    }
    let seen = viewtree::dom::fresh(&<todo::Todo as viewtree::program::Program>::view(
        page.model(),
    ));
    (seen, asked)
}

proptest! {
    /// Law: the number at the top is the number "Why this number" explains, whichever of the box's
    /// page and the fold was read later. Where the fold read another one later, the explanation is
    /// dated, and the page asks the box for a new one.
    #[test]
    fn the_number_at_the_top_is_the_one_explained(
        payload in todo_payload(),
        tenths in 1u32..10,
        later: bool,
    ) {
        let mut payload = payload;
        payload["entry"]["state"] = json!("open");
        payload["entry"]["loop"] = Value::Null;
        payload["entry"]["value"] = json!(0.3);
        payload["links"] = json!({"out": [], "in": []});
        payload["why"] = json!({"type": "Priced", "heading": "Why this number, 30.0%", "says": "30.0%: a ramp.", "parts": []});
        let mut entry = payload["entry"].clone();
        entry["value"] = json!(f64::from(tenths) / 10.0);
        let at = if later { "2026-09-04T13:00:00" } else { "2026-09-04T11:00:00" };
        let (seen, asked) = seen_with_fold(&payload, &entry, at, None);
        let top = text_of(std::slice::from_ref(classed(&seen, "todopct").expect("a number")));
        let why = text_of(std::slice::from_ref(classed(&seen, "whytree").expect("its explanation")));
        let moved = later && tenths != 3;
        prop_assert_eq!(why.contains(&top), !moved, "{} over {}", top, why);
        prop_assert_eq!(why.contains("As of "), moved, "{} over {}", top, why);
        prop_assert_eq!(asked.iter().any(|e| matches!(e, Effect::Again { .. })), moved, "asked: {:?}", asked);
    }

    /// Law: a fold that gives another number does not settle the fetch a write is owed: the page
    /// asks again at the next reading with nothing unsent.
    #[test]
    fn a_moved_number_leaves_the_fetch_a_write_is_owed(payload in todo_payload()) {
        let mut payload = payload;
        payload["entry"]["state"] = json!("open");
        payload["entry"]["loop"] = Value::Null;
        payload["entry"]["value"] = json!(0.3);
        let mut entry = payload["entry"].clone();
        entry["value"] = json!(0.5);
        let mut page = opened_on(&payload);
        page.step(todo::Msg::Host(Box::new(Input::Answered {
            ask: todo::Ask::Written { write: todo::Write::Save },
            answer: Answer::Done {
                body: Text::printed(&json!({"type": "Answered", "answer": {"type": "Taken"}, "held": false})),
            },
        })));
        hold(&mut page, todo::Hold::Fold, &json!({"entries": [entry], "at": "2026-09-04T13:00:00"}));
        let asked = hold(&mut page, todo::Hold::Unsent, &nothing_unsent());
        prop_assert!(asked.iter().any(|e| matches!(e, Effect::Again { .. })), "asked: {:?}", asked);
    }

    /// Law: a page says "unpriced" only of an open todo, and only once the box has sent the prices
    /// of its chain; a closed todo shows no number and no explanation of one. A link shows a number
    /// where it is open and has one, and else the empty gutter.
    #[test]
    fn unpriced_is_said_only_of_an_open_todo_whose_prices_are_read(
        payload in todo_payload(),
        open: bool,
        number: bool,
        sent: bool,
        link_open: bool,
        link_number: bool,
    ) {
        let state = |open| json!(if open { "open" } else { "completed" });
        let value = |number| if number { json!(0.3) } else { json!("absent") };
        let mut payload = payload;
        payload["entry"]["state"] = state(open);
        payload["entry"]["loop"] = Value::Null;
        payload["entry"]["value"] = value(number);
        payload["links"] = json!({"out": [{"todo": "other", "state": state(link_open), "value": value(link_number), "loop": Value::Null, "unlinked": "", "unconfirmed": false}], "in": []});
        let entry = payload["entry"].clone();
        let prices = json!([]);
        let (seen, _) = seen_with_fold(&payload, &entry, "2026-09-04T13:00:00", sent.then_some(&prices));
        let top = classed(&seen, "todopct").map(|n| text_of(std::slice::from_ref(n)));
        let said = match (open, number, sent) {
            (true, true, _) => Some("30.0%"),
            (true, false, true) => Some("unpriced"),
            (true, false, false) | (false, _, _) => None,
        };
        prop_assert_eq!(top.as_deref(), said);
        prop_assert_eq!(classed(&seen, "whytree").is_some(), open && number);
        let gutter = classed(&seen, "linkrow")
            .and_then(|row| classed(std::slice::from_ref(row), "mark"))
            .map(|n| text_of(std::slice::from_ref(n)));
        let priced = link_open && link_number;
        prop_assert!(
            gutter.as_deref().is_some_and(|said| if priced { said.ends_with("30%") } else { said.is_empty() }),
            "gutter: {:?}", gutter
        );
    }
}

proptest! {
    /// Law: an edit this device kept to a todo with a number, after the box's page was read, draws as the edit, its parts from
    /// the page dated by the page's reading, and never says it could not be drawn; the same text
    /// the page holds undated says so only when typst refused it, never while the box compiles it.
    #[test]
    fn a_kept_edit_draws_as_the_edit_and_dates_the_page(payload in todo_payload(), kept: bool, refused: bool) {
        let mut payload = payload;
        payload["entry"]["unconfirmed"] = json!(false);
        payload["links"] = json!({"out": [], "in": []});
        payload["entry"]["state"] = json!("open");
        payload["entry"]["value"] = json!(0.3);
        let mut entry = payload["entry"].clone();
        entry["authored"]["rich"]["body"] = json!({"kind": "awaited", "name": "k-new"});
        entry["authored"]["body"] = json!("Renew the card *today*");
        if kept {
            entry["stream"] = json!(["a1", "a3"]);
        } else {
            let kind = if refused { "failed" } else { "awaited" };
            payload["entry"]["authored"]["rich"]["body"] = json!({"kind": kind, "name": "k-new"});
        }
        let drawn = drawn_with_fold(&payload, &entry);
        prop_assert!(drawn.contains("*today*"), "drawn: {}", drawn);
        prop_assert_eq!(drawn.contains("As of ") && drawn.contains("on 2026-09-04"), kept, "drawn: {}", drawn);
        prop_assert_eq!(drawn.contains("could not be drawn"), refused && !kept, "drawn: {}", drawn);
    }
}

proptest! {
    /// Law: an edit with text typed in it keeps what was typed when the box's page is read again with
    /// Typst's HTML for the same words, and loses it when a word changed under it.
    #[test]
    fn a_reread_with_only_new_html_keeps_the_typed_edit(payload in todo_payload(), moved: bool) {
        let mut payload = payload;
        payload["entry"]["unconfirmed"] = json!(false);
        payload["links"] = json!({"out": [], "in": []});
        let (mut page, _) = Runtime::<todo::Todo>::start(todo::Flags {
            context: context(true),
            chain: "life".to_owned(),
            id: "renewcard".to_owned(),
            now: 1_788_000_000_000,
        });
        let read = |page: &mut Runtime<todo::Todo>, payload: &Value| {
            page.step(todo::Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside,
            at: None,
                ask: todo::Hold::Page,
                reading: Reading::Val { v: Answer::Done { body: Text::printed(payload) } },
                behind: None,
            })));
        };
        read(&mut page, &payload);
        page.step(todo::Msg::Edit(todo::EditMsg::Toggle(true)));
        page.step(todo::Msg::Edit(todo::EditMsg::Body("typed".to_owned())));
        let mut later = payload.clone();
        later["entry"]["authored"]["rich"]["body"] = json!({"kind": "drawn", "name": "k-body", "html": "<p>drawn later</p>"});
        if moved {
            later["entry"]["authored"]["detail"] = json!("changed under the edit");
        }
        read(&mut page, &later);
        let seen = viewtree::dom::fresh(&<todo::Todo as viewtree::program::Program>::view(page.model()));
        prop_assert_eq!(classed(&seen, "changed").is_some(), !moved);
    }
}

proptest! {
    /// Law: "Set the level…" opens with the level the page shows, whatever level the goal's own
    /// record states.
    #[test]
    fn the_level_opens_at_the_level_the_page_shows(payload in todo_payload(), shown in 0u32..=100, judged in 0u32..=100) {
        let mut payload = payload;
        payload["entry"]["state"] = json!("open");
        payload["entry"]["value"] = json!(f64::from(shown) / 100.0);
        payload["entry"]["loop"] = Value::Null;
        payload["entry"]["unlinked"] = json!("");
        payload["entry"]["authored"]["block"]["name"] = json!("situation");
        payload["entry"]["authored"]["spec"]["term"] = json!({"kind": "flat", "value": f64::from(judged) / 100.0});
        let (mut page, _) = Runtime::<todo::Todo>::start(todo::Flags {
            context: context(true),
            chain: "life".to_owned(),
            id: "renewcard".to_owned(),
            now: 1_788_000_000_000,
        });
        page.step(todo::Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside,
            at: None,
            ask: todo::Hold::Page,
            reading: Reading::Val { v: Answer::Done { body: Text::printed(&payload) } },
            behind: None,
        })));
        page.step(todo::Msg::Level(todo::LevelMsg::Toggle(true)));
        let seen = viewtree::dom::fresh(&<todo::Todo as viewtree::program::Program>::view(page.model()));
        let field = format!("{:?}", classed(&seen, "levelbox").expect("the page draws the level box"));
        prop_assert!(field.contains(&format!("\"{shown}\"")), "drawn: {}", field);
    }
}
