use crate::common::*;
use suzatary_pages::todo::EditMsg;
use suzatary_pages::todoparts::{self as parts, Acting};

type In = Input<todos::Hold, todos::Ask, todos::Listen>;

fn host(input: In) -> todos::Msg {
    todos::Msg::Host(Box::new(input))
}

fn done(body: &Value) -> Answer {
    Answer::Done {
        body: Text::printed(body),
    }
}

fn heard(ask: todos::Hold, body: &Value) -> todos::Msg {
    host(Input::Held {
        whose: viewtree::Whose::Outside,
        at: None,
        ask,
        reading: Reading::Val { v: done(body) },
        behind: None,
    })
}

fn started(writes: bool) -> Runtime<todos::Todos> {
    let (page, _) = Runtime::<todos::Todos>::start(flags(context(writes)));
    page
}

fn flags(context: Context) -> todos::Flags {
    todos::Flags {
        context,
        chain: "life".to_owned(),
        served: Vec::new(),
        now: 1_788_000_000_000,
    }
}

/// What the tab has not handed the box: nothing, or one act on `a`; and whether it still holds an act on `a`.
fn list_unsent() -> impl Strategy<Value = Value> {
    let held = prop::sample::select(vec![
        json!({}),
        json!({"a": {"until": 1_788_523_205_000_i64, "row": "r"}}),
    ]);
    (prop::sample::select(vec!["", "a"]), held).prop_map(|(t, held)| {
        let (todos, acts) = if t.is_empty() {
            (json!({}), json!([]))
        } else {
            (
                json!({t: "Sending"}),
                json!([{"todo": t, "name": "n", "at": "2026-09-04T12:00:00"}]),
            )
        };
        json!({"todos": todos, "acts": acts, "refused": [], "stranded": 0, "losses": [], "waiting": 0, "held": held})
    })
}

/// The box's prices and lifts of the generated fold's todos.
fn list_prices() -> impl Strategy<Value = Value> {
    let due = prop::sample::select(vec![Value::Null, json!("2026-08-01"), json!("2026-12-01")]);
    (due, 0.0..1.0f64).prop_map(|(due, now)| {
        let goal =
            json!({"goal": "b", "now": now, "done": 1.0, "missed": due.as_str().map(|_| 0.1), "left": due.as_str().map(|_| 0.1)});
        json!({"at": "2026-09-04T12:00:00", "read": {},
            "prices": [{"todo": "a", "price": {"type": "Open", "price": now}, "moves": ["b"]}],
            "works": [{"todo": "a", "works": [{"due": due, "goals": [goal]}]}]})
    })
}

/// The answer to an act that the device kept.
fn taken() -> Answer {
    done(&json!({"row": "r1"}))
}

fn refused() -> Answer {
    Answer::Refused {
        status: 400,
        words: "the box says no".to_owned(),
    }
}

fn list_host() -> impl Strategy<Value = todos::Msg> {
    use todos::{Ask, Hold, Kept, Listen};
    let answered = |ask: Ask, answer: Answer| host(Input::Answered { ask, answer });
    let route = (prop::sample::select(vec!["", "a", "b"]), prop::sample::select(vec!["", "Shared words"]))
        .prop_map(|(selected, shared)| json!({"page": "todos", "conversation": null, "selected": selected, "shared": shared}));
    let kept = prop_oneof![
        Just((Kept::Folds, json!({"moreactions": true, "t:b": true}))),
        Just((Kept::Folds, json!("{not json"))),
        Just((Kept::Opened, json!("a"))),
        Just((
            Kept::Opened,
            json!(json!({"place": "next", "todo": "a"}).to_string())
        )),
        Just((Kept::Sheet, json!(true))),
        Just((Kept::Group, json!("work"))),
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
    let act = Ask::Act(parts::Asked::Act {
        todo: "a".to_owned(),
        acting: Acting::Verb(Verb::Done),
        title: String::new(),
    });
    let about = |of: fn(String) -> Ask| of("a".to_owned());
    let asks = vec![
        act,
        about(Ask::Level),
        about(Ask::NewDate),
        about(Ask::Edited),
        Ask::Act(parts::Asked::LetGo),
    ];
    prop_oneof![
        held::<Hold, Ask, Listen>(Hold::Fold, list_fold()).prop_map(host),
        held::<Hold, Ask, Listen>(Hold::Prices, list_prices()).prop_map(host),
        held::<Hold, Ask, Listen>(Hold::Unsent, list_unsent()).prop_map(host),
        held::<Hold, Ask, Listen>(Hold::Route, route).prop_map(host),
        kept.prop_map(|(k, v)| heard(Hold::Kept(k), &v)),
        Just(answered(
            Ask::Added,
            done(&json!({"row": "r1", "todo": "x"}))
        )),
        (
            prop::sample::select(asks),
            prop::sample::select(vec![taken(), refused()])
        )
            .prop_map(move |(ask, answer)| answered(ask, answer)),
        keys.prop_map(|k| host(Input::Heard {
            whose: viewtree::Whose::Person,
            at: None,
            id: String::new(),
            ask: Listen::Keys,
            frame: k.to_string()
        })),
        any::<bool>().prop_map(|w| host(Input::Context(context(w)))),
    ]
}

fn list_person() -> impl Strategy<Value = todos::Msg> {
    use todos::{Closing, LateMsg, Msg, SheetMsg, Spot};
    prop_oneof![
        (
            prop::sample::select(vec!["past", "moreactions", "waiting", "pile", "t:/b"]),
            prop::sample::select(vec![components::Fold::Shut, components::Fold::Open])
        )
            .prop_map(|(k, o)| Msg::Fold(k.to_owned(), o)),
        (
            prop::sample::select(vec!["next", "past", "search", "t:/b"]),
            prop::sample::select(vec!["a", "b"])
        )
            .prop_map(|(place, todo)| Msg::Tap(Spot::new(place, todo))),
        Just(Msg::Find),
        words().prop_map(Msg::Words),
        Just(Msg::Act("a".to_owned(), Verb::Done)),
        Just(Msg::Undo("a".to_owned(), Verb::Done)),
        prop::sample::select(vec![Closing::Done, Closing::NewDate]).prop_map(|what| {
            Msg::Late(LateMsg::Ask {
                todo: "a".to_owned(),
                what,
                day: "2026-08-01".to_owned(),
            })
        }),
        prop::sample::select(vec!["", "2026-08-10", "2027-01-01"])
            .prop_map(|day| Msg::Late(LateMsg::Day(day.to_owned()))),
        Just(Msg::Late(LateMsg::Save)),
        Just(Msg::Under("b".to_owned())),
        Just(Msg::Sheet(SheetMsg::Handle)),
        words().prop_map(|w| Msg::Sheet(SheetMsg::Body(w))),
        Just(Msg::Sheet(SheetMsg::Group("work".to_owned()))),
        Just(Msg::Sheet(SheetMsg::Add)),
        Just(Msg::Retry),
    ]
}

/// What a person does in the Edit sheet and in the form of a goal's level.
fn list_forms() -> impl Strategy<Value = todos::Msg> {
    use suzatary_pages::todo::LevelMsg;
    use todos::Msg;
    prop_oneof![
        prop::sample::select(vec!["a", "b"]).prop_map(|todo| Msg::OpenEdit(todo.to_owned())),
        words().prop_map(|w| Msg::Edit(EditMsg::Body(w))),
        words().prop_map(|w| Msg::Edit(EditMsg::When(w))),
        Just(Msg::Edit(EditMsg::Save)),
        Just(Msg::Edit(EditMsg::Shut)),
        prop::sample::select(vec!["a", "b"]).prop_map(|goal| {
            Msg::Level(LevelMsg::Open {
                goal: goal.to_owned(),
                now: "40".to_owned(),
            })
        }),
        words().prop_map(|w| Msg::Level(LevelMsg::Why(w))),
        Just(Msg::Level(LevelMsg::Send)),
        Just(Msg::Level(LevelMsg::Shut)),
    ]
}

fn list_msg() -> impl Strategy<Value = todos::Msg> {
    prop_oneof![list_host(), list_person(), list_forms()]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn list_laws(writes: bool, beside: bool, msgs in proptest::collection::vec(list_msg(), 0..24)) {
        let opens = if beside { suzatary_pages::runtime::Opens::Beside } else { suzatary_pages::runtime::Opens::Over };
        page_laws::<todos::Todos>(|| flags(Context { opens, ..context(writes) }), &msgs);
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
    let tapped = page.send(todos::Msg::Tap(todos::Spot::new("next", "a")));
    assert!(has_escape(&page), "a todo is open, so Escape closes it");
    assert_eq!(tapped.subs.len(), 1, "only the keys moved");
    let again = page.send(todos::Msg::Fold(
        "waiting".to_owned(),
        components::Fold::Open,
    ));
    assert_eq!(again.subs, Vec::new(), "keys the same restart nothing");
    for left in ["the row closes", "the cursor leaves"] {
        assert!(has_escape(&page), "{left}");
        page.send(host(Input::Heard {
            whose: viewtree::Whose::Person,
            at: None,
            id: String::new(),
            ask: todos::Listen::Keys,
            frame: json!({"type": "Escape"}).to_string(),
        }));
    }
    assert!(!has_escape(&page), "nothing to close again");
}

/// One action of a generated store: what `todos open` orders it by, its last day, and the action
/// before it that it waits on.
#[derive(Debug, Clone)]
struct Made {
    price: Option<u32>,
    due: Option<&'static str>,
    waits: bool,
    recurs: bool,
}

fn made() -> impl Strategy<Value = Vec<Made>> {
    let one = (
        proptest::option::weighted(0.8, 9500u32..10000),
        prop::sample::select(vec![None, Some("2026-08-01"), Some("2026-12-01")]),
        proptest::bool::weighted(0.3),
        proptest::bool::weighted(0.2),
    )
        .prop_map(|(price, due, waits, recurs)| Made {
            price,
            due,
            waits,
            recurs,
        });
    proptest::collection::vec(one, 1..12)
}

fn price(made: &Made) -> Option<f64> {
    made.price.map(|p| f64::from(p) / 10000.0)
}

/// The page over a store of `made`, with every line open.
fn listing(made: &[Made]) -> Runtime<todos::Todos> {
    let id = |at: usize| format!("t{at:02}");
    let entries: Vec<Value> = made
        .iter()
        .enumerate()
        .map(|(at, m)| {
            let mut entry = action(&id(at));
            entry["recurring"] = json!(m.recurs);
            if let Some(before) = at.checked_sub(1).filter(|_| m.waits) {
                entry["authored"]["waiting_on"] = json!(format!("todo:life/{}", id(before)));
            }
            entry
        })
        .collect();
    let of = |f: &dyn Fn(usize, &Made) -> Option<Value>| -> Vec<Value> {
        made.iter()
            .enumerate()
            .filter_map(|(at, m)| f(at, m))
            .collect()
    };
    let prices = of(&|at, m| {
        Some(
            json!({"todo": id(at), "price": {"type": "Open", "price": price(m)?}, "moves": ["calm"]}),
        )
    });
    let works = of(&|at, m| Some(json!({"todo": id(at), "works": [{"due": m.due?, "goals": []}]})));
    let mut page = started(true);
    page.step(heard(
        todos::Hold::Prices,
        &json!({"at": "2026-08-29T10:00:00", "read": {}, "prices": prices, "works": works}),
    ));
    page.step(heard(
        todos::Hold::Fold,
        &json!({"entries": entries, "at": "2026-08-29T10:00:00"}),
    ));
    for line in ["past", "moreactions", "waiting", "pile"] {
        page.step(todos::Msg::Fold(line.to_owned(), components::Fold::Open));
    }
    page
}

/// An open action `id`, shown as its source.
fn action(id: &str) -> Value {
    json!({
        "todo": id, "state": "open", "states": ["open"], "at": "", "claimed": "", "value": 0.5,
        "loop": Value::Null, "unlinked": "", "moves": [], "recurring": false, "noted": [], "unconfirmed": false, "conflicts": {},
        "authored": {
            "rich": {"body": {"kind": "source"}, "detail": {"kind": "source"}, "rationale": {"kind": "source"}, "waiting_on": {"kind": "source"}},
            "block": {"kind": "todo", "name": "todo"}, "created": "2026-08-01", "body": format!("Do {id}"), "text": format!("Do {id}"),
            "detail": "", "waiting_on": "", "rationale": [], "spec": {"kind": "flat", "value": 0.5},
            "actor": "ada", "at": "2026-08-01T09:00:00", "source": Value::Null, "subtodos": [],
        },
        "candidates": [], "stream": [],
    })
}

fn seen(page: &Runtime<todos::Todos>) -> Vec<viewtree::dom::Seen> {
    viewtree::dom::fresh(&<todos::Todos as viewtree::program::Program>::view(
        page.model(),
    ))
}

/// Every value of the attribute `name` beneath `seen`, in the order drawn.
fn attrs(seen: &[viewtree::dom::Seen], name: &str) -> Vec<String> {
    seen.iter()
        .flat_map(|node| match node {
            viewtree::dom::Seen::Element {
                attrs: own, kids, ..
            } => own
                .get(name)
                .cloned()
                .into_iter()
                .chain(attrs(kids, name))
                .collect(),
            _ => Vec::new(),
        })
        .collect()
}

/// The todos whose rows stand at `place`, in the order drawn.
fn rows_at(seen: &[viewtree::dom::Seen], place: &str) -> Vec<String> {
    attrs(seen, "data-key")
        .iter()
        .filter_map(|key| key.strip_prefix(&format!("{place}|")))
        .map(str::to_owned)
        .collect()
}

fn is_subsequence(part: &[String], whole: &[String]) -> bool {
    let mut whole = whole.iter();
    part.iter().all(|one| whole.any(|other| other == one))
}

proptest! {
    /// Law: the page's lists are the order of `todos open`, filtered. Each list is a subsequence of
    /// `suzatary_plan::listed::by_number` over the prices, every open action stands in exactly one
    /// of them, and one tap completes an action of every list but the past one.
    #[test]
    fn the_lists_are_the_order_of_todos_open_filtered(made in made()) {
        let mut order: Vec<(String, Option<f64>)> = made
            .iter()
            .enumerate()
            .map(|(at, m)| (format!("t{at:02}"), price(m)))
            .collect();
        // A todo that is waited on is listed at the price of the most urgent todo that waits on it.
        for at in (1..made.len()).rev().filter(|at| made[*at].waits) {
            if suzatary_plan::listed::by_number(order[at].1, order[at - 1].1).is_lt() {
                order[at - 1].1 = order[at].1;
            }
        }
        order.sort_by(|(a, x), (b, y)| suzatary_plan::listed::by_number(*x, *y).then_with(|| a.cmp(b)));
        let order: Vec<String> = order.into_iter().map(|(id, _)| id).collect();
        let seen = seen(&listing(&made));
        let [past, next, waiting] = ["past", "next", "waiting"].map(|place| rows_at(&seen, place));
        for list in [&past, &next, &waiting] {
            prop_assert!(is_subsequence(list, &order), "{list:?} of {order:?}");
        }
        let mut all = [past.clone(), next, waiting].concat();
        all.sort();
        let mut every = order;
        every.sort();
        prop_assert_eq!(all, every);
        let labels = attrs(&seen, "aria-label");
        for todo in &past {
            prop_assert!(!labels.contains(&format!("Done: Do {todo}")), "{todo} is past its deadline");
        }
    }

    /// Law: after any act on it, a todo stands in exactly one of the lists and the pile.
    #[test]
    fn an_act_leaves_the_todo_in_one_place(
        made in made(),
        acts in proptest::collection::vec((any::<prop::sample::Index>(), any::<bool>()), 1..12),
    ) {
        let mut page = listing(&made);
        for (at, undone) in acts {
            let todo = format!("t{:02}", at.index(made.len()));
            page.step(if undone {
                todos::Msg::Undo(todo, Verb::Done)
            } else {
                todos::Msg::Act(todo, Verb::Done)
            });
            let seen = seen(&page);
            let listed = ["past", "next", "waiting"].map(|place| rows_at(&seen, place)).concat();
            let settled = crate::todo::classed(&seen, "settledbody")
                .map(|pile| text_of(std::slice::from_ref(pile)))
                .unwrap_or_default();
            for at in 0..made.len() {
                let todo = format!("t{at:02}");
                let stands = listed.iter().filter(|one| **one == todo).count()
                    + settled.matches(&format!("Do {todo}")).count();
                prop_assert_eq!(stands, 1, "{} in {:?} and {}", todo, listed, settled);
            }
        }
    }
}

/// The setup line that this device last saw stands from the first drawing, so the box's later answer
/// moves no row; the answer still replaces it.
#[test]
fn the_setup_line_stands_before_the_box_answers() {
    let line = |page: &Runtime<todos::Todos>| {
        crate::todo::classed(&seen(page), "setupunfinished")
            .map(|line| text_of(std::slice::from_ref(line)))
    };
    let overview = |standing: Value| {
        let line = |key: &str, standing: Value| json!({"key": key, "label": key, "detail": null, "standing": standing, "cards": [], "replaces": []});
        heard(
            todos::Hold::Overview,
            &json!({"groups": [{"group": "models", "lines": [line("a", json!({"kind": "kept"})), line("b", standing)]}],
                "ask": "setup", "offers": [], "push": {"type": "NoPlugin"}}),
        )
    };
    let mut first = started(true);
    assert_eq!(line(&first), None);
    let (_, effects) = first.step(overview(json!({"kind": "missing", "what": ["a key"]})));
    let kept = effects
        .iter()
        .find_map(|e| match e {
            Effect::Other(AppEffect::SetRegister { value, .. }) => Some(value),
            _ => None,
        })
        .expect("the device keeps the line");
    let mut second = started(true);
    second.step(heard(todos::Hold::Kept(todos::Kept::Setup), kept));
    assert_eq!(line(&second), line(&first));
    second.step(overview(json!({"kind": "kept"})));
    assert_eq!(line(&second), None);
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

/// The page with a sheet for `todo` that holds `words`, after a press on Save, and how many acts that press sent.
fn save(page: &mut Runtime<todos::Todos>, todo: &str, words: &str) -> usize {
    page.step(todos::Msg::OpenEdit(todo.to_owned()));
    page.step(todos::Msg::Edit(EditMsg::Body(words.to_owned())));
    press_save(page)
}

fn press_save(page: &mut Runtime<todos::Todos>) -> usize {
    let out = page.step(todos::Msg::Edit(EditMsg::Save));
    out.1
        .iter()
        .filter(|effect| {
            matches!(
                effect,
                Effect::Other(suzatary_pages::runtime::AppEffect::Act { .. })
            )
        })
        .count()
}

/// Everything the page draws, with the words that a Typst editor opens on.
fn drawn(page: &Runtime<todos::Todos>) -> String {
    format!("{:?}", seen(page))
}

const TWO: [Made; 2] = [
    Made {
        price: Some(9600),
        due: None,
        waits: false,
        recurs: false,
    },
    Made {
        price: Some(9700),
        due: None,
        waits: false,
        recurs: false,
    },
];

/// The answer to an edit reaches the todo that the edit was about. The sheet of another todo that the person opened
/// meanwhile stays, and the refused words stand in the refused todo's sheet when it opens again.
#[test]
fn a_refused_edit_keeps_its_words_and_leaves_the_open_sheet() {
    let mut page = listing(&TWO);
    assert_eq!(save(&mut page, "t00", "first words"), 1);
    page.step(todos::Msg::OpenEdit("t01".to_owned()));
    page.step(todos::Msg::Edit(EditMsg::Body("second words".to_owned())));
    page.step(host(Input::Answered {
        ask: todos::Ask::Edited("t00".to_owned()),
        answer: refused(),
    }));
    assert!(!drawn(&page).contains("the box says no"));
    page.step(todos::Msg::OpenEdit("t00".to_owned()));
    let first = drawn(&page);
    assert!(first.contains("first words") && first.contains("the box says no"));
    page.step(todos::Msg::OpenEdit("t01".to_owned()));
    assert!(drawn(&page).contains("second words"));
}

/// Done again on a refused row is a later writing of the same object, so the box's refusal of it
/// stands as the first one did.
#[test]
fn done_again_on_a_refused_row_is_refused_again_on_the_row() {
    let why = "this device may not complete todos here";
    let refusal = |turn: u32| {
        let refused = json!([{"name": "n", "turn": turn, "words": "", "todo": "t00", "why": why}]);
        heard(
            todos::Hold::Unsent,
            &json!({"todos": {}, "acts": [], "refused": refused, "stranded": 0, "losses": [], "waiting": 0, "held": {}}),
        )
    };
    let mut page = listing(&TWO);
    for turn in 0..2 {
        page.step(todos::Msg::Act("t00".to_owned(), Verb::Done));
        assert!(!drawn(&page).contains(why), "the tap settles the row");
        page.step(refusal(turn));
        assert!(drawn(&page).contains(why), "writing {turn} came back");
    }
}

/// "Did it" has no way back once it is written, so the device keeps it a while: Undo on its row of the pile drops the
/// kept act, and the todo stands in the list again before any answer.
#[test]
fn undo_of_a_kept_act_drops_it_and_the_row_comes_back() {
    let unsent = |held: Value| {
        heard(
            todos::Hold::Unsent,
            &json!({"todos": {}, "acts": [], "refused": [], "stranded": 0, "losses": [], "waiting": 0, "held": held}),
        )
    };
    let mut page = listing(&TWO.map(|m| Made { recurs: true, ..m }));
    page.step(todos::Msg::Act("t00".to_owned(), Verb::Tend));
    page.step(unsent(json!({"t00": {"until": i64::MAX, "row": "r1"}})));
    assert_eq!(rows_at(&seen(&page), "next"), ["t01"]);
    let sent = page.step(todos::Msg::LetGo("t00".to_owned()));
    assert!(
        format!("{sent:?}").contains(r#"LetGoRow { row: "r1" }"#),
        "{sent:?}"
    );
    assert_eq!(rows_at(&seen(&page), "next"), ["t00", "t01"]);
}

/// The notice of a kept act offers the same Undo as its row of the pile, for as long as the device keeps the act.
#[test]
fn undo_in_the_notice_of_a_kept_act_drops_it_and_the_row_comes_back() {
    let mut page = listing(&TWO.map(|m| Made { recurs: true, ..m }));
    let asked = |then, body: Value| {
        host(Input::Answered {
            ask: todos::Ask::Act(then),
            answer: done(&body),
        })
    };
    let said = page.step(todos::Msg::Act("t00".to_owned(), Verb::Tend));
    assert!(format!("{said:?}").contains("hold_ms: 5000"), "{said:?}");
    let act = parts::Asked::Act {
        todo: "t00".to_owned(),
        acting: Acting::Verb(Verb::Tend),
        title: "t00".to_owned(),
    };
    let said = page.step(asked(act, json!({"row": "r1"})));
    let undo = parts::Asked::Undo {
        todo: "t00".to_owned(),
        of: parts::Undone::LetGo {
            row: "r1".to_owned(),
        },
        title: "t00".to_owned(),
    };
    let offered = format!("{:?}", todos::Ask::Act(undo.clone()));
    assert!(format!("{said:?}").contains(&offered), "{said:?}");
    assert!(format!("{said:?}").contains("lasts_ms: 5000"), "{said:?}");
    assert_eq!(rows_at(&seen(&page), "next"), ["t01"]);
    let sent = page.step(asked(undo, json!({"type": "Pressed"})));
    assert!(
        format!("{sent:?}").contains(r#"LetGoRow { row: "r1" }"#),
        "{sent:?}"
    );
    assert_eq!(rows_at(&seen(&page), "next"), ["t00", "t01"]);
}

/// Only a row that shows an act says the box has it. The list of unsent writes read before the press names nothing,
/// and so does the one read while the act is not yet written.
#[test]
fn an_act_is_on_its_way_until_a_row_shows_it() {
    let unsent = |todos: Value| {
        heard(
            todos::Hold::Unsent,
            &json!({"todos": todos, "acts": [], "refused": [], "stranded": 0, "losses": [], "waiting": 0, "held": {}}),
        )
    };
    let fold = |of: &str, state: &str, links: &[&str]| {
        let mut entry = action(of);
        (entry["state"], entry["states"]) = (json!(state), json!([state]));
        entry["stream"] = json!(links);
        if state != "open" {
            entry["at"] = json!("2026-08-29T10:00:00");
        }
        entry["recurring"] = json!(of == "t01");
        heard(
            todos::Hold::Fold,
            &json!({"entries": [entry], "at": "2026-08-29T10:01:00"}),
        )
    };
    for (todo, verb, state, links, said) in [
        ("t00", Verb::Done, "completed", &["done"][..], "Done "),
        ("t01", Verb::Tend, "open", &["tended"][..], "Did it "),
    ] {
        let recurs = verb == Verb::Tend;
        let mut page = listing(&TWO.map(|m| Made { recurs, ..m }));
        page.step(todos::Msg::Act(todo.to_owned(), verb));
        page.step(unsent(json!({})));
        for (after, says) in [
            (None, "on its way"),
            (Some((links, json!({todo: "Sending"}))), "on its way"),
            (Some((links, json!({}))), said),
        ] {
            if let Some((links, todos)) = after {
                page.step(unsent(todos));
                page.step(fold(todo, state, links));
            }
            assert!(drawn(&page).contains(says), "{todo}: {}", drawn(&page));
            assert_eq!(drawn(&page).contains(said), says == said, "{todo}");
        }
    }
}

/// A change that is on its way to the box is sent once: the sheet does not open again before the answer.
#[test]
fn an_edit_on_its_way_is_not_sent_again() {
    let mut page = listing(&TWO);
    assert_eq!(save(&mut page, "t00", "first words"), 1);
    assert_eq!(press_save(&mut page), 0);
    assert_eq!(save(&mut page, "t00", "first words"), 0);
}

/// Another device changed the words that the person is typing over: the first Save says so and sends nothing, and the
/// second one puts the typed words over that change.
#[test]
fn an_edit_over_another_devices_change_is_sent_at_the_second_save() {
    let mut page = listing(&TWO);
    page.step(todos::Msg::OpenEdit("t00".to_owned()));
    page.step(todos::Msg::Edit(EditMsg::Body("my words".to_owned())));
    let mut theirs = action("t00");
    theirs["authored"]["body"] = json!("their words");
    page.step(heard(
        todos::Hold::Fold,
        &json!({"entries": [theirs, action("t01")], "at": "2026-08-29T10:01:00"}),
    ));
    assert_eq!(press_save(&mut page), 0);
    assert!(drawn(&page).contains("Save again to put your words over that change."));
    assert_eq!(press_save(&mut page), 1);
}

/// The question of a past action says where its goal stands: the level of the action done by its
/// deadline, or the level now for a later day. Neither is the lone todo's own `missed`.
#[test]
fn a_late_day_says_the_level_where_the_goal_stands_now() {
    use todos::{Closing, LateMsg, Msg};
    let mut page = started(true);
    page.step(heard(
        todos::Hold::Prices,
        &json!({"at": "2026-08-29T10:00:00", "read": {}, "prices": [], "works": [{"todo": "a", "works": [
            {"due": "2026-08-20", "goals": [{"goal": "b", "now": 0.45, "done": 0.67, "missed": 0.6, "left": null}]},
        ]}]}),
    ));
    page.step(heard(
        todos::Hold::Fold,
        &json!({"entries": [action("a")], "at": "2026-08-29T10:00:00"}),
    ));
    page.step(Msg::Fold("past".to_owned(), components::Fold::Open));
    page.step(Msg::Late(LateMsg::Ask {
        todo: "a".to_owned(),
        what: Closing::Done,
        day: "2026-08-20".to_owned(),
    }));
    let mut line = |day: &str| {
        page.step(Msg::Late(LateMsg::Day(day.to_owned())));
        crate::todo::classed(&seen(&page), "latelevel")
            .map(|line| text_of(std::slice::from_ref(line)))
    };
    assert_eq!(line("2026-08-20").as_deref(), Some("b: 67%"));
    assert_eq!(line("2026-08-21").as_deref(), Some("b: 45%, it was late"));
}
