pub(crate) use proptest::prelude::*;
pub(crate) use prosopon::{Behind, Nothing, Slot};
pub(crate) use serde_json::{Value, json};
pub(crate) use suzatary_api::wire::{
    BriefRow, BriefingDay, BriefingPayload, BriefingRow, BriefingsPayload, CalendarPayload,
    RecordPayload, RecordSummary,
};
pub(crate) use suzatary_base::answer::Kind as BlockKind;
pub(crate) use suzatary_memory::secretary::memory::{FactId, Kind};
pub(crate) use suzatary_pages::reading::One;
pub(crate) use suzatary_pages::runtime::{
    AppEffect, Context, Effect, Gate, Input, Opened, Proof, Reach, Secret, Sub, Untrusted,
};
pub(crate) use suzatary_pages::todoparts::{Undone, Verb};
pub(crate) use suzatary_pages::waiting::Watched;
pub(crate) use suzatary_pages::zone::Offset;
pub(crate) use suzatary_pages::{
    briefing, briefings, calendar, card, chats, composer, conversation, conversations, inbox, mail,
    memory, message, needsyou, reading as one, secretary, settings, thread, todo, todos, typstlist,
};
pub(crate) use suzatary_topics::wire::topics::{
    BlockDrawing, BlockRow, FactRow, FactSaid, MemoryPayload, SaidOn,
};
pub(crate) use viewtree::Runtime;
pub(crate) use viewtree::kit::Reading;
pub(crate) use viewtree::{Answer, Text};

pub(crate) fn context(writes: bool) -> Context {
    Context {
        gate: if writes { Gate::Writes } else { Gate::Reads },
        reach: if writes {
            Reach::Writes
        } else {
            Reach::Reads {
                said: "This device is not trusted to write yet.".to_owned(),
                settings: true,
                key: Untrusted::Untrusted,
            }
        },
        offsets: vec![
            Offset {
                from: 0,
                minutes: 60,
            },
            Offset {
                from: 1_790_000_000_000,
                minutes: 120,
            },
        ],
        keys: if writes {
            suzatary_pages::runtime::Keys::Physical
        } else {
            suzatary_pages::runtime::Keys::Touch
        },
        opens: if writes {
            suzatary_pages::runtime::Opens::Beside
        } else {
            suzatary_pages::runtime::Opens::Over
        },
        clock: None,
        actor: None,
    }
}

pub(crate) fn row() -> impl Strategy<Value = Value> {
    (
        0u8..6,
        prop::sample::select(vec!["ada@example.test", "@odd", "bob"]),
        prop::sample::select(vec!["", "  ", "hello"]),
        prop::sample::select(vec!["", "2026-09-01T08:30:00", "2026-11-01T08:30:00"]),
        prop::sample::select(vec!["inbox", "archive"]),
        prop::sample::select(vec!["", "me@example.test"]),
        prop::sample::select(vec![
            json!({"kind": "undecided"}),
            json!({"kind": "todo", "todo": "renewcard"}),
            json!({"kind": "noise"}),
            json!({"kind": "skip"}),
        ]),
        prop::sample::select(vec![json!([]), json!(["ssn", "code"])]),
    )
        .prop_map(|(n, sender, subject, date, container, account, disposition, held)| {
            json!({"hash": format!("h{n}"), "id": format!("i{n}"), "sender": sender, "subject": subject,
                "date": date, "container": container, "account": account,
                "disposition": disposition, "held": held})
        })
}

pub(crate) fn page() -> impl Strategy<Value = Value> {
    (
        row(),
        prop::sample::select(vec!["", "t1"]),
        prop::sample::select(vec!["", "Dear Ada, [SSN ending 3456 · withheld]"]),
        any::<bool>(),
        prop::sample::select(vec![
            json!([]),
            json!([{"url": "https://example.test/a", "label": "a"}, {"url": "mailto:x@y", "label": ""}]),
        ]),
    )
        .prop_map(|(row, thread, body, truncated, links)| {
            json!({"row": row, "thread": thread, "body": body, "truncated": truncated,
                "links": links, "headers": [{"name": "From", "value": "ada@example.test"}], "todos": []})
        })
}

pub(crate) fn behind() -> impl Strategy<Value = Option<Behind>> {
    proptest::option::of(
        proptest::option::of(Just("offline".to_owned())).prop_map(|why| Behind {
            why,
            since: 1_780_000_000_000,
        }),
    )
}

pub(crate) fn reading(
    answer: impl Strategy<Value = Value>,
) -> impl Strategy<Value = Reading<Answer>> {
    prop_oneof![
        Just(Reading::Loading),
        Just(Reading::Error {
            e: "no answer".to_owned()
        }),
        (prop::sample::select(vec![400u16, 404])).prop_map(|status| Reading::Val {
            v: Answer::Refused {
                status,
                words: "no such message".to_owned()
            }
        }),
        Just(Reading::Val {
            v: Answer::Done {
                body: Text::printed(&json!({"shape": "another"}))
            }
        }),
        answer.prop_map(|body| Reading::Val {
            v: Answer::Done {
                body: Text::printed(&body)
            }
        }),
    ]
}

/// What the host holds for an ask, read from outside this tab with nothing newer behind it.
pub(crate) fn held_as<H, A, S>(ask: H, reading: Reading<Answer>) -> Input<H, A, S> {
    Input::Held {
        whose: viewtree::Whose::Outside,
        at: None,
        ask,
        reading,
        behind: None,
    }
}

/// [`held_as`] with the body the box sent.
pub(crate) fn settled<H, A, S>(ask: H, body: &Value) -> Input<H, A, S> {
    held_as(
        ask,
        Reading::Val {
            v: Answer::Done {
                body: Text::printed(body),
            },
        },
    )
}

pub(crate) fn held<H: Clone + std::fmt::Debug + 'static, A: std::fmt::Debug, S: std::fmt::Debug>(
    ask: H,
    answer: impl Strategy<Value = Value>,
) -> impl Strategy<Value = Input<H, A, S>> {
    (reading(answer), behind()).prop_map(move |(reading, behind)| Input::Held {
        whose: viewtree::Whose::Outside,
        at: None,
        ask: ask.clone(),
        reading,
        behind,
    })
}

// The small pages: answers built from the core's types and printed as the box prints them.

pub(crate) fn words() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        Just("one".to_owned()),
        Just("two words".to_owned()),
        Just("<b>three</b> & more".to_owned()),
    ]
}

pub(crate) fn printed<T: serde::Serialize>(t: &T) -> Value {
    serde_json::to_value(t).expect("a payload prints")
}

pub(crate) fn todo_write() -> impl Strategy<Value = todo::Write> {
    prop_oneof![
        prop::sample::select(vec![Verb::Done, Verb::Cancel, Verb::Reopen, Verb::Confirm]).prop_map(
            |verb| todo::Write::Act {
                acting: suzatary_pages::todoparts::Acting::Verb(verb)
            }
        ),
        Just(todo::Write::Act {
            acting: suzatary_pages::todoparts::Acting::UndoLast
        }),
        Just(todo::Write::Save),
        Just(todo::Write::Defer),
        (0usize..3).prop_map(|line| todo::Write::Tick { line }),
    ]
}

pub(crate) fn todo_asked() -> impl Strategy<Value = (todo::Ask, Answer)> {
    let taken = json!({"row": "r1"});
    let refused = Answer::Refused {
        status: 409,
        words: "refused".to_owned(),
    };
    let sample = json!({"t": 1_788_000_000.0, "v": 0.6});
    let drawn = json!({
        "window": {"from": 1_786_704_000.0, "now": 1_788_000_000.0, "to": 1_789_296_000.0},
        "past": [], "now": sample, "after": [], "label": "Fulfillment 60% now, watch"
    });
    let thirty = prop::sample::select(vec![
        json!({"type": "Unheld"}),
        json!({"type": "Nothing"}),
        json!({"type": "Drawn", "drawn": drawn}),
    ])
    .prop_map(|own| json!({"stream": ["a1"], "own": own, "goals": []}));
    (todo_write(), 0u8..5, any::<bool>(), thirty).prop_map(move |(write, which, ok, thirty)| {
        let (ask, done) = match which {
            0 => (todo::Ask::Written { write }, taken.clone()),
            1 => (todo::Ask::Thirty, thirty),
            2 => (
                todo::Ask::Undo {
                    of: Undone::By(Verb::Done),
                },
                Value::Null,
            ),
            3 => (
                todo::Ask::Undo {
                    of: Undone::LetGo {
                        row: "r1".to_owned(),
                    },
                },
                Value::Null,
            ),
            _ => (todo::Ask::LetGo, json!({})),
        };
        let answer = if ok {
            Answer::Done {
                body: Text::printed(&done),
            }
        } else {
            refused.clone()
        };
        (ask, answer)
    })
}

/// A loop through one to three todos, as the Prodrome prints it on the wire.
pub(crate) fn a_loop() -> impl Strategy<Value = suzatary_todo::wire::todo::Loop> {
    use prodrome_fpl::fpl::{Node, Path, Prodrome, Read, Step};
    (
        prop::sample::subsequence(vec!["a", "b", "c"], 1..=3),
        any::<bool>(),
    )
        .prop_map(|(names, moved)| {
            let node = |key: &str| Node::new(Prodrome::Legacy, key);
            let path = Path {
                from: node(names[0]),
                steps: names[1..]
                    .iter()
                    .chain(&names[..1])
                    .map(|key| Step {
                        to: node(key),
                        read: if moved {
                            Read::Moved
                        } else {
                            Read::SameInstant
                        },
                    })
                    .collect(),
            };
            suzatary_todo::wire::todo::Loop::of(prodrome_reading::view::Loop {
                path: &path,
                home: &None,
            })
        })
}

/// Why a row does not link, in the library's words (`view::Unlinked`): todos the set does not
/// hold, a call that did not expand, a term deeper than the bound, or several at once.
pub(crate) fn an_unlinked() -> impl Strategy<Value = String> {
    use prodrome_fpl::fpl::{Nesting, Node, Prodrome, Unknown};
    (
        prop::sample::subsequence(vec!["ghost", "gone"], 0..=2),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_filter(
            "a row that does not link lacks something",
            |(nodes, call, deep)| !nodes.is_empty() || *call || *deep,
        )
        .prop_map(|(nodes, call, deep)| {
            let unknown = Unknown {
                nodes: nodes
                    .into_iter()
                    .map(|key| Node::new(Prodrome::Legacy, key))
                    .collect(),
                calls: if call {
                    [prodrome_term::term::Unexpanded::Undefined(
                        prodrome_data::event::Hash::new("8d".repeat(32)).expect("a hash"),
                    )]
                    .into()
                } else {
                    std::collections::BTreeSet::new()
                },
                nesting: if deep {
                    Nesting::TooDeep
                } else {
                    Nesting::Within
                },
            };
            prodrome_reading::view::Unlinked {
                nodes: &unknown,
                home: &None,
                names: prodrome_reading::names::Named::none(),
            }
            .to_string()
        })
}

/// A row's `value`, `loop` and `unlinked` keys: a number, `∅`, on a loop (which reads `∅`), or
/// not linked with the library's sentence.
pub(crate) fn standing() -> impl Strategy<Value = (Value, Value, Value)> {
    prop_oneof![
        prop::sample::select(vec![json!(0.3), json!(0.6), json!(0.9), json!("absent")])
            .prop_map(|value| (value, Value::Null, json!(""))),
        a_loop().prop_map(|on_loop| (json!("absent"), printed(&on_loop), json!(""))),
        an_unlinked().prop_map(|why| (Value::Null, Value::Null, json!(why))),
    ]
}

pub(crate) fn text_of(seen: &[viewtree::dom::Seen]) -> String {
    seen.iter()
        .map(|node| match node {
            viewtree::dom::Seen::Element { kids, .. } => text_of(kids),
            viewtree::dom::Seen::Text(text) => text.clone(),
            other => format!("{other:?}"),
        })
        .collect()
}

pub(crate) fn list_entry(
    id: &'static str,
    refs: &'static [&'static str],
) -> impl Strategy<Value = Value> {
    (
        standing(),
        any::<bool>(),
        prop::sample::select(vec!["open", "completed"]),
    )
        .prop_map(move |((value, on_loop, unlinked), unconfirmed, state)| {
            let spec = if refs.is_empty() {
                json!({"kind": "flat", "value": 0.5})
            } else {
                json!({"kind": "conj", "p": -4.0, "terms": refs.iter().map(|r| json!({"kind": "ref", "todo": r})).collect::<Vec<_>>()})
            };
            json!({
                "todo": id, "state": state, "states": [state], "at": "", "claimed": "", "value": value,
                "loop": on_loop, "unlinked": unlinked, "moves": [], "recurring": false, "noted": [], "unconfirmed": unconfirmed, "conflicts": {},
                "authored": {
                    "rich": {"body": {"kind": "drawn", "name": format!("k-{id}"), "html": "<p>B</p>"}, "detail": {"kind": "source"},
                        "rationale": {"kind": "source"}, "waiting_on": {"kind": "source"}},
                    "block": {"kind": "todo", "name": "todo"}, "created": "2026-08-01", "body": format!("Do {id}"), "text": format!("Do {id}"),
                    "detail": "", "waiting_on": "", "rationale": [], "spec": spec,
                    "actor": "ada", "at": "2026-08-01T09:00:00", "source": Value::Null, "subtodos": [],
                },
                "candidates": [], "stream": [],
            })
        })
}

pub(crate) fn list_fold() -> impl Strategy<Value = Value> {
    (
        list_entry("a", &[]),
        list_entry("b", &["a"]),
        list_entry("c", &[]),
        0usize..4,
        any::<bool>(),
    )
        .prop_map(|(a, b, c, n, held)| {
            let entries: Vec<Value> = [a, b, c].into_iter().take(n).collect();
            if held {
                json!({"entries": entries, "at": "2026-09-04T12:00:00"})
            } else {
                Value::Null
            }
        })
}

pub(crate) fn one_msgs(
    answer: impl Strategy<Value = Value>,
) -> impl Strategy<Value = Vec<one::Msg>> {
    proptest::collection::vec(
        prop_oneof![
            held::<one::Hold, one::Ask, _>(one::Hold::Page, answer)
                .prop_map(|i| one::Msg::Host(Box::new(i))),
            any::<bool>().prop_map(|w| one::Msg::Host(Box::new(Input::Context(context(w))))),
            Just(one::Msg::Back),
            Just(one::Msg::Retry),
        ],
        0..8,
    )
}

pub(crate) fn answered<H: std::fmt::Debug, A: Clone + std::fmt::Debug + 'static>(
    ask: impl Strategy<Value = A>,
) -> impl Strategy<Value = Input<H, A>> {
    (ask, any::<bool>()).prop_map(|(ask, done)| Input::Answered {
        ask,
        answer: if done {
            Answer::Done {
                body: Text::printed(&json!({})),
            }
        } else {
            Answer::Refused {
                status: 409,
                words: "refused".to_owned(),
            }
        },
    })
}

pub(crate) fn opened<A>(writes: bool, at: A) -> Opened<A> {
    Opened {
        context: context(writes),
        at,
    }
}

pub(crate) fn turn_row(index: usize) -> impl Strategy<Value = Value> {
    (
        prop::sample::select(vec!["person", "model", "verb", "act", "gone"]),
        prop::sample::select(vec!["", "see todo:life/renewcard", "https://example.test/x"]),
    )
        .prop_map(move |(who, text)| {
            let base = json!({"index": index, "text": text, "at": "2026-10-05T04:00:00", "attempt": "current", "gone": null});
            let mut t = base.as_object().cloned().unwrap_or_default();
            let extra = match who {
                "person" => json!({"who": "person", "references": [], "attachments": [{"id": "a1", "media_type": "image/jpeg", "name": "", "private": ""}], "queued": false}),
                "model" => json!({"who": "model", "blocks": [{"source": "Hi\n\n", "plain": "Hi", "kind": "prose", "drawing": {"is": "source"}}]}),
                "verb" => json!({"who": "verb", "verb": "search", "outcome": {"is": "remembered", "receipt": {"state": "standing", "fact": 3, "text": "calls after ten"}}}),
                "act" => json!({"who": "act", "references": ["todo:life/renewcard"]}),
                _ => json!({"who": "model", "blocks": [], "gone": {"why": "asked", "by": "ada"}}),
            };
            for (k, v) in extra.as_object().cloned().unwrap_or_default() {
                t.insert(k, v);
            }
            Value::Object(t)
        })
}

pub(crate) fn outcome() -> impl Strategy<Value = Answer> {
    prop::sample::select(vec![
        Answer::Done {
            body: Text::printed(
                &json!({"type": "Answered", "answer": {"type": "Taken"}, "held": true}),
            ),
        },
        Answer::Done {
            body: Text::printed(
                &json!({"type": "Answered", "answer": {"type": "Refused", "e": "the box refused this topic"}, "held": false}),
            ),
        },
        Answer::Done {
            body: Text::printed(
                &json!({"type": "Answered", "answer": {"type": "Lost", "e": "offline"}, "held": true}),
            ),
        },
        Answer::Done {
            body: Text::printed(&json!({"type": "Already"})),
        },
        Answer::Unreached,
    ])
}

/// A one-line PDF as a pick gives it, and the name the box would keep it under.
const PICKED: &str = "JVBERi0xLjQK";
pub(crate) const PICKED_ID: &str =
    "e5c62df5dab5c87b6a015ef3d43597074d1eec433b15f51aec63b8582d0e4ab4";

pub(crate) fn picked_id() -> suzatary_held::attachment::AttachmentId {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(PICKED)
        .expect("a pick reads");
    suzatary_held::attachment::AttachmentId::of(&bytes)
}

pub(crate) fn composer_ev() -> impl Strategy<Value = composer::Ev> {
    prop_oneof![
        prop::sample::select(vec!["", "hello", "  "])
            .prop_map(|t| composer::Ev::Typed(t.to_owned())),
        Just(composer::Ev::Picked(vec![viewtree::Picked {
            media: "application/pdf".to_owned(),
            base64: PICKED.to_owned(),
            name: "w2.pdf".to_owned()
        }])),
        Just(composer::Ev::Detached("todo:life/renewcard".to_owned())),
        Just(composer::Ev::Unfiled("a1".to_owned())),
        Just(composer::Ev::KeepPrivate(PICKED_ID.to_owned())),
        Just(composer::Ev::Drop(PICKED_ID.to_owned())),
        Just(composer::Ev::KeepMine),
        Just(composer::Ev::Take(
            suzatary_pages::question::Question::default()
        )),
        Just(composer::Ev::Cancel),
        Just(composer::Ev::Send),
        Just(composer::Ev::Stop),
        Just(composer::Ev::Up),
    ]
}

/// A recorded input as the host hands it over (`web/src/painter/deliver.ts`): an answer's body
/// as text beside the rest, anything else whole.
pub(crate) enum Delivered {
    Whole(Value),
    Reply(Value, Vec<u8>),
}

pub(crate) fn delivered(input: &Value) -> Delivered {
    match (&input["type"], &input["reading"]["v"], &input["answer"]) {
        (t, v, _) if t == "Held" && v["type"] == "Done" => Delivered::Reply(
            json!({"type": "Held", "ask": input["ask"], "whose": input["whose"], "behind": input["behind"], "at": input["at"]}),
            v["body"].to_string().into_bytes(),
        ),
        (t, _, a) if t == "Answered" && a["type"] == "Done" => Delivered::Reply(
            json!({"type": "Answered", "ask": input["ask"]}),
            a["body"].to_string().into_bytes(),
        ),
        _ => Delivered::Whole(input.clone()),
    }
}

/// A page's laws over one run of `msgs` (`viewtree::dom::page_laws`), and two more: the frames it
/// waits for, answered, end; and once nothing is owed, the context the host pushes, heard twice,
/// moves no source, patch or effect the second time. A source that held a counter or the clock
/// would differ at every step and restart its listener each time.
pub(crate) fn page_laws<P>(flags: impl Fn() -> P::Flags, msgs: &[P::Msg])
where
    P: viewtree::host::Hosted<
            Msg: std::fmt::Debug,
            Slot: std::fmt::Debug,
            Sub: std::fmt::Debug,
            Model: Clone,
        >,
{
    viewtree::dom::page_laws::<P>(&flags, msgs);
    let (mut rt, _) = Runtime::<P>::start(flags());
    for msg in msgs {
        rt.send(msg.clone());
    }
    crate::presses::every_press_answers::<P>(rt.model(), msgs);
    let mut asks = viewtree::Asks::default();
    for _ in 0..100_000 {
        let Some(slot) = rt
            .active()
            .iter()
            .find_map(|(slot, source)| (printed(source)["type"] == "Frames").then(|| slot.clone()))
        else {
            break;
        };
        let reply = prodrome_json::from_str(
            &json!({"type": "Answered", "ask": asks.subscribe(slot)}).to_string(),
        )
        .expect("a reply reads");
        let msg = P::reply(reply, b"null".to_vec(), |handle| {
            asks.resolve(handle).map(|(slot, _)| slot)
        });
        rt.send(msg.expect("a frame it asked for"));
    }
    assert!(
        rt.active()
            .iter()
            .all(|(_, s)| printed(s)["type"] != "Frames"),
        "a page that is drawn whole still waits for frames"
    );
    let heard = || {
        let context = json!({"type": "Context", "gate": "writes", "reach": {"type": "Writes"},
            "offsets": [], "keys": "Touch", "opens": "Over", "clock": null, "actor": null});
        P::input(
            prodrome_json::from_str(&context.to_string()).expect("a context reads"),
            |_| None,
        )
        .expect("a context asks nothing")
    };
    rt.send(heard());
    let again = rt.send(heard());
    assert!(
        again.subs.is_empty() && again.patches.is_empty() && again.effects.is_empty(),
        "a page with nothing owed took the same context again and moved: {:?}",
        again.subs
    );
}
