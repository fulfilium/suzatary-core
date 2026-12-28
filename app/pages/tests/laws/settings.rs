use crate::cards::*;
use crate::common::*;
use prosopon::kept::Given;
use prosopon_store::server::Gives;
use suzatary_pages::shared;
use viewtree::live;
use viewtree::program::{Covered, Hearing, Program as _};

fn overview() -> impl Strategy<Value = Value> {
    let line = |n: u8, standing: Value, cards: Value| {
        let replaces = if n.is_multiple_of(2) {
            json!([{"label": "its token", "handle": format!("h{n}")}])
        } else {
            json!([])
        };
        json!({"key": format!("l{n}"), "label": format!("Line {n}"), "detail": null,
            "standing": standing, "cards": cards, "replaces": replaces})
    };
    (
        proptest::collection::vec(
            (
                0u8..4,
                prop::sample::select(vec![
                    json!({"kind": "kept"}),
                    json!({"kind": "synced", "at": "2026-10-05T04:00:00"}),
                    json!({"kind": "locked"}),
                    json!({"kind": "missing", "what": ["a key", "a link"]}),
                    json!({"kind": "by_hand", "command": "suzatary auth", "why": "sign in"}),
                ]),
                prop::sample::select(vec![json!([]), json!(["proposal:setup/1"])]),
            ),
            0..4,
        ),
        any::<bool>(),
        prop::sample::select(vec![
            json!({"type": "NoPlugin"}),
            json!({"type": "NoSender"}),
            json!({"type": "Sends", "phones": []}),
        ]),
    )
        .prop_map(move |(lines, offers, push)| {
            let lines: Vec<Value> = lines.into_iter().map(|(n, s, c)| line(n, s, c)).collect();
            json!({"push": push, "groups": [{"group": "models", "lines": lines}, {"group": "mail", "lines": []}],
                "ask": "setup",
                "offers": if offers { json!([{"template": "google", "group": "mail", "title": "a Google account"}]) } else { json!([]) }})
        })
}

fn device() -> impl Strategy<Value = Value> {
    prop::sample::select(vec![
        json!(null),
        json!({"persist": {"type": "Granted"}, "usage": {"bytes": 1024.0, "count": 1}, "budget": 1e6, "host": "box.example.ts.net", "left_out": [],
            "signing": {"type": "Keyed", "key": "ab".repeat(32), "standing": "untrusted"},
            "app": {"type": "Refused"}}),
        json!({"persist": {"type": "Granted"}, "usage": {"bytes": 1024.0, "count": 1}, "budget": 1e6, "host": "box.example.ts.net", "left_out": [],
            "signing": {"type": "Keyed", "key": "ab".repeat(32), "standing": "trusted"},
            "app": {"type": "Denied", "e": "no answer"}}),
        json!({"persist": {"type": "Denied"}, "usage": {"bytes": 0.0, "count": 0}, "budget": 1e6, "host": "box.example.ts.net", "left_out": [],
            "signing": {"type": "Unreadable", "e": "it does not read"},
            "app": {"type": "Browser"}}),
    ])
}

fn settings_act() -> impl Strategy<Value = settings::Act> {
    prop_oneof![
        Just(settings::Act::Begin {
            template: "google".to_owned(),
            title: "a Google account (its mail and calendars)".to_owned(),
        }),
        Just(settings::Act::AskTrust {
            key: "ab".repeat(32)
        }),
        Just(settings::Act::Renew),
        Just(settings::Act::Pair {
            code: "BCDF-GHJK".to_owned()
        }),
        Just(settings::Act::Replace {
            handle: "h0".to_owned()
        }),
    ]
}

fn settings_msg() -> impl Strategy<Value = settings::Msg> {
    let host = |i: Input<settings::Hold, settings::Ask, settings::Stream>| {
        settings::Msg::Host(Box::new(i))
    };
    prop_oneof![
        held(settings::Hold::Overview, overview()).prop_map(host),
        held(settings::Hold::Device, device()).prop_map(host),
        Just(the_inbox()),
        watched()
            .prop_flat_map(move |(w, v)| held(settings::Hold::Rows(w), Just(v)))
            .prop_map(host),
        card_ev().prop_map(|(k, ev)| settings::Msg::Card(k, ev)),
        any::<bool>().prop_map(move |w| host(Input::Context(context(w)))),
        settings_act().prop_map(settings::Msg::Run),
        (
            settings_act(),
            prop::sample::select(vec![Some(200u16), Some(403), None])
        )
            .prop_map(move |(ask, status)| host(Input::Answered {
                ask: settings::Ask::Run(ask),
                answer: match status {
                    Some(200) => Answer::Done {
                        body: Text::printed(&json!({"id": "setup-1"})),
                    },
                    Some(status) => Answer::Refused {
                        status,
                        words: "no".to_owned()
                    },
                    None => Answer::Unreached,
                }
            })),
        Just(settings::Msg::Pairing(settings::Pairing::Closed)),
        prop::sample::select(vec!["", "BCDF"]).prop_map(|c| settings::Msg::Pairing(
            settings::Pairing::Open {
                code: c.to_owned(),
                said: suzatary_pages::form::Refusal::default()
            }
        )),
        Just(settings::Msg::Retry),
    ]
}

/// A card Settings reads that changes in any field, its outcome after the box's check say, asks
/// the overview again, waiting or settled: the line's health is in the overview, and nothing
/// else moves when a check lands after the tap's answer.
#[test]
fn a_card_that_changes_asks_the_overview_again() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::TestRunner;
    let mut runner = TestRunner::deterministic();
    let row = proposal(0).new_tree(&mut runner).expect("a row").current();
    let with = |state: &str, outcome: &str| {
        let mut r = row.clone();
        r["state"] = json!(state);
        r["outcome"] = json!(outcome);
        let body = crate::cards::drawn_cards("Setup", &[(r, None)]);
        settings::Msg::Host(Box::new(Input::Held {
            whose: viewtree::Whose::Outside,
            at: None,
            ask: settings::Hold::Rows(Watched::Cards("setup".to_owned())),
            reading: Reading::Val {
                v: Answer::Done {
                    body: Text::printed(&body),
                },
            },
            behind: None,
        }))
    };
    let again = |effects: &[Effect<settings::Ask>]| {
        effects
            .iter()
            .any(|e| matches!(e, Effect::Again { path, .. } if path == "/api/overview"))
    };
    let (mut rt, _) = Runtime::<settings::Settings>::start(settings::Flags {
        context: context(true),
        at: settings::Section::Top,
    });
    rt.step(with("sent", ""));
    assert!(
        again(&rt.step(with("sent", "its address could not be reached")).1),
        "a settled card's new outcome"
    );
    rt.step(with("standing", ""));
    assert!(
        again(&rt.step(with("standing", "checked")).1),
        "a waiting card's new outcome"
    );
    assert!(
        !again(&rt.step(with("standing", "checked")).1),
        "the same reading asks nothing"
    );
}

/// The box's answer to a tap asks the overview again: the box checks what the tap stored before it
/// answers, so the answer is when the line's health has moved.
#[test]
fn a_card_tap_answered_asks_the_overview_again() {
    let recorded: Value = serde_json::from_str(include_str!("allow.json")).expect("the recording");
    let grant = card::Key {
        conversation: "setup".to_owned(),
        index: 3,
    };
    let (mut rt, _) = Runtime::<shared::Sharing<settings::Settings>>::start(settings::Flags {
        context: context(true),
        at: settings::Section::Top,
    });
    let before = recorded["before"].as_array().expect("inputs").iter();
    let steps = std::iter::once(the_inbox())
        .chain(before.map(scene_input))
        .chain([
            settings::Msg::Card(grant, card::Ev::Yes(0)),
            scene_input(&recorded["answer"]),
        ]);
    for step in steps {
        rt.step(shared::Msg::Page(step));
    }
    let mut answer = opening(&[])["store"].clone();
    answer["refused"][waiting(&rt).as_str()] = "The box said no.".into();
    let spoken = live::Spoken::Other(
        "server".to_owned(),
        live::Heard::Took(prodrome_json::from_str(&answer.to_string()).expect("an answer")),
    );
    let effects = rt.step(shared::Msg::Heard(Box::new(spoken))).1;
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Again { path, .. } if path == "/api/overview")),
        "{effects:?}"
    );
}

/// The name of the one tap that waits for its Undo, as another window of this device would send it.
fn waiting(rt: &Runtime<shared::Sharing<settings::Settings>>) -> String {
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
    shared::Sharing::<settings::Settings>::subscriptions(rt.model())
        .iter()
        .flat_map(|(_, source)| given(source))
        .find_map(|given| match given {
            Given::Root(root) => root.rests.first().map(|tap| tap.name().to_hex()),
            Given::Unsigned(_) | Given::Replace { .. } => None,
        })
        .expect("the tap waits for its Undo")
}

/// The page of a person who writes, once it read `before` and the Inbox that asked its cards.
fn held_by(before: &[Value]) -> Runtime<settings::Settings> {
    let (mut rt, _) = Runtime::<settings::Settings>::start(settings::Flags {
        context: context(true),
        at: settings::Section::Top,
    });
    rt.step(the_inbox());
    for one in before {
        rt.step(scene_input(one));
    }
    rt
}

/// The Inbox that asked the cards of `allow.json`.
fn the_inbox() -> settings::Msg {
    let cards = ["p0", "p1", "p2", "p3", "p0123456789abcdef0123456789abcdef"];
    let v = Answer::Done {
        body: Text::printed(&opening(&cards)),
    };
    settings::Msg::Host(Box::new(held_as(
        settings::Hold::Card(card::Held::Opening),
        Reading::Val { v },
    )))
}

/// An input of `allow.json`, which names the ask it carries by a label. A recording holds no name
/// of an object, so each card gets the names the box's own writes about it have.
fn scene_input(one: &Value) -> settings::Msg {
    let mut one = one.clone();
    let cards = one["reading"]["v"]["body"]["proposals"].as_array_mut();
    for row in cards
        .into_iter()
        .flatten()
        .filter_map(|card| card.get_mut("row"))
    {
        let over = row["proposal"].as_str().map(suzatary_taps::drawn::over);
        row["over"] = json!(over.expect("a card has its proposal"));
    }
    if one["type"] == "Context" {
        let context = prodrome_json::from_str(&one.to_string()).expect("a context");
        return settings::Msg::Host(Box::new(Input::Context(context)));
    }
    let label = one["ask"].as_str().unwrap_or_default();
    let held = |ask: settings::Hold| {
        let reading = match &one["reading"] {
            r if r["type"] == "Val" => Reading::Val {
                v: Answer::Done {
                    body: Text::printed(&r["v"]["body"]),
                },
            },
            _ => Reading::Loading,
        };
        Input::Held {
            whose: viewtree::Whose::Outside,
            at: None,
            ask,
            reading,
            behind: None,
        }
    };
    let card = |index| card::Key {
        conversation: "setup".to_owned(),
        index,
    };
    let answered = |index| Input::Answered {
        ask: settings::Ask::Card(moment(card(index), &format!("p{index}"))),
        answer: Answer::Done {
            body: Text::printed(&one["answer"]["body"]),
        },
    };
    let input = match label {
        "overview" => held(settings::Hold::Overview),
        "card:0" => held(settings::Hold::Card(card::Held::Register(card(0)))),
        "card:1" => held(settings::Hold::Card(card::Held::Register(card(1)))),
        "card:2" => held(settings::Hold::Card(card::Held::Register(card(2)))),
        "card:3" => held(settings::Hold::Card(card::Held::Register(card(3)))),
        "rows:proposals" => held(settings::Hold::Rows(Watched::Proposals)),
        "rows:waiting" => held(settings::Hold::Rows(Watched::Waiting)),
        "rows:cards:setup" => held(settings::Hold::Rows(Watched::Cards("setup".to_owned()))),
        "answered:0" => answered(0),
        "answered:3" => answered(3),
        other => panic!("the recording holds no ask labelled {other}: {one}"),
    };
    settings::Msg::Host(Box::new(input))
}

/// THE LINK A GRANT'S YES SENDS IS THE ONE ITS LINE DREW BESIDE IT, SENT ONCE THE GRANT IS
/// PERFORMED: a link's card refused for its origin files a grant on the same line, and the
/// grant's yes taps the link's card again with the link the tab kept, once the rows say the grant
/// is performed (a tap the tab sealed is kept, not yet done). Once the grant is performed the
/// box's overview names it no more, so an overview read before the yes is taken must not lose the
/// link. `allow.json` is what the links scene's Settings page held before the yes was taken, the
/// overview read after it, and the answer: the order in which the resend can be lost.
#[test]
fn a_grant_taken_after_its_line_moved_still_sends_its_link_once_performed() {
    let recorded: Value = serde_json::from_str(include_str!("allow.json")).expect("the recording");
    let input = scene_input;
    let link = card::Key {
        conversation: "setup".to_owned(),
        index: 0,
    };
    let resends = |effects: &[Effect<settings::Ask>]| {
        effects.iter().any(|e| {
            matches!(e, Effect::Other(AppEffect::Seal { ask: settings::Ask::Card(card::Asking::Sealed { key, .. }), .. }) if *key == link)
        })
    };
    // The rows of the setup conversation as they read once the grant is performed.
    let mut performed = recorded["before"]
        .as_array()
        .expect("inputs")
        .iter()
        .rfind(|one| one["ask"] == "rows:cards:setup")
        .expect("the rows were read")
        .clone();
    for row in performed["reading"]["v"]["body"]["proposals"]
        .as_array_mut()
        .expect("proposals")
        .iter_mut()
        .map(|card| &mut card["row"])
        .filter(|row| row["act"]["kind"] == "grant")
    {
        row["state"] = "acted".into();
        row["card"]["answers"] = serde_json::json!([]);
    }
    for overview_first in [false, true] {
        let mut rt = held_by(recorded["before"].as_array().expect("inputs"));
        rt.step(settings::Msg::Card(
            card::Key {
                conversation: "setup".to_owned(),
                index: 3,
            },
            card::Ev::Yes(0),
        ));
        let effects = if overview_first {
            rt.step(input(&recorded["overview_after"]));
            rt.step(input(&recorded["answer"])).1
        } else {
            rt.step(input(&recorded["answer"])).1
        };
        assert!(
            !resends(&effects),
            "a taken yes is not a performed grant (the overview first: {overview_first})"
        );
        assert!(
            resends(&rt.step(input(&performed)).1),
            "the performed grant sends its link again (the overview read after it landing first: {overview_first})"
        );
    }
}

/// The recorded page of `allow.json`, its secret card's value typed and sent, and the secret each act
/// of that press carried.
fn value_sent(before: &[Value]) -> (Runtime<settings::Settings>, Vec<Secret>) {
    let card = card::Key {
        conversation: "setup".to_owned(),
        index: 0,
    };
    let mut rt = held_by(before);
    rt.step(settings::Msg::Card(
        card.clone(),
        card::Ev::Entered(card::Entry::Filled),
    ));
    let secrets = rt
        .step(settings::Msg::Card(card, card::Ev::Yes(0)))
        .1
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
    (rt, secrets)
}

fn typed_field(keep: Option<&str>) -> Secret {
    Secret::Field {
        field: "secret/setup/0".to_owned(),
        keep: keep.map(str::to_owned),
    }
}

/// A plugin's link may be sent again once its address is allowed, so the tab keeps its value until its
/// card asks no more, or is gone from its conversation.
#[test]
fn a_links_value_is_kept_until_its_card_asks_no_more() {
    let recorded: Value = serde_json::from_str(include_str!("allow.json")).expect("the recording");
    let before = recorded["before"].as_array().expect("inputs");
    let rows = before
        .iter()
        .rfind(|one| one["ask"] == "rows:cards:setup")
        .expect("the rows were read");
    let mut stored = rows.clone();
    let row = &mut stored["reading"]["v"]["body"]["proposals"][0]["row"];
    assert_eq!(row["act"]["kind"], "secret", "the link's own row");
    row["state"] = "acted".into();
    row["card"]["answers"] = json!([]);
    let mut gone = rows.clone();
    gone["reading"]["v"]["body"]["proposals"] = json!([]);
    let forgotten = |effects: &[Effect<settings::Ask>]| -> Vec<String> {
        effects
            .iter()
            .filter_map(|e| {
                if let Effect::Other(AppEffect::ForgetSecret { kept }) = e {
                    Some(kept.clone())
                } else {
                    None
                }
            })
            .collect()
    };
    for over in [&stored, &gone] {
        let (mut rt, sent) = value_sent(before);
        assert_eq!(sent, [typed_field(Some("setup/0"))]);
        assert_eq!(
            forgotten(&rt.step(scene_input(rows)).1),
            [""; 0],
            "it still asks"
        );
        assert_eq!(forgotten(&rt.step(scene_input(over)).1), ["setup/0"]);
        assert_eq!(forgotten(&rt.step(scene_input(over)).1), [""; 0], "once");
    }
}

/// No grant follows a key or a password, so the tab is asked to keep none: `allow.json`'s page with
/// its secret card on an account's line.
#[test]
fn a_value_typed_on_another_line_is_not_kept() {
    let recorded =
        include_str!("allow.json").replace("credential:ics/work", "account:ada@example.test");
    let recorded: Value = serde_json::from_str(&recorded).expect("the recording");
    let (_, sent) = value_sent(recorded["before"].as_array().expect("inputs"));
    assert_eq!(sent, [typed_field(None)]);
}

/// THE END OF WHAT THIS TAB BEGAN IS DRAWN AT ONCE: whether or not the page heard the box was at it,
/// a failure in the card's rows, and a success in those rows and in the overview that drops the card
/// from its line, in either order, wait behind no updates line. They do wait on a page that said no
/// yes to the card, and on one whose device did not keep the yes.
#[test]
fn what_this_tab_began_is_drawn_when_it_ends() {
    let recorded: Value = serde_json::from_str(include_str!("allow.json")).expect("the recording");
    let before = recorded["before"].as_array().expect("inputs");
    let last = |ask: &str| {
        let mut ones = before.iter();
        ones.rfind(|one| one["ask"] == ask)
            .expect("it was read")
            .clone()
    };
    let mut running = last("rows:cards:setup");
    let row = &mut running["reading"]["v"]["body"]["proposals"][0]["row"];
    let tries = row["tries"].as_u64().unwrap_or_default();
    row["state"] = "started".into();
    row["tries"] = (tries + 1).into();
    let mut done = running.clone();
    let row = &mut done["reading"]["v"]["body"]["proposals"][0]["row"];
    row["state"] = "acted".into();
    row["card"]["answers"] = json!([]);
    let mut failed = running.clone();
    failed["reading"]["v"]["body"]["proposals"][0]["row"]["state"] = "failed".into();
    let mut overview = last("overview");
    let groups = overview["reading"]["v"]["body"]["groups"].as_array_mut();
    for group in groups.expect("groups") {
        for line in group["lines"].as_array_mut().expect("lines") {
            let cards = line["cards"].as_array_mut().expect("cards");
            cards.retain(|card| card != "proposal:setup/0");
        }
    }
    let refused = settings::Msg::Host(Box::new(Input::Answered {
        ask: settings::Ask::Card(sealing(
            card::Key {
                conversation: "setup".to_owned(),
                index: 0,
            },
            "p0",
        )),
        answer: Answer::Refused {
            status: 403,
            words: "this device only reads".to_owned(),
        },
    }));
    // What the page made of its yes, and whether that makes the end its own.
    let yeses = [
        (None, false),
        (Some(None), true),
        (Some(Some(refused)), false),
    ];
    for (yes, own) in &yeses {
        for heard in [true, false] {
            for ends in [&[&done, &overview][..], &[&overview, &done], &[&failed]] {
                let mut rt = if let Some(answer) = yes {
                    let mut rt = value_sent(before).0;
                    answer.clone().map(|answer| rt.step(answer));
                    rt
                } else {
                    held_by(before)
                };
                if heard {
                    rt.step(scene_input(&running));
                }
                // A page with no row on the screen takes every reading, so report all of them.
                rt.look(None, &(0..10_000).collect::<Vec<_>>());
                for end in ends {
                    rt.hear(scene_input(end), Hearing::Reading, &Covered::default());
                }
                assert_eq!(
                    rt.waiting() == 0,
                    *own,
                    "yes: {}, own: {own}, heard: {heard}, the {} read first of {}",
                    yes.is_some(),
                    ends[0]["ask"],
                    ends.len()
                );
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn settings_laws(writes: bool, msgs in proptest::collection::vec(settings_msg(), 0..12)) {
        page_laws::<settings::Settings>(|| settings::Flags { context: context(writes), at: settings::Section::Top }, &msgs);
    }
}

/// What happens while a setup card that asks a value stands in Settings: the overview with its
/// offer or without, the Inbox's rows read or failing (the line that says the cards are on their
/// way comes and goes), this device's reading, the card's body, and the person's steps.
#[derive(Debug, Clone)]
enum Around {
    Overview(bool),
    Rows(bool),
    Device(Value),
    Body,
    Ui(card::Ev),
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Law (the secret ask rests on it, in Settings as in the Inbox): whatever comes and goes
    /// above Settings' cards (this device's part, the line that says the cards are on their way,
    /// the offers), a setup card's value field is drawn once while it stands and never made
    /// another's.
    #[test]
    fn a_settings_card_keeps_its_field_as_the_parts_above_it_come_and_go(
        steps in proptest::collection::vec(prop_oneof![
            any::<bool>().prop_map(Around::Overview),
            any::<bool>().prop_map(Around::Rows),
            device().prop_map(Around::Device),
            Just(Around::Body),
            prop_oneof![
                Just(card::Ev::Open(card::Step::Saying { verb: "dismiss".to_owned() })),
                Just(card::Ev::Close),
                Just(card::Ev::Details(components::Fold::Open)),
            ].prop_map(Around::Ui),
        ], 0..20),
    ) {
        use proptest::strategy::ValueTree as _;
        use viewtree::Program;
        const FIELD: &str = "secret/setup/1";
        let held = |ask: settings::Hold, reading: Reading<Answer>| settings::Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside, at: None, ask, reading, behind: None }));
        let done = |body: &Value| Reading::Val { v: Answer::Done { body: Text::printed(body) } };
        let mut secret = proposal(1).new_tree(&mut proptest::test_runner::TestRunner::deterministic()).expect("a row").current();
        secret["state"] = json!("standing");
        secret["act"] = json!({"kind": "secret", "label": "the calendar's link", "found": null, "link": null});
        secret["card"]["answers"] = json!([{"verb": "store", "label": "Store", "asks": "value", "input": "The link"}]);
        secret["card"]["problem"] = json!("");
        secret["card"]["link"] = json!(null);
        let overview = |offers: bool| json!({
            "groups": [{"group": "models", "lines": [{"key": "l0", "label": "Line 0", "detail": null,
                "standing": {"kind": "missing", "what": ["a link"]}, "cards": ["proposal:setup/1"], "replaces": []}]}],
            "ask": "setup",
            "offers": if offers { json!([{"template": "google", "group": "mail", "title": "a Google account"}]) } else { json!([]) },
            "push": {"type": "NoPlugin"}});
        let rows = json!({"at": "", "proposals": [{"id": "p1", "asked": "proposal:setup/1", "serves": null,
            "headline": "", "by": {"kind": "setup"}, "why": "", "state": {"kind": "open"}, "at": "2026-11-10T04:00:00"}]});
        let body = crate::cards::drawn_cards("Setup", &[(secret, None)]);
        let (mut m, _) = settings::Settings::init(settings::Flags { context: context(true), at: settings::Section::Top });
        settings::Settings::update(&mut m, held(settings::Hold::Overview, done(&overview(false))));
        let (mut painter, first) = viewtree::Painter::start(settings::Settings::view(&m));
        let mut dom = viewtree::dom::Dom::default();
        dom.apply(&first);
        let (mut field, mut drawn) = (None, 0);
        for step in steps {
            let msg = match step {
                Around::Overview(offers) => held(settings::Hold::Overview, done(&overview(offers))),
                Around::Rows(true) => held(settings::Hold::Rows(Watched::Proposals), done(&rows)),
                Around::Rows(false) => held(settings::Hold::Rows(Watched::Proposals), Reading::Error { e: "no answer".to_owned() }),
                Around::Device(device) => held(settings::Hold::Device, done(&device)),
                Around::Body => held(settings::Hold::Rows(Watched::Cards("setup".to_owned())), done(&body)),
                Around::Ui(ev) => settings::Msg::Card(card::Key { conversation: "setup".to_owned(), index: 1 }, ev),
            };
            settings::Settings::update(&mut m, msg);
            let patches = painter.paint(settings::Settings::view(&m));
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
            if !format!("{:?}", dom.page()).contains(FIELD) {
                (field, drawn) = (None, 0);
            }
        }
    }
}

/// A sync a timer ran on the box moves its registers while the page is open: the box's stream
/// then names a new digest, and the overview is asked again once for each.
#[test]
fn a_moved_register_digest_asks_the_overview_again() {
    let heard = |digest: &str| {
        settings::Msg::Host(Box::new(Input::Heard {
            whose: viewtree::Whose::Outside,
            at: None,
            id: String::new(),
            ask: settings::Stream::Overview,
            frame: json!({ "digest": digest }).to_string(),
        }))
    };
    let again = |effects: &[Effect<settings::Ask>]| {
        effects
            .iter()
            .any(|e| matches!(e, Effect::Again { path, .. } if path == "/api/overview"))
    };
    let (mut rt, _) = Runtime::<settings::Settings>::start(settings::Flags {
        context: context(true),
        at: settings::Section::Top,
    });
    assert!(!again(&rt.step(heard("a")).1), "the opening word");
    assert!(!again(&rt.step(heard("a")).1), "the same digest");
    assert!(again(&rt.step(heard("b")).1), "a moved digest");
}

/// Enter in the code field and the button beside it agree: a blank code pairs nothing, and a
/// typed one asks the box.
#[test]
fn a_blank_code_pairs_nothing() {
    let silent = |typed: &str| {
        let (mut rt, _) = Runtime::<settings::Settings>::start(settings::Flags {
            context: context(false),
            at: settings::Section::Top,
        });
        let device = json!({"persist": {"type": "Granted"}, "usage": {"bytes": 1024.0, "count": 1}, "budget": 1e6,
            "host": "box.example.ts.net", "left_out": [],
            "signing": {"type": "Keyed", "key": "ab".repeat(32), "standing": "untrusted"}, "app": {"type": "Browser"}});
        let overview =
            json!({"groups": [], "ask": "setup", "offers": [], "push": {"type": "NoPlugin"}});
        for (ask, body) in [
            (settings::Hold::Overview, &overview),
            (settings::Hold::Device, &device),
        ] {
            rt.step(settings::Msg::Host(Box::new(Input::Held {
                whose: viewtree::Whose::Outside,
                at: None,
                ask,
                reading: Reading::Val {
                    v: Answer::Done {
                        body: Text::printed(body),
                    },
                },
                behind: None,
            })));
        }
        rt.step(settings::Msg::Pairing(settings::Pairing::Open {
            code: typed.to_owned(),
            said: suzatary_pages::form::Refusal::default(),
        }));
        viewtree::silent_presses::<settings::Settings>([("settings", rt.model().clone())])
            .iter()
            .any(|s| s.label == "BCDF-GHJK")
    };
    assert!(silent("  "));
    assert!(!silent("BCDF-GHJK"));
}

/// THE CARD A TAP MAKES IS DRAWN AT ONCE: a link refused for its origin files the card that asks
/// to allow it, and the refusal can be drawn before that card is read. It names the tapped card, so
/// the page still waits for it then, and it waits behind no updates line. It does wait on a page
/// that said no yes. `allow.json` is read back to before the press.
#[test]
fn the_card_a_refusal_files_is_drawn_at_once_after_the_refusal_was() {
    let recorded: Value = serde_json::from_str(include_str!("allow.json")).expect("the recording");
    let mut after = recorded["before"].as_array().expect("inputs").clone();
    after.retain(|one| one["type"] != "Answered");
    let mut before = after.clone();
    let grant = |of: &Value| of["asked"] == "proposal:setup/3" || of["row"]["index"] == 3;
    let drop_from = |list: &mut Value| list.as_array_mut().expect("a list").retain(|r| !grant(r));
    for one in &mut before {
        let ask = one["ask"].as_str().map(str::to_owned);
        let body = &mut one["reading"]["v"]["body"];
        match ask.as_deref() {
            Some("rows:cards:setup") => {
                drop_from(&mut body["proposals"]);
                let link = &mut body["proposals"][0]["row"];
                link["state"] = "standing".into();
                link["tries"] = 0.into();
                link["outcome"] = "".into();
            }
            Some("rows:proposals") => drop_from(&mut body["proposals"]),
            Some("overview") => {
                for group in body["groups"].as_array_mut().expect("groups") {
                    for line in group["lines"].as_array_mut().expect("lines") {
                        let cards = line["cards"].as_array_mut().expect("cards");
                        cards.retain(|c| c != "proposal:setup/3");
                    }
                }
            }
            _ => {}
        }
    }
    let last = |ask: &str| {
        let mut ones = after.iter();
        ones.rfind(|one| one["ask"] == ask)
            .expect("it was read")
            .clone()
    };
    let mut refused = last("rows:cards:setup");
    drop_from(&mut refused["reading"]["v"]["body"]["proposals"]);
    let readings = [
        refused,
        last("rows:proposals"),
        last("rows:cards:setup"),
        last("overview"),
    ];
    for own in [true, false] {
        let mut rt = if own {
            value_sent(&before).0
        } else {
            held_by(&before)
        };
        // A page with no row on the screen takes every reading, so report all of them.
        rt.look(None, &(0..10_000).collect::<Vec<_>>());
        for reading in &readings {
            rt.hear(scene_input(reading), Hearing::Reading, &Covered::default());
        }
        assert_eq!(rt.waiting() == 0, own, "own: {own}");
        // The card leaving again is not waited for.
        rt.hear(
            scene_input(&readings[0]),
            Hearing::Reading,
            &Covered::default(),
        );
        assert!(rt.waiting() > 0, "own: {own}");
    }
}

/// THE CODE A SIGN-IN ASKS FOR IS DRAWN AT ONCE: the tap that starts a sign-in files the card that
/// takes its code, and the page draws that card once three readings have it: the open proposals, the
/// card's rows and the overview. In whichever order they come, and whether or not the page heard first
/// that the sign-in started, the card waits behind no updates line. It does wait on a page that said
/// no yes.
#[test]
fn the_code_a_sign_in_asks_for_is_drawn_at_once() {
    let recorded: Value = serde_json::from_str(include_str!("allow.json")).expect("the recording");
    let mut before = recorded["before"].as_array().expect("inputs").clone();
    for one in &mut before {
        if one["ask"] == "rows:cards:setup" {
            one["reading"]["v"]["body"]["proposals"][0]["row"]["act"] =
                json!({"kind": "sign_in", "sentence": "Sign in to a model."});
        }
    }
    let last = |ask: &str| {
        let mut ones = before.iter();
        ones.rfind(|one| one["ask"] == ask)
            .expect("it was read")
            .clone()
    };
    let mut started = last("rows:cards:setup");
    let row = &mut started["reading"]["v"]["body"]["proposals"][0]["row"];
    let tries = row["tries"].as_u64().unwrap_or_default();
    row["state"] = "started".into();
    row["tries"] = (tries + 1).into();
    let push = |list: &mut Value, one: Value| list.as_array_mut().expect("a list").push(one);
    let mut rows = started.clone();
    let mut code = rows["reading"]["v"]["body"]["proposals"][0]["row"].clone();
    code["index"] = 4.into();
    code["state"] = "standing".into();
    code["tries"] = 0.into();
    code["outcome"] = "".into();
    code["proposal"] = "p0123456789abcdef0123456789abcdef".into();
    code["sources"] = json!(["proposal:setup/4", "proposal:setup/0"]);
    code["act"] = json!({"kind": "sign_in_code", "url": "https://example.test/authorize", "sentence": "Paste the code."});
    push(
        &mut rows["reading"]["v"]["body"]["proposals"],
        json!({"row": code, "value": null}),
    );
    let mut proposals = last("rows:proposals");
    let waiting = &mut proposals["reading"]["v"]["body"]["proposals"];
    let mut open = waiting[0].clone();
    open["asked"] = "proposal:setup/4".into();
    open["id"] = "p0123456789abcdef0123456789abcdef".into();
    push(waiting, open);
    let mut overview = last("overview");
    let groups = overview["reading"]["v"]["body"]["groups"].as_array_mut();
    for line in groups
        .expect("groups")
        .iter_mut()
        .flat_map(|group| group["lines"].as_array_mut().expect("lines"))
    {
        let cards = &mut line["cards"];
        if cards
            .as_array()
            .is_some_and(|c| c.contains(&json!("proposal:setup/0")))
        {
            push(cards, "proposal:setup/4".into());
        }
    }
    let orders = [
        [&proposals, &rows, &overview],
        [&proposals, &overview, &rows],
        [&rows, &proposals, &overview],
        [&rows, &overview, &proposals],
        [&overview, &proposals, &rows],
        [&overview, &rows, &proposals],
    ];
    for own in [true, false] {
        for heard in [true, false] {
            for readings in orders {
                let mut rt = if own {
                    value_sent(&before).0
                } else {
                    held_by(&before)
                };
                if heard {
                    rt.step(scene_input(&started));
                }
                // A page with no row on the screen takes every reading, so report all of them.
                rt.look(None, &(0..10_000).collect::<Vec<_>>());
                for reading in readings {
                    rt.hear(scene_input(reading), Hearing::Reading, &Covered::default());
                }
                assert_eq!(
                    rt.waiting() == 0,
                    own,
                    "own: {own}, heard: {heard}, read in the order {:?}",
                    readings.map(|reading| &reading["ask"])
                );
            }
        }
    }
}
