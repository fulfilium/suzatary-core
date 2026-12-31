use crate::cards::*;
use crate::common::*;

fn windowed() -> impl Strategy<Value = Value> {
    prop_oneof![
        3 => (proptest::collection::vec(any::<bool>(), 0..5), proposals(), prop::sample::select(vec!["idle", "thinking"]), prop::sample::select(vec!["Asked", "Quiet", "Unheard"])).prop_flat_map(|(shape, cards, state, about)| {
            let rows: Vec<_> = (0..shape.len()).map(turn_row).collect();
            rows.prop_map(move |turns| {
                let rounds: Vec<Value> = (0..turns.len())
                    .map(|i| json!({"key": i, "opening": i, "trace": [], "answer": null,
                        "proposals": if i == 0 { json!([0, 1]) } else { json!([]) }, "earlier": []}))
                    .collect();
                let total = turns.len();
                let mut c = json!({"title": "talk", "proposals": cards});
                c["turns"] = json!(turns);
                c["rounds"] = json!(rounds);
                c["total"] = json!(total);
                c["state"] = json!(state);
                c["again"] = if total > 0 { json!(0) } else { json!(null) };
                json!({"type": "Read", "about": about, "payload": {"read": c, "html": {}, "drawn": []}})
            })
        }),
        1 => Just(json!({"type": "NotHere", "lines": 3, "why": "offline"})),
        1 => Just(json!({"type": "Unheard"})),
    ]
}

fn frame() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        r#"{"kind":"state","state":"thinking"}"#,
        r#"{"kind":"working","verb":"search"}"#,
        r#"{"kind":"delta","text":"Hi\n\nthere"}"#,
        r#"{"kind":"block","n":0,"sha":"ab","source":"Hi\n\n"}"#,
        r#"{"kind":"turn"}"#,
        r#"{"kind":"state","state":"idle"}"#,
        "not a frame",
    ])
    .prop_map(str::to_owned)
}

fn uploaded() -> impl Strategy<Value = Answer> {
    prop::sample::select(vec![
        Answer::Done {
            body: Text::printed(
                &json!({"kind": "kept", "file": {"id": "f1", "media_type": "application/pdf", "name": "w2.pdf", "private": ""}}),
            ),
        },
        Answer::Refused {
            status: 413,
            words: "too big".to_owned(),
        },
    ])
}

fn conversation_msg() -> impl Strategy<Value = conversation::Msg> {
    use conversation::{Ask, Hold, Msg};
    let host = |i: conversation::Input| Msg::Host(Box::new(i));
    prop_oneof![
        (reading(windowed()), behind()).prop_map(move |(reading, behind)| host(Input::Held { whose: viewtree::Whose::Outside,
            at: None,
            ask: Hold::Window,
            reading,
            behind
        })),
        frame().prop_map(move |frame| host(Input::Heard { whose: viewtree::Whose::Outside, at: None, id: String::new(),
            ask: conversation::Stream::Conversation,
            frame
        })),
        held(
            Hold::Draft,
            prop::sample::select(vec![
                json!({"draft": {"text": "", "references": [], "files": [], "attachments": []}, "others": []}),
                json!({"draft": {"text": "draft", "references": [], "files": [], "attachments": []}, "others": [{"text": "elsewhere", "references": [], "files": [], "attachments": []}]})
            ])
        )
        .prop_map(host),
        held(
            Hold::Uploads,
            prop::sample::select(vec![
                json!({"files": []}),
                json!({"files": [{"id": PICKED_ID, "preview": "blob:x", "standing": {"type": "Owed"}}]}),
                json!({"files": [{"id": PICKED_ID, "preview": "blob:x", "standing": {"type": "Withheld", "why": "its text names an identity number", "folder": "/my-files/Suzatary/Private"}}]})
            ])
        )
        .prop_map(host),
        held(
            Hold::Scroll,
            prop::sample::select(vec![
                json!({"by": "reader", "at": "above"}),
                json!({"by": "reader", "at": "bottom"}),
                json!({"by": "page", "at": "above"})
            ])
        )
        .prop_map(host),
        held(
            Hold::Block("ab".to_owned()),
            Just(json!({"html": "<p>Hi</p>", "key": "k"}))
        )
        .prop_map(host),
        composer_ev().prop_map(Msg::Composer),
        card_ev().prop_map(|(k, ev)| Msg::Card(k, ev)),
        Just(Msg::Quote("a line".to_owned())),
        Just(Msg::Earlier),
        Just(Msg::Pill),
        Just(Msg::Stop),
        Just(Msg::Regenerate),
        Just(Msg::Edit),
        (0usize..3).prop_map(|t| Msg::Erasing(Some(t))),
        Just(Msg::Erasing(None)),
        (0usize..3).prop_map(Msg::Erase),
        Just(Msg::Forget(3)),
        Just(Msg::Rename),
        Just(Msg::Renamed("A name".to_owned())),
        prop::option::of(Just("A name".to_owned())).prop_map(Msg::Named),
        outcome().prop_map(move |answer| host(Input::Answered {
            ask: Ask::Said(Box::new(conversation::Spoken {
                press: 0,
                text: "hello".to_owned(),
                references: Vec::new(),
                files: Vec::new(),
                mode: composer::Mode::Asking,
                resent: None,
            })),
            answer
        })),
        (prop::sample::select(vec!["A name", "Another"]), outcome()).prop_map(
            move |(title, answer)| host(Input::Answered {
                ask: Ask::Rename {
                    title: title.to_owned()
                },
                answer
            })
        ),
        uploaded().prop_map(move |answer| host(Input::Answered {
            ask: Ask::Composer(composer::Asking(picked_id())),
            answer
        })),
        Just(host(Input::Answered {
            ask: Ask::Slice,
            answer: Answer::Done {
                body: Text::printed(&json!(1_790_000_005_000_i64))
            }
        })),
        Just(host(Input::Opened {
            ask: conversation::Stream::Conversation
        })),
        any::<bool>().prop_map(move |w| host(Input::Context(context(w)))),
    ]
}

fn at() -> impl Strategy<Value = conversation::At> {
    let about = || ABOUT.to_owned();
    prop::sample::select(vec![
        conversation::At::Page {
            id: "talk".to_owned(),
            focus: true,
            at: None,
        },
        conversation::At::Talk { about: about() },
        conversation::At::Aside {
            about: about().parse().ok(),
        },
        conversation::At::Aside { about: None },
    ])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn conversation_laws(writes: bool, at in at(), msgs in proptest::collection::vec(conversation_msg(), 0..16)) {
        page_laws::<conversation::Conversation>(|| conversation::Flags { context: context(writes), at: at.clone() }, &msgs);
    }
}

/// The panel's reference, said in one round of the default conversation and not in another.
const ABOUT: &str = "todo:life/renewcard";

/// What happens to the default conversation on a device that holds part of it.
#[derive(Debug, Clone)]
enum Arrival {
    /// These rounds' lines land.
    Lines(Vec<usize>),
    /// The round's turns about the reference are rewound away: it touches it no more.
    Rewound(usize),
    /// A pull ends whole.
    Whole,
}

/// A conversation of rounds, each touching the reference or not, and its rounds landing in any
/// order and grouping, a rewind among them, the pull ending whole with the last or after it.
fn arrivals() -> impl Strategy<Value = (Vec<bool>, Vec<Arrival>)> {
    proptest::collection::vec(any::<bool>(), 1..7).prop_flat_map(|touches| {
        let n = touches.len();
        (
            Just(touches),
            Just((0..n).collect::<Vec<_>>()).prop_shuffle(),
            proptest::collection::vec(any::<bool>(), n),
            proptest::collection::vec((0..n, 0..n), 0..3),
            any::<bool>(),
        )
            .prop_map(|(touches, order, cuts, rewinds, whole_last)| {
                let mut steps = Vec::new();
                let mut batch = Vec::new();
                for (k, round) in order.into_iter().enumerate() {
                    batch.push(round);
                    if cuts[k] || k + 1 == touches.len() {
                        steps.push(Arrival::Lines(std::mem::take(&mut batch)));
                        let after = steps.len() - 1;
                        steps.extend(
                            rewinds
                                .iter()
                                .filter(|(at, _)| *at == after)
                                .map(|(_, r)| Arrival::Rewound(*r)),
                        );
                    }
                }
                if whole_last {
                    steps.push(Arrival::Whole);
                } else {
                    let at = steps
                        .iter()
                        .rposition(|s| matches!(s, Arrival::Lines(_)))
                        .unwrap_or(0);
                    steps.insert(at + 1, Arrival::Whole);
                }
                (touches, steps)
            })
    })
}

/// The device's lines at one step: the rounds held, which still touch the reference, and whether
/// a pull has ended whole.
#[derive(Debug, Clone, Default)]
struct Device {
    held: std::collections::BTreeSet<usize>,
    touches: Vec<bool>,
    rewound: usize,
    whole: bool,
}

impl Device {
    fn step(&mut self, a: &Arrival) {
        match a {
            Arrival::Lines(rounds) => self.held.extend(rounds),
            Arrival::Rewound(round) => {
                if self.held.contains(round) && self.touches[*round] {
                    self.touches[*round] = false;
                    self.rewound += 1;
                }
            }
            Arrival::Whole => self.whole = true,
        }
    }

    fn talks(&self) -> bool {
        self.held.iter().any(|r| self.touches[*r])
    }

    /// The worker's answer to the panel's window about `ABOUT` (`questions.ts`, "Window").
    fn answer(&self) -> Value {
        let (about, rounds): (&str, Vec<usize>) = if self.talks() {
            (
                "Asked",
                self.held
                    .iter()
                    .copied()
                    .filter(|r| self.touches[*r])
                    .collect(),
            )
        } else if self.whole {
            ("Quiet", self.held.iter().copied().collect())
        } else {
            ("Unheard", self.held.iter().copied().collect())
        };
        let turns: Vec<Value> = rounds
            .iter()
            .map(|&i| {
                let refs = if self.touches[i] { json!([ABOUT]) } else { json!([]) };
                json!({"index": i, "text": format!("question {i}"), "at": "2026-10-05T04:00:00", "attempt": "current", "gone": null,
                    "who": "person", "references": refs, "attachments": [], "queued": false})
            })
            .collect();
        let shapes: Vec<Value> = rounds
            .iter()
            .map(|&i| {
                json!({"key": i, "opening": i, "trace": [], "answer": null,
                    "proposals": [], "earlier": []})
            })
            .collect();
        // As the core's window counts it: the turns of the rounds about the reference, else every turn.
        let total = match about {
            "Asked" => rounds.len(),
            _ => self.held.len() + self.rewound,
        };
        json!({"type": "Read", "about": about, "payload": {"html": {}, "drawn": [], "read": {
            "id": "default", "title": "", "model": "", "opened": "2026-10-05T04:00:00",
            "lines": rounds.iter().map(|i| format!("l{i}")).collect::<Vec<_>>(), "turns": turns, "waiting": [], "proposals": [],
            "unplaced": [], "state": "idle", "first": rounds.first().copied().unwrap_or(total), "total": total, "again": null,
            "rounds": shapes}}})
    }
}

/// The page given `answer`, with every slice it asks for drawn; what it draws.
fn drawn_after(rt: &mut Runtime<conversation::Conversation>, answer: &Value) -> String {
    use conversation::{Ask, Hold, Msg};
    let held = settled(Hold::Window, answer);
    rt.step(Msg::Host(Box::new(held)));
    while rt.active().get(&Slot::Asked(Ask::Slice)).is_some() {
        let slice = Input::Answered {
            ask: Ask::Slice,
            answer: Answer::Done {
                body: Text::printed(&json!(1_790_000_005_000_i64)),
            },
        };
        rt.step(Msg::Host(Box::new(slice)));
    }
    format!(
        "{:?}",
        viewtree::dom::fresh(&<conversation::Conversation as viewtree::Program>::view(
            rt.model()
        ))
    )
}

/// Try again takes the refused message off the page, and it stands again where the send fails.
#[test]
fn a_refused_message_tried_again_leaves_and_returns_with_a_failed_send() {
    use conversation::{Ask, Msg};
    let flags = conversation::Flags {
        context: context(true),
        at: conversation::At::Talk {
            about: ABOUT.to_owned(),
        },
    };
    let (mut rt, _) = Runtime::<conversation::Conversation>::start(flags);
    let mut answer = Device {
        touches: vec![true],
        whole: true,
        held: [0].into(),
        rewound: 0,
    }
    .answer();
    answer["payload"]["read"]["waiting"] = json!([{"line": "own", "ruling": {"type": "Refused", "why": "too long",
        "words": {"type": "Question", "text": "again please", "references": [], "files": [], "attachments": []}}}]);
    assert!(drawn_after(&mut rt, &answer).contains("The box refused"));
    rt.step(Msg::Resend(conversation::Question::Line("own".to_owned())));
    assert!(!drawn_after(&mut rt, &answer).contains("The box refused"));
    rt.step(Msg::Host(Box::new(Input::Answered {
        ask: Ask::Said(Box::new(conversation::Spoken {
            press: 0,
            text: "again please".to_owned(),
            references: Vec::new(),
            files: Vec::new(),
            mode: composer::Mode::Asking,
            resent: Some("own".to_owned()),
        })),
        answer: Answer::Refused {
            status: 413,
            words: "too big".to_owned(),
        },
    })));
    assert!(drawn_after(&mut rt, &answer).contains("The box refused"));
}

/// A question stops being queued when its answer is done. It draws the same before and after, so a
/// finished answer under it does not wait behind the updates line.
#[test]
fn a_question_draws_the_same_queued_and_answered() {
    let drawn = |queued: bool| {
        let flags = conversation::Flags {
            context: context(true),
            at: conversation::At::Talk {
                about: ABOUT.to_owned(),
            },
        };
        let (mut rt, _) = Runtime::<conversation::Conversation>::start(flags);
        let mut answer = Device {
            touches: vec![true],
            whole: true,
            held: [0].into(),
            rewound: 0,
        }
        .answer();
        answer["payload"]["read"]["turns"][0]["queued"] = json!(queued);
        drawn_after(&mut rt, &answer)
    };
    assert_eq!(drawn(true), drawn(false));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The secretary beside a page is a function of the lines the device holds now: after any run
    /// of arrivals, rewinds and a pull ending whole, it draws what a page opened cold on the last
    /// answer draws, and its heading says "nothing" only when the lines are whole and none touches
    /// the reference.
    #[test]
    fn the_panel_draws_what_a_page_opened_on_the_lines_held_now_draws((touches, steps) in arrivals()) {
        let flags = || conversation::Flags { context: context(true), at: conversation::At::Talk { about: ABOUT.to_owned() } };
        let (mut long, _) = Runtime::<conversation::Conversation>::start(flags());
        let mut device = Device { touches, ..Device::default() };
        for step in &steps {
            device.step(step);
            let answer = device.answer();
            let lived = drawn_after(&mut long, &answer);
            let (mut cold, _) = Runtime::<conversation::Conversation>::start(flags());
            prop_assert_eq!(&lived, &drawn_after(&mut cold, &answer), "after {:?}", step);
            let heading = [
                (format!("About {ABOUT} · "), device.talks()),
                (format!("Nothing about {ABOUT} yet · "), !device.talks() && device.whole),
                (format!("Talk about {ABOUT} may not be on this device yet · "), !device.talks() && !device.whole),
            ];
            for (said, now) in heading {
                prop_assert_eq!(lived.contains(&said), now, "{} after {:?}: {}", said, step, lived);
            }
        }
    }
}

/// Each message the page draws: its side, and its words.
fn messages_drawn(seen: &viewtree::dom::Seen, said: &mut Vec<(String, String)>) {
    use viewtree::dom::Seen;
    let Seen::Element { attrs, kids, .. } = seen else {
        return;
    };
    match attrs
        .get("class")
        .and_then(|c| c.strip_prefix("prosopon-message "))
    {
        Some(class) => {
            let side = class
                .split(' ')
                .next()
                .unwrap_or_default()
                .trim_start_matches("prosopon-")
                .to_owned();
            said.push((side, text_of(kids)));
        }
        None => {
            for k in kids {
                messages_drawn(k, said);
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// A round's question is the reader's message and its answer the secretary's after it, in the
    /// rounds' order. What the box refused is on the reader's side, after what is done. The questions
    /// the box owes come last, then the one row their answer grows in.
    #[test]
    fn each_round_is_a_question_and_then_its_answer(answered in proptest::collection::vec(any::<bool>(), 0..6), refused: bool, thinking: bool) {
        let mut turns: Vec<Value> = Vec::new();
        let mut rounds = Vec::new();
        let mut expected = Vec::new();
        for (round, answered) in answered.iter().enumerate() {
            let turn = |index: usize, text: String, extra: Value| {
                let mut t = json!({"index": index, "text": text, "at": "2026-10-05T04:00:00", "attempt": "current", "gone": null});
                t.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
                t
            };
            let opening = turns.len();
            turns.push(turn(opening, format!("question {round};"), json!({"who": "person", "references": [], "attachments": [], "queued": false})));
            expected.push(("mine", format!("question {round};")));
            let answer = answered.then(|| {
                let words = format!("answer {round};");
                turns.push(turn(opening + 1, words.clone(), json!({"who": "model", "blocks": [{"source": words, "plain": words, "kind": "prose", "drawing": {"is": "source"}}]})));
                expected.push(("theirs", words));
                opening + 1
            });
            rounds.push(json!({"key": round, "opening": opening, "trace": [], "answer": answer,
                "proposals": [], "earlier": []}));
        }
        let owed = if thinking { answered.iter().rev().take_while(|a| !**a).count() } else { 0 };
        let waiting = if refused {
            expected.insert(expected.len() - owed, ("mine", "refused words;".to_owned()));
            json!([{"line": "own", "ruling": {"type": "Refused", "why": "too long",
                "words": {"type": "Question", "text": "refused words;", "references": [], "files": [], "attachments": []}}}])
        } else {
            json!([])
        };
        if owed > 0 {
            expected.push(("theirs", String::new()));
        }
        let state = if owed > 0 { "thinking" } else { "idle" };
        let total = turns.len();
        let answer = json!({"type": "Read", "about": "Asked", "payload": {"html": {}, "drawn": [], "read": {
            "id": "talk", "title": "talk", "model": "", "opened": "2026-10-05T04:00:00", "lines": [], "turns": turns,
            "waiting": waiting, "proposals": [], "unplaced": [], "state": state, "first": 0, "total": total, "again": null,
            "rounds": rounds}}});
        let at = conversation::At::Talk { about: ABOUT.to_owned() };
        let (mut rt, _) = Runtime::<conversation::Conversation>::start(conversation::Flags { context: context(true), at });
        drawn_after(&mut rt, &answer);
        let mut said = Vec::new();
        let seen = viewtree::dom::fresh(&<conversation::Conversation as viewtree::Program>::view(rt.model()));
        for s in &seen {
            messages_drawn(s, &mut said);
        }
        prop_assert_eq!(said.len(), expected.len(), "{:?}", said);
        for ((side, words), (want_side, want)) in said.iter().zip(&expected) {
            prop_assert_eq!(side, want_side, "{:?}", said);
            prop_assert!(words.contains(want), "{} in {:?}", want, said);
        }
    }
}

/// A question keeps one name from the press, through the window that holds it, to its answer.
#[test]
fn a_question_keeps_its_name_from_the_press_to_its_answer() {
    use conversation::{Ask, Msg};
    let (mut rt, _) = Runtime::<conversation::Conversation>::start(conversation::Flags {
        context: context(true),
        at: conversation::At::Talk {
            about: ABOUT.to_owned(),
        },
    });
    let window = |turns: Value, rounds: Value, state: &str, lines: Value| {
        let total = turns.as_array().map(Vec::len);
        json!({"type": "Read", "about": "Asked", "payload": {"html": {}, "drawn": [], "read": {
            "id": "talk", "title": "talk", "model": "", "opened": "2026-10-05T04:00:00", "lines": lines,
            "turns": turns, "waiting": [], "proposals": [], "unplaced": [], "state": state, "first": 0,
            "total": total, "again": null, "rounds": rounds}}})
    };
    let sealed = |rt: &Runtime<conversation::Conversation>| {
        let sealed = <conversation::Conversation as viewtree::Program>::sealed(rt.model());
        sealed
            .unanswered
            .into_iter()
            .map(|key| key.0)
            .collect::<Vec<_>>()
    };
    drawn_after(&mut rt, &window(json!([]), json!([]), "idle", json!([])));
    rt.step(Msg::Composer(composer::Ev::Typed("hello".to_owned())));
    rt.step(Msg::Composer(composer::Ev::Send));
    assert_eq!(sealed(&rt), ["question/pressed-0"]);
    rt.step(Msg::Host(Box::new(Input::Answered {
        ask: Ask::Said(Box::new(conversation::Spoken {
            press: 0,
            text: "hello".to_owned(),
            references: Vec::new(),
            files: Vec::new(),
            mode: composer::Mode::Asking,
            resent: None,
        })),
        answer: Answer::Done {
            body: Text::printed(&json!({"conversation": "talk", "line": "aa"})),
        },
    })));
    let question = json!({"index": 0, "text": "hello", "at": "2026-10-05T04:00:01", "attempt": "current", "gone": null,
        "who": "person", "references": [], "attachments": [], "queued": true});
    let round = |answer: Value| json!([{"key": 0, "opening": 0, "trace": [], "answer": answer, "proposals": [], "earlier": []}]);
    drawn_after(
        &mut rt,
        &window(
            json!([question]),
            round(json!(null)),
            "queued",
            json!(["aa"]),
        ),
    );
    assert_eq!(sealed(&rt), ["question/pressed-0"]);
    let answer = json!({"index": 1, "text": "Hi.", "at": "2026-10-05T04:00:02", "attempt": "current", "gone": null,
        "who": "model", "blocks": [{"source": "Hi.", "plain": "Hi.", "kind": "prose", "drawing": {"is": "source"}}]});
    drawn_after(
        &mut rt,
        &window(
            json!([question, answer]),
            round(json!(1)),
            "idle",
            json!(["aa", "bb"]),
        ),
    );
    assert!(sealed(&rt).is_empty());
}
