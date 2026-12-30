use std::collections::BTreeMap;

use crate::cards::*;
use crate::common::*;

fn inbox_msg() -> impl Strategy<Value = inbox::Msg> {
    let host = |i: Input<inbox::Hold, inbox::Ask>| inbox::Msg::Host(Box::new(i));
    prop_oneof![
        watched().prop_flat_map(move |(w, v)| held(inbox::Hold::Rows(w), Just(v))).prop_map(host),
        held(inbox::Hold::Rows(Watched::Decisions("life".to_owned())), Just(json!({"at": "2026-10-05T04:00:00", "heads": [], "read": {}, "entries": [], "failed": [], "next": null}))).prop_map(host),
        card_ev().prop_map(|(k, ev)| inbox::Msg::Card(k, ev)),
        Just(answered(inbox::Hold::Card(card::Held::Opening), &opening(&["p0"]))),
        Just(inbox::Msg::Fold(inbox::Group::Setup, components::Fold::Open)),
        Just(inbox::Msg::Fold(inbox::Group::Settled, components::Fold::Open)),
        any::<bool>().prop_map(move |w| host(Input::Context(context(w)))),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn inbox_laws(writes: bool, opened: bool, msgs in proptest::collection::vec(inbox_msg(), 0..12)) {
        page_laws::<inbox::Inbox>(
            || inbox::Flags { context: context(writes), open: if opened { "p0".to_owned() } else { String::new() }, now: 1_790_000_000_000 },
            &msgs,
        );
    }
}

/// Each card is asked of the box for the proposals the open rows name and no other, and an index
/// once asked stays asked, so a card tapped and settled is still read.
#[test]
fn a_card_is_asked_for_what_the_rows_name() {
    use viewtree::Program;
    let inbox = |rows: &[(&str, usize, bool)]| {
        let open = |open: bool| {
            if open {
                json!({"kind": "open"})
            } else {
                json!({"kind": "completed", "at": "2026-11-10T04:00:00"})
            }
        };
        answered(
            inbox::Hold::Rows(Watched::Proposals),
            &rows_of(rows.iter().map(|(c, i, o)| (*c, *i, open(*o)))),
        )
    };
    let asked = |m: &inbox::Model| -> Vec<Value> {
        inbox::Inbox::subscriptions(m)
            .iter()
            .map(|(_, source)| printed(source))
            .filter(|s| s["type"] == "Watch" && s["local"]["type"] == "Cards")
            .map(|s| json!([s["local"]["conversation"], s["local"]["indices"]]))
            .collect()
    };
    let (mut m, _) = inbox::Inbox::init(inbox::Flags {
        context: context(true),
        open: String::new(),
        now: 1_790_000_000_000,
    });
    inbox::Inbox::update(
        &mut m,
        inbox(&[("a", 2, true), ("a", 5, false), ("b", 0, true)]),
    );
    assert_eq!(asked(&m), vec![json!(["a", [2]]), json!(["b", [0]])]);
    inbox::Inbox::update(
        &mut m,
        inbox(&[("a", 2, false), ("a", 7, true), ("b", 0, true)]),
    );
    assert_eq!(
        asked(&m),
        vec![json!(["a", [2, 7]]), json!(["b", [0]])],
        "grown, never shrunk"
    );
}

/// A card is read while its row is drawn, and stops being read once the row goes, though its
/// conversation's cards are still read for a tap that settles it.
#[test]
fn a_card_that_leaves_is_no_longer_read() {
    use proptest::strategy::ValueTree as _;
    use viewtree::Program;
    let rows = |ids: &[usize]| {
        answered(
            inbox::Hold::Rows(Watched::Proposals),
            &rows_of(ids.iter().map(|i| ("a", *i, json!({"kind": "open"})))),
        )
    };
    let row = proposal(2)
        .new_tree(&mut proptest::test_runner::TestRunner::deterministic())
        .expect("a row")
        .current();
    let cards_read = |m: &inbox::Model| {
        inbox::Inbox::subscriptions(m)
            .iter()
            .filter(|(slot, _)| {
                matches!(slot, Slot::Held(inbox::Hold::Card(card::Held::Register(_))))
            })
            .count()
    };
    let (mut m, _) = inbox::Inbox::init(inbox::Flags {
        context: context(true),
        open: String::new(),
        now: 1_790_000_000_000,
    });
    inbox::Inbox::update(&mut m, rows(&[2]));
    inbox::Inbox::update(
        &mut m,
        answered(
            inbox::Hold::Rows(Watched::Cards("a".to_owned())),
            &drawn_cards("A", &[(row, None)]),
        ),
    );
    assert_eq!(cards_read(&m), 1, "a drawn card is read");
    inbox::Inbox::update(&mut m, rows(&[]));
    assert_eq!(cards_read(&m), 0, "a card whose row went is not");
}

/// A failed ask of a grown set keeps every card the standing answer drew, and says the problem
/// only on the rows it has no card for.
#[test]
fn a_failed_ask_keeps_the_cards_that_stood() {
    use proptest::strategy::ValueTree as _;
    use viewtree::Program;
    let open = |rows: &[usize]| {
        answered(
            inbox::Hold::Rows(Watched::Proposals),
            &rows_of(rows.iter().map(|i| ("a", *i, json!({"kind": "open"})))),
        )
    };
    let cards = |reading: Reading<Answer>| {
        inbox::Msg::Host(Box::new(held_as(
            inbox::Hold::Rows(Watched::Cards("a".to_owned())),
            reading,
        )))
    };
    let row = proposal(2)
        .new_tree(&mut proptest::test_runner::TestRunner::deterministic())
        .expect("a row")
        .current();
    let (mut m, _) = inbox::Inbox::init(inbox::Flags {
        context: context(true),
        open: String::new(),
        now: 1_790_000_000_000,
    });
    read_chains(&mut m);
    inbox::Inbox::update(&mut m, open(&[2]));
    inbox::Inbox::update(
        &mut m,
        answered(
            inbox::Hold::Rows(Watched::Cards("a".to_owned())),
            &drawn_cards("A", &[(row, None)]),
        ),
    );
    inbox::Inbox::update(&mut m, open(&[2, 7]));
    inbox::Inbox::update(
        &mut m,
        cards(Reading::Error {
            e: "the box did not answer".to_owned(),
        }),
    );
    inbox::Inbox::update(
        &mut m,
        inbox::Msg::Fold(inbox::Group::Setup, components::Fold::Open),
    );
    let drawn = format!("{:?}", viewtree::dom::fresh(&inbox::Inbox::view(&m)));
    assert!(
        drawn.contains("card/"),
        "the card that stood is still drawn: {drawn}"
    );
    assert_eq!(
        drawn.matches("decision-unresolved").count(),
        1,
        "one row says the problem"
    );
    assert!(drawn.contains("the box did not answer"));
}

/// What the person or the box does while a secret card stands: a reading or an event of the
/// page, a tap of the card and the box's answer to it.
#[derive(Debug, Clone)]
enum Standing {
    Msg(inbox::Msg),
    /// The rows, holding the card at a place or not at all.
    Rows(Value, Option<usize>),
    /// The card's body in a state, or a failed reading of it.
    Body(Option<&'static str>),
    Ui(card::Ev),
    /// The box's answer to the card's tap: done, refused, or none.
    Answer(Option<bool>),
    /// The login's reach: writes or reads.
    Reach(bool),
}

const FIELD: &str = "secret/s/0";

/// The states the secret card's body is read in.
const STATES: [&str; 5] = ["standing", "failed", "refused", "unknown", "sent"];

fn standing() -> impl Strategy<Value = Standing> {
    // The rows and the reach are steps of their own, which the law follows.
    let own = |m: &inbox::Msg| {
        matches!(m, inbox::Msg::Host(i) if matches!(**i,
        Input::Held { ask: inbox::Hold::Rows(Watched::Proposals), .. } | Input::Context(_)))
    };
    prop_oneof![
        inbox_msg()
            .prop_filter("the law's own steps", move |m| !own(m))
            .prop_map(Standing::Msg),
        (inbox_read(), proptest::option::weighted(0.8, 0usize..5))
            .prop_map(|(rows, at)| Standing::Rows(rows, at)),
        proptest::option::weighted(0.8, prop::sample::select(STATES.to_vec()))
            .prop_map(Standing::Body),
        proptest::option::of(any::<bool>()).prop_map(Standing::Answer),
        any::<bool>().prop_map(Standing::Reach),
        prop_oneof![
            Just(card::Ev::Open(card::Step::Saying {
                verb: "dismiss".to_owned()
            })),
            Just(card::Ev::Open(card::Step::Confirming {
                verb: "store".to_owned()
            })),
            Just(card::Ev::Close),
            Just(card::Ev::Typed("not yet".to_owned())),
            Just(card::Ev::Details(components::Fold::Open)),
            Just(card::Ev::Yes(0)),
            Just(card::Ev::Dismiss),
        ]
        .prop_map(Standing::Ui),
    ]
}

/// The secret card `s/0` in `state`, which asks a value.
pub(crate) fn secret_card(state: &str) -> Value {
    use proptest::strategy::ValueTree as _;
    let mut secret = proposal(0)
        .new_tree(&mut proptest::test_runner::TestRunner::deterministic())
        .expect("a row")
        .current();
    secret["state"] = json!(state);
    secret["act"] =
        json!({"kind": "secret", "label": "the calendar's link", "found": null, "link": null});
    secret["card"]["answers"] =
        json!([{"verb": "store", "label": "Store", "asks": "value", "input": "The link"}]);
    secret["card"]["by"] = json!({"kind": "secretary"});
    secret["card"]["problem"] = json!("");
    secret["card"]["link"] = json!(null);
    secret
}

/// A value typed on the inbox is sent once: the tab is asked to keep none.
#[test]
fn a_value_typed_on_the_inbox_is_not_kept() {
    use viewtree::Program;
    let (mut m, _) = inbox::Inbox::init(inbox::Flags {
        context: context(true),
        open: String::new(),
        now: 1_790_000_000_000,
    });
    read_chains(&mut m);
    let key = card::Key {
        conversation: "s".to_owned(),
        index: 0,
    };
    let row = json!({"id": "ps", "asked": "proposal:s/0", "serves": null, "headline": "", "by": {"kind": "secretary"},
        "why": "", "state": {"kind": "open"}, "at": "2026-10-05T04:00:00"});
    let rows = json!({"at": "", "proposals": [row]});
    inbox::Inbox::update(
        &mut m,
        answered(inbox::Hold::Rows(Watched::Proposals), &rows),
    );
    inbox::Inbox::update(
        &mut m,
        answered(
            inbox::Hold::Rows(Watched::Cards("s".to_owned())),
            &drawn_cards("s", &[(secret_card("standing"), None)]),
        ),
    );
    inbox::Inbox::update(
        &mut m,
        inbox::Msg::Card(key.clone(), card::Ev::Entered(card::Entry::Filled)),
    );
    let sent: Vec<_> = inbox::Inbox::update(&mut m, inbox::Msg::Card(key, card::Ev::Yes(0)))
        .into_iter()
        .filter_map(|e| {
            if let Effect::Other(AppEffect::Seal {
                seal: Proof::Value { secret },
                ..
            }) = e
            {
                Some(secret)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        sent,
        [Secret::Field {
            field: FIELD.to_owned(),
            keep: None
        }]
    );
}

/// The first element of `seen` (depth first) that `is` takes.
fn found<'a>(
    seen: &'a [viewtree::dom::Seen],
    is: &dyn Fn(&BTreeMap<String, String>) -> bool,
) -> Option<&'a BTreeMap<String, String>> {
    seen.iter().find_map(|s| match s {
        viewtree::dom::Seen::Element { attrs, kids, .. } => {
            if is(attrs) {
                Some(attrs)
            } else {
                found(kids, is)
            }
        }
        viewtree::dom::Seen::Text(_)
        | viewtree::dom::Seen::Foreign { .. }
        | viewtree::dom::Seen::Block { .. } => None,
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Law (the secret ask rests on it): whatever the order of readings (rows, card bodies in any
    /// state, prices, a chain's problem coming and going, a failed ask, the reach), of the
    /// person's steps (taps and Dismiss among them, each a tap on its way until its value is sealed)
    /// and of the box's answers, a secret card's field is drawn while the card
    /// stands answerable to a writer, once for each such stay, and never made another card's.
    #[test]
    fn a_standing_secret_card_keeps_its_field(
        writes: bool,
        steps in proptest::collection::vec(standing(), 0..24),
    ) {
        use viewtree::Program;
        let key = card::Key { conversation: "s".to_owned(), index: 0 };
        let rows = |others: &Value, at: Option<usize>| {
            let mut rows = others.clone();
            let list = rows["proposals"].as_array_mut().expect("rows");
            let secret = json!({"id": "ps", "asked": "proposal:s/0", "serves": null, "headline": "", "by": {"kind": "secretary"},
                "why": "", "state": {"kind": "open"}, "at": "2026-10-05T04:00:00"});
            if let Some(at) = at {
                list.insert(at.min(list.len()), secret);
            }
            answered(inbox::Hold::Rows(Watched::Proposals), &rows)
        };
        let (mut m, _) = inbox::Inbox::init(inbox::Flags { context: context(writes), open: String::new(), now: 1_790_000_000_000 });
        read_chains(&mut m);
        inbox::Inbox::update(&mut m, rows(&json!({"at": "", "proposals": []}), Some(0)));
        let (mut painter, first) = viewtree::Painter::start(inbox::Inbox::view(&m));
        let mut dom = viewtree::dom::Dom::default();
        dom.apply(&first);
        let (mut field, mut drawn, mut reach, mut state) = (None, 0, writes, None);
        for step in steps {
            match &step {
                Standing::Reach(writes) => reach = *writes,
                Standing::Body(Some(read)) => state = Some(*read),
                _ => {}
            }
            let msg = match step {
                Standing::Msg(msg) => msg,
                Standing::Rows(others, at) => rows(&others, at),
                Standing::Body(Some(state)) => answered(inbox::Hold::Rows(Watched::Cards("s".to_owned())), &drawn_cards("s", &[(secret_card(state), None)])),
                Standing::Body(None) => inbox::Msg::Host(Box::new(held_as(inbox::Hold::Rows(Watched::Cards("s".to_owned())), Reading::Error { e: "the box did not answer".to_owned() }))),
                Standing::Ui(ev) => inbox::Msg::Card(key.clone(), ev),
                Standing::Answer(answer) => inbox::Msg::Host(Box::new(Input::Answered {
                    ask: inbox::Ask::Card(sealing(key.clone(), "p0")),
                    answer: match answer {
                        Some(true) => Answer::Done { body: Text::printed(&&a_sealed_value()) },
                        Some(false) => Answer::Refused { status: 409, words: "refused".to_owned() },
                        None => Answer::Unreached,
                    },
                })),
                Standing::Reach(writes) => inbox::Msg::Host(Box::new(Input::Context(context(writes)))),
            };
            inbox::Inbox::update(&mut m, msg);
            let patches = painter.paint(inbox::Inbox::view(&m));
            for patch in &patches {
                if let viewtree::Patch::Set { id, name, value } = patch && name == "data-field" {
                    if value == FIELD {
                        drawn += 1;
                        field = Some(*id);
                    } else {
                        prop_assert_ne!(Some(*id), field, "the field became {}", value);
                    }
                }
            }
            prop_assert!(drawn <= 1, "the field was drawn {} times in one stay", drawn);
            dom.apply(&patches);
            let page = dom.page();
            let drawn_here = |what: &str| found(&page, &|a| a.get("data-field").is_some_and(|f| f == what)).is_some();
            let stands = drawn_here("card/s/0") && reach && state.is_some_and(|s| ["standing", "failed", "refused"].contains(&s));
            prop_assert!(!stands || drawn_here(FIELD), "a standing card a writer reads lost its field");
            if !drawn_here(FIELD) {
                (field, drawn) = (None, 0);
            }
        }
    }
}

pub(crate) fn answered(ask: inbox::Hold, body: &Value) -> inbox::Msg {
    let v = Answer::Done {
        body: Text::printed(body),
    };
    inbox::Msg::Host(Box::new(held_as(ask, Reading::Val { v })))
}

/// The host's answer to what a card asked of it.
pub(crate) fn host(asking: card::Asking, body: &Value) -> inbox::Msg {
    inbox::Msg::Host(Box::new(Input::Answered {
        ask: inbox::Ask::Card(asking),
        answer: Answer::Done {
            body: Text::printed(body),
        },
    }))
}

/// The Inbox's rows: one secretary proposal per (conversation, index, state).
pub(crate) fn rows_of<'a>(rows: impl IntoIterator<Item = (&'a str, usize, Value)>) -> Value {
    let proposals: Vec<Value> = rows.into_iter().enumerate().map(|(n, (c, i, state))| json!({"id": format!("p{n}"),
        "asked": format!("proposal:{c}/{i}"), "serves": null, "headline": "", "by": {"kind": "secretary"},
        "why": "", "state": state, "at": "2026-11-10T04:00:00"})).collect();
    json!({"at": "", "proposals": proposals})
}

/// A draw while a card is still on its way shows no row, so what arrives later moves nothing
/// already drawn.
#[test]
fn nothing_is_drawn_until_every_card_is_read() {
    use proptest::strategy::ValueTree as _;
    use viewtree::Program;
    let row = proposal(0)
        .new_tree(&mut proptest::test_runner::TestRunner::deterministic())
        .expect("a row")
        .current();
    let cards = |conversation: &str| {
        answered(
            inbox::Hold::Rows(Watched::Cards(conversation.to_owned())),
            &drawn_cards(conversation, &[(row.clone(), None)]),
        )
    };
    let (mut m, _) = inbox::Inbox::init(inbox::Flags {
        context: context(true),
        open: String::new(),
        now: 1_790_000_000_000,
    });
    read_chains(&mut m);
    inbox::Inbox::update(
        &mut m,
        answered(
            inbox::Hold::Rows(Watched::Proposals),
            &rows_of([
                ("a", 0, json!({"kind": "open"})),
                ("b", 0, json!({"kind": "open"})),
            ]),
        ),
    );
    inbox::Inbox::update(&mut m, cards("a"));
    inbox::Inbox::update(
        &mut m,
        inbox::Msg::Fold(inbox::Group::Setup, components::Fold::Open),
    );
    let drawn = |m: &inbox::Model| format!("{:?}", viewtree::dom::fresh(&inbox::Inbox::view(m)));
    let asking = drawn(&m);
    assert!(asking.contains("Asking"), "one card is still out: {asking}");
    assert!(
        !asking.contains("card/"),
        "no card is drawn before the last arrives: {asking}"
    );
    inbox::Inbox::update(
        &mut m,
        inbox::Msg::Fold(inbox::Group::Setup, components::Fold::Open),
    );
    inbox::Inbox::update(&mut m, cards("b"));
    let answered = drawn(&m);
    assert!(
        answered.contains("Answered") && answered.contains("card/"),
        "{answered}"
    );
}

/// Both chains the page reads have answered with nothing open, and the page has opened its Inbox.
pub(crate) fn read_chains(m: &mut inbox::Model) {
    use viewtree::Program;
    for msg in chains_read(&opening(&["p0", "p1"])) {
        inbox::Inbox::update(m, msg);
    }
}

pub(crate) fn chains_read(opening: &Value) -> [inbox::Msg; 3] {
    let [life, upkeep] = ["life", "suzatary"].map(|chain| {
        answered(
            inbox::Hold::Rows(Watched::Decisions(chain.to_owned())),
            &json!({"at": "2026-10-05T04:00:00", "heads": [], "read": {}, "entries": [], "failed": [], "next": null}),
        )
    });
    let opened = answered(inbox::Hold::Card(card::Held::Opening), opening);
    [life, upkeep, opened]
}

/// Law: a fold event names the fold it asks for, so a press delivered twice leaves the fold as
/// one delivery did.
#[test]
fn a_fold_press_delivered_twice_leaves_the_fold_open() {
    use proptest::strategy::ValueTree as _;
    use viewtree::Program;
    let row = proposal(2)
        .new_tree(&mut proptest::test_runner::TestRunner::deterministic())
        .expect("a row")
        .current();
    let (mut m, _) = inbox::Inbox::init(inbox::Flags {
        context: context(true),
        open: String::new(),
        now: 1_790_000_000_000,
    });
    read_chains(&mut m);
    inbox::Inbox::update(
        &mut m,
        answered(
            inbox::Hold::Rows(Watched::Proposals),
            &rows_of([("a", 2, json!({"kind": "open"}))]),
        ),
    );
    inbox::Inbox::update(
        &mut m,
        answered(
            inbox::Hold::Rows(Watched::Cards("a".to_owned())),
            &drawn_cards("A", &[(row, None)]),
        ),
    );
    inbox::Inbox::update(
        &mut m,
        inbox::Msg::Fold(inbox::Group::Setup, components::Fold::Open),
    );
    let drawn = |m: &inbox::Model| format!("{:?}", viewtree::dom::fresh(&inbox::Inbox::view(m)));
    let key = card::Key {
        conversation: "a".to_owned(),
        index: 2,
    };
    let press = || inbox::Msg::Card(key.clone(), card::Ev::Details(components::Fold::Open));
    let shut = drawn(&m);
    assert!(shut.contains("card/"), "the card is drawn: {shut}");
    inbox::Inbox::update(&mut m, press());
    let once = drawn(&m);
    inbox::Inbox::update(&mut m, press());
    assert_ne!(shut, once, "the press opens the details");
    assert_eq!(once, drawn(&m), "the same press again changes nothing");
}

/// How many elements of `seen` carry `name` as `value`.
pub(crate) fn drawn_with(seen: &[viewtree::dom::Seen], name: &str, value: &str) -> usize {
    seen.iter()
        .map(|s| match s {
            viewtree::dom::Seen::Element { attrs, kids, .. } => {
                usize::from(attrs.get(name).is_some_and(|v| v == value))
                    + drawn_with(kids, name, value)
            }
            viewtree::dom::Seen::Text(_)
            | viewtree::dom::Seen::Foreign { .. }
            | viewtree::dom::Seen::Block { .. } => 0,
        })
        .sum()
}

const ANSWERED: [&str; 9] = [
    "sent",
    "applied",
    "acted",
    "looked",
    "checked",
    "dismissed",
    "superseded",
    "withdrawn",
    "doneelsewhere",
];

/// Law: the two readings of an answered card (the Inbox's rows and the card's body) arrive in
/// either order, and once its answer is whole its item is in the pile exactly once and not in the open
/// list. Every answered state, every way of the tap and every order is tried.
#[test]
fn an_answered_card_stays_in_the_pile_while_its_readings_arrive() {
    use viewtree::Program;
    /// How far the page's own answer to the card is.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Tap {
        /// The card was answered on another device or by the box itself.
        Elsewhere,
        Held,
    }
    let rows = |state: Value| {
        answered(
            inbox::Hold::Rows(Watched::Proposals),
            &rows_of([("s", 0, state)]),
        )
    };
    let card = |state: &str| {
        answered(
            inbox::Hold::Rows(Watched::Cards("s".to_owned())),
            &drawn_cards("s", &[(secret_card(state), None)]),
        )
    };
    let key = card::Key {
        conversation: "s".to_owned(),
        index: 0,
    };
    let yes = || {
        let filled = card::Ev::Entered(card::Entry::Filled);
        [filled, card::Ev::Yes(0)].map(|ev| inbox::Msg::Card(key.clone(), ev))
    };
    let begun = |tap: Tap| -> Vec<inbox::Msg> {
        match tap {
            Tap::Elsewhere => Vec::new(),
            Tap::Held => {
                let sealed = host(sealing(key.clone(), "p0"), &a_sealed_value());
                let at = host(moment(key.clone(), "p0"), &json!(1_790_000_000_000_u64));
                yes().into_iter().chain([sealed, at]).collect()
            }
        }
    };
    let drawn = |m: &inbox::Model, name: &str, value: &str| {
        let mut dom = viewtree::dom::Dom::default();
        dom.apply(&viewtree::Painter::start(inbox::Inbox::view(m)).1);
        drawn_with(&dom.page(), name, value)
    };
    let in_pile_only = |m: &inbox::Model, said: &str| {
        assert_eq!(drawn(m, "data-pile", "p0"), 1, "in the pile: {said}");
        assert_eq!(drawn(m, "data-field", "card/s/0"), 0, "open: {said}");
    };
    let done = json!({"kind": "completed", "at": "2026-09-21T10:00:00"});
    for (state, tap) in ANSWERED
        .iter()
        .flat_map(|s| [Tap::Elsewhere, Tap::Held].map(|tap| (s, tap)))
    {
        for body_first in [true, false] {
            let said = format!("{state} {tap:?} body_first={body_first}");
            let (mut m, _) = inbox::Inbox::init(inbox::Flags {
                context: context(true),
                open: String::new(),
                now: 1_790_000_000_000,
            });
            read_chains(&mut m);
            inbox::Inbox::update(&mut m, rows(json!({"kind": "open"})));
            inbox::Inbox::update(&mut m, card("standing"));
            inbox::Inbox::update(
                &mut m,
                inbox::Msg::Fold(inbox::Group::Settled, components::Fold::Open),
            );
            for (n, msg) in begun(tap).into_iter().enumerate() {
                inbox::Inbox::update(&mut m, msg);
                if n < yes().len() {
                    // The host reads the typed value from this field.
                    let fields = drawn(&m, "data-field", "secret/s/0");
                    assert_eq!(fields, 1, "read before it is sealed: {said}");
                }
            }
            if tap == Tap::Held {
                in_pile_only(&m, &said);
            }
            let mut steps = [card(state), rows(done.clone())];
            if !body_first {
                steps.reverse();
            }
            for msg in steps {
                inbox::Inbox::update(&mut m, msg);
                in_pile_only(&m, &said);
            }
        }
    }
}

/// Law: the code a sign-in asks for, which goes above the sign-in and would move it, waits
/// above the page and is counted as one new row, whether the person tapped the sign-in here or
/// not, whichever comes first of the open proposals and the card's rows.
#[test]
fn the_code_a_sign_in_brings_waits_above_and_is_counted() {
    use viewtree::News;
    use viewtree::program::{Covered, Hearing};
    let row = |act: Value, index: usize, state: &str, tries: u32| {
        let mut row = secret_card(state);
        row["act"] = act;
        row["index"] = index.into();
        row["tries"] = tries.into();
        row
    };
    let sign_in = |state, tries| {
        let act = json!({"kind": "sign_in", "sentence": "Sign in to a model."});
        row(act, 0, state, tries)
    };
    let mut code = row(
        json!({"kind": "sign_in_code", "url": "https://example.test/authorize", "sentence": "Paste the code."}),
        1,
        "standing",
        0,
    );
    code["proposal"] = "p1".into();
    code["over"] = json!(suzatary_taps::drawn::over("p1"));
    code["sources"] = json!(["proposal:s/1", "proposal:s/0"]);
    let cards = |rows: &[Value]| {
        answered(
            inbox::Hold::Rows(Watched::Cards("s".to_owned())),
            // The code is the more urgent, so it goes above the sign-in and moves it.
            &drawn_cards(
                "s",
                &rows
                    .iter()
                    .cloned()
                    .zip([Some(0.5), Some(0.1)])
                    .collect::<Vec<_>>(),
            ),
        )
    };
    let open = |count: usize| {
        let rows = (0..count).map(|index| ("s", index, json!({"kind": "open"})));
        answered(inbox::Hold::Rows(Watched::Proposals), &rows_of(rows))
    };
    for own in [true, false] {
        for rows_first in [true, false] {
            let (mut rt, _) = Runtime::<inbox::Inbox>::start(inbox::Flags {
                context: context(true),
                open: String::new(),
                now: 1_790_000_000_000,
            });
            for msg in chains_read(&opening(&["p0", "p1"])) {
                rt.step(msg);
            }
            rt.step(open(1));
            rt.step(cards(&[sign_in("standing", 0)]));
            if own {
                let key = card::Key {
                    conversation: "s".to_owned(),
                    index: 0,
                };
                rt.step(inbox::Msg::Card(
                    key.clone(),
                    card::Ev::Entered(card::Entry::Filled),
                ));
                rt.step(inbox::Msg::Card(key, card::Ev::Yes(0)));
            }
            rt.step(cards(&[sign_in("started", 1)]));
            // A page with no row on the screen takes every reading, so report all of them.
            rt.look(None, &(0..10_000).collect::<Vec<_>>());
            let mut readings = [cards(&[sign_in("started", 1), code.clone()]), open(2)];
            if !rows_first {
                readings.reverse();
            }
            for reading in readings {
                rt.hear(reading, Hearing::Reading, &Covered::default());
            }
            assert_eq!(
                (rt.waiting(), rt.news()),
                (1, News::New { rows: 1 }),
                "own: {own}, rows first: {rows_first}"
            );
        }
    }
}

/// Law: what became of the person's own tap is drawn at once, though the card's row and the letter
/// that tells the page's own Inbox come one after the other, whichever is first.
#[test]
fn a_tap_that_was_not_sent_is_said_at_once() {
    use prosopon::kept::Line;
    use prosopon_store::server::Says;
    use suzatary_pages::shared::{Msg, Sharing};
    use suzatary_taps::drawn;
    use viewtree::live;
    use viewtree::program::{Covered, Hearing, Program as _};
    let key = card::Key {
        conversation: "s".to_owned(),
        index: 0,
    };
    let card = |row: Value| {
        Msg::Page(answered(
            inbox::Hold::Rows(Watched::Cards("s".to_owned())),
            &drawn_cards("s", &[(row, None)]),
        ))
    };
    for row_first in [true, false] {
        let (mut rt, _) = Runtime::<Sharing<inbox::Inbox>>::start(inbox::Flags {
            context: context(true),
            open: String::new(),
            now: 1_790_000_000_000,
        });
        let rows = answered(
            inbox::Hold::Rows(Watched::Proposals),
            &rows_of([("s", 0, json!({"kind": "open"}))]),
        );
        let filled = card::Ev::Entered(card::Entry::Filled);
        let steps = chains_read(&opening(&["p0", "p1"]))
            .into_iter()
            .chain([rows])
            .map(Msg::Page);
        let taps = [
            inbox::Msg::Card(key.clone(), filled),
            inbox::Msg::Card(key.clone(), card::Ev::Yes(0)),
            host(sealing(key.clone(), "p0"), &a_sealed_value()),
            host(moment(key.clone(), "p0"), &json!(1_790_000_000_000_u64)),
        ];
        let steps = steps.chain([card(secret_card("standing"))]);
        for step in steps.chain(taps.map(Msg::Page)) {
            rt.step(step);
        }
        let hold = holds(&rt).pop().expect("the tap waits for its Undo");
        let names = vec![hold.thing.name()];
        let over = Says::Device(Line::Gone { names });
        rt.step(Msg::Heard(Box::new(live::Spoken::Device(
            live::Heard::Took(over),
        ))));
        let tap = hold.rests[0].text().expect("a print");
        let mut inbox = drawn::Asked::of(&["p0"]);
        inbox.takes(tap);
        inbox.answers("p0", drawn::not_sent());
        let mut failed = secret_card("failed");
        failed["tries"] = 1.into();
        failed["over"] = json!(inbox.over("p0"));
        // A page with no row on the screen takes every reading, so report all of them.
        rt.look(None, &(0..10_000).collect::<Vec<_>>());
        let mut readings = [card(failed), letter(&inbox.told())];
        if !row_first {
            readings.reverse();
        }
        for reading in readings {
            rt.hear(reading, Hearing::Reading, &Covered::default());
        }
        let mut dom = viewtree::dom::Dom::default();
        dom.apply(&viewtree::Painter::start(Sharing::<inbox::Inbox>::view(rt.model())).1);
        let page = dom.page();
        let drawn = [("data-pile", "p0"), ("data-field", "card/s/0")]
            .map(|(name, value)| drawn_with(&page, name, value));
        assert_eq!(drawn, [0, 1], "row first: {row_first}");
        assert_eq!(rt.waiting(), 0, "row first: {row_first}");
    }
}
