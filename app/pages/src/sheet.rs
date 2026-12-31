// The one sheet over the pages, the palette or the shortcuts: a `components::Sheet` in the app's one stack of sheets
// (`layers.rs`), let go by a press on its header, which Escape and a tap beside it make through the stack.

use std::collections::BTreeSet;

use crate::layers::Sheeted;
use components::layers::Opener;
use components::sheet::Sheet as Panel;
use components::stack::Named as _;
use components::{Edge, Fold, Inset};
use prodrome_json::FromJson;
use suzatary_topics::wire::topics::ConversationsPayload;
use ts_rs::TS;
use viewtree::Attr::{Data, Tabindex};
use viewtree::kit::Reading;
use viewtree::node::slot;
use viewtree::{Node, Program, view};

use crate::chrome::told;
use crate::keys;
use crate::palette::{self, Find, Stage, Then};
use crate::route::Route;
use crate::runtime::{AppEffect, Effect, KeyKind, Listening, Local, Sub};
use prosopon::{Never, Slot, read, watch};

#[derive(Debug, Clone, FromJson, TS)]
#[serde(tag = "type")]
#[ts(rename = "SheetFlags")]
pub enum Flags {
    Find { keys: BTreeSet<KeyKind> },
    Keys,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hold {
    Todos,
    Talks,
    Inset,
}

viewtree::kinded!(Hold: Todos, Talks, Inset);

type Ask = palette::Ask;

type Input = crate::runtime::Input<Hold, Ask>;

#[derive(Debug, Clone)]
pub struct Model {
    inset: Inset,
    page: Page,
}

#[derive(Debug, Clone)]
enum Page {
    Find(Find),
    Keys,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input>),
    Find(palette::Ev),
    /// The press on the sheet's header, which Escape and a tap beside the sheet make too.
    Close,
}

#[derive(Debug)]
pub enum Sheet {}

const BOX: &str = "sheet";

impl Program for Sheet {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect<Ask>;
    type Flags = Flags;
    type Slot = Slot<Hold, Ask, Never>;
    type Sub = Sub;

    fn init(f: Flags) -> (Model, Vec<Self::Effect>) {
        let (page, effects) = match f {
            Flags::Find { keys } => (
                Page::Find(Find::open(&keys)),
                vec![
                    Effect::Focus {
                        field: palette::FIELD.to_owned(),
                    },
                    Effect::Timer {
                        ask: Ask::Opened,
                        after: 0,
                    },
                ],
            ),
            Flags::Keys => (Page::Keys, vec![focus_box()]),
        };
        (
            Model {
                inset: Inset::NONE,
                page,
            },
            effects,
        )
    }

    crate::runtime::holds_input!();

    fn subscriptions(m: &Model) -> Listening<Hold, Ask> {
        let inset = watch(Hold::Inset, Local::Inset);
        match &m.page {
            Page::Find(f) if f.stage() == Stage::Reading => [
                watch(Hold::Todos, Local::Fold),
                watch(Hold::Talks, Local::Conversations),
                inset,
            ]
            .into_iter()
            .collect(),
            Page::Find(_) | Page::Keys => [inset].into_iter().collect(),
        }
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Self::Effect> {
        match msg {
            Msg::Host(input) => hosted(m, *input),
            Msg::Close => vec![Effect::Other(AppEffect::Shut)],
            Msg::Find(ev) => found(&mut m.page, ev),
        }
    }

    fn view(m: &Model) -> Node<Msg> {
        match &m.page {
            Page::Find(f) => frame(m.inset, "Command palette", f.view().map(Msg::Find)),
            Page::Keys => frame(m.inset, "Keyboard shortcuts", shortcuts()),
        }
    }
}

fn focus_box() -> Effect<Ask> {
    Effect::Focus {
        field: BOX.to_owned(),
    }
}

/// What the host told the sheet.
fn hosted(m: &mut Model, input: Input) -> Vec<Effect<Ask>> {
    match (&mut m.page, input) {
        (
            _,
            Input::Held {
                ask: Hold::Inset,
                reading,
                ..
            },
        ) => {
            if let Reading::Val { v } = read::<f64>(reading) {
                m.inset = Inset::clamped(v);
            }
            Vec::new()
        }
        (
            Page::Find(f),
            Input::Held {
                ask: Hold::Todos,
                reading,
                ..
            },
        ) => {
            f.todos(reading);
            Vec::new()
        }
        (
            Page::Find(f),
            Input::Held {
                ask: Hold::Talks,
                reading,
                ..
            },
        ) => {
            f.talks(read::<ConversationsPayload>(reading));
            Vec::new()
        }
        (
            Page::Find(f),
            Input::Answered {
                ask: Ask::Opened, ..
            },
        ) => {
            f.read();
            Vec::new()
        }
        (
            Page::Find(f),
            Input::Answered {
                ask: Ask::Rested(q),
                ..
            },
        ) => f.rested(q),
        (
            Page::Find(f),
            Input::Answered {
                ask: Ask::Mail(q),
                answer,
            },
        ) => {
            f.found(&q, answer);
            Vec::new()
        }
        // What the palette asked for, which came after the shortcuts took its place.
        (Page::Keys, Input::Held { .. } | Input::Answered { .. })
        | (_, Input::Context(_) | Input::Moved { .. } | Input::Kept { .. }) => Vec::new(),
    }
}

fn found(m: &mut Page, ev: palette::Ev) -> Vec<Effect<Ask>> {
    let Page::Find(f) = m else {
        return Vec::new();
    };
    let then = match ev {
        palette::Ev::Typed(words) => return f.typed(words),
        palette::Ev::Move(by) => {
            f.move_by(by);
            return Vec::new();
        }
        palette::Ev::Enter => f.chosen(),
        palette::Ev::Chose(at) => f.choose(at),
    };
    match then {
        Some(Then::Go(route)) => go(&route),
        Some(Then::Press(key)) => vec![Effect::Other(AppEffect::Press { key })],
        Some(Then::Keys) => {
            *m = Page::Keys;
            vec![focus_box()]
        }
        None => Vec::new(),
    }
}

fn go(route: &Route) -> Vec<Effect<Ask>> {
    vec![
        Effect::Go { href: route.href() },
        Effect::Other(AppEffect::Shut),
    ]
}

/// The sheet's frame: a `components::Sheet` of the app's stack, named `Find` there.
fn frame(inset: Inset, label: &str, body: Node<Msg>) -> Node<Msg> {
    let panel = Panel::new(
        Sheeted::Find.id(),
        label,
        Fold::Open,
        "sheetbody",
        Edge::Foot(inset),
        Opener::Page,
    );
    view! { Div {Data("field") => BOX, Tabindex => "-1"} [slot(panel.drawn(Msg::Close, || body))] }
}

fn shortcuts() -> Node<Msg> {
    let rows: Vec<Node<Msg>> = keys::shortcuts()
        .into_iter()
        .flat_map(|r| {
            [
                view! { Dt [r.keys.split(" / ").map(|k| view! { Code [k] }).collect::<Vec<_>>()] },
                view! { Dd [r.what.as_str()] },
            ]
        })
        .collect();
    view! { Div "shortcuts" [
        view! { Dl "shortcutlist" [rows] },
        told("", "Keys are ignored while a field has the keyboard — except Escape, which leaves it."),
    ] }
}

#[cfg(test)]
mod tests {
    //! The palette over runs of what a person and the host do to it: keys, answers that come
    //! late, readings that move.

    use proptest::prelude::*;
    use serde_json::{Value, json};
    use viewtree::Runtime;
    use viewtree::dom::{Seen, fresh, page_laws};
    use viewtree::kit::Reading;

    use super::{Ask, Flags, Hold, Input, Msg, Sheet};
    use crate::palette::Ev;
    use crate::runtime::{AppEffect, Effect, KeyKind};
    use viewtree::{Answer, Text};

    /// The text of every node of `seen`, in order.
    fn text_of(seen: &[Seen]) -> String {
        seen.iter()
            .map(|node| match node {
                Seen::Element { kids, .. } => text_of(kids),
                Seen::Text(text) => text.clone(),
                Seen::Foreign { .. } | Seen::Block { .. } => String::new(),
            })
            .collect()
    }

    /// The words a script types: short ones, so one run types the same words twice and an answer
    /// comes late for words typed before.
    const WORDS: [&str; 5] = ["", "a", "ab", "do", "do a"];

    #[derive(Debug, Clone)]
    enum Do {
        Type(&'static str),
        /// The first frame is out.
        Opened,
        /// The typing of these words rested.
        Rest(&'static str),
        /// The box answered the mail asked for these words, with one message about them.
        Mail(&'static str, bool),
        Todos(bool),
        Talks,
        Move(i8),
        Enter,
        Chose(usize),
        Click,
    }

    fn script() -> impl Strategy<Value = Vec<Do>> {
        let words = || prop::sample::select(WORDS.to_vec());
        proptest::collection::vec(
            prop_oneof![
                3 => words().prop_map(Do::Type),
                1 => Just(Do::Opened),
                3 => words().prop_map(Do::Rest),
                3 => (words(), any::<bool>()).prop_map(|(w, ok)| Do::Mail(w, ok)),
                1 => any::<bool>().prop_map(Do::Todos),
                1 => Just(Do::Talks),
                2 => prop::sample::select(vec![-1i8, 1]).prop_map(Do::Move),
                1 => Just(Do::Enter),
                1 => (0usize..8).prop_map(Do::Chose),
                1 => Just(Do::Click),
            ],
            0..24,
        )
    }

    fn done(body: &Value) -> Answer {
        Answer::Done {
            body: Text::printed(body),
        }
    }

    fn host(input: Input) -> Msg {
        Msg::Host(Box::new(input))
    }

    fn msg(act: &Do) -> Msg {
        let read = |ask, body: Value| {
            host(Input::Held {
                whose: viewtree::Whose::Outside,
                at: None,
                ask,
                reading: Reading::Val { v: done(&body) },
                behind: None,
            })
        };
        match act {
            Do::Type(w) => Msg::Find(Ev::Typed((*w).to_owned())),
            Do::Opened => host(Input::Answered {
                ask: Ask::Opened,
                answer: done(&json!(1)),
            }),
            Do::Rest(w) => host(Input::Answered {
                ask: Ask::Rested((*w).to_owned()),
                answer: done(&json!(1)),
            }),
            Do::Mail(w, true) => host(Input::Answered {
                ask: Ask::Mail((*w).to_owned()),
                answer: done(&json!({"q": w, "accounts": [], "messages": [{
                    "hash": "h", "id": "i", "sender": "ada@example.test", "subject": format!("hit-{w}"),
                    "date": "", "container": "", "account": "", "disposition": {"kind": "undecided"}, "held": [],
                }]})),
            }),
            Do::Mail(w, false) => host(Input::Answered {
                ask: Ask::Mail((*w).to_owned()),
                answer: Answer::Refused {
                    status: 500,
                    words: "no".to_owned(),
                },
            }),
            Do::Todos(held) => {
                let entry = |id: &str| {
                    json!({"todo": id, "state": "open", "states": ["open"], "at": "", "claimed": "", "value": 0.5,
                        "loop": null, "moves": [], "recurring": false, "noted": [], "unconfirmed": false, "conflicts": {}, "candidates": [], "stream": [],
                        "authored": {"rich": {"body": {"kind": "drawn", "name": "k", "html": "<p>B</p>"}, "detail": {"kind": "source"},
                            "rationale": {"kind": "source"}, "waiting_on": {"kind": "source"}},
                            "block": {"kind": "todo", "name": "todo"}, "created": "2026-08-01", "body": format!("Do {id}"),
                            "text": format!("Do {id}"), "detail": "", "waiting_on": "", "rationale": [],
                            "spec": {"kind": "flat", "value": 0.5}, "actor": "ada", "at": "2026-08-01T09:00:00",
                            "source": null, "subtodos": []}})
                };
                read(
                    Hold::Todos,
                    if *held {
                        json!({"entries": [entry("a"), entry("b")], "at": "2026-09-04T12:00:00"})
                    } else {
                        Value::Null
                    },
                )
            }
            Do::Talks => read(
                Hold::Talks,
                json!({"conversations": [{"id": "talk", "kind": "topic", "opened": "", "turns": 2, "last_at": "2026-10-05T04:00:00",
                    "words": {"held": "read", "title": "Do talk", "last": "hi", "standing": 0, "unplaced": []}}]}),
            ),
            Do::Move(by) => Msg::Find(Ev::Move(*by)),
            Do::Enter => Msg::Find(Ev::Enter),
            Do::Chose(at) => Msg::Find(Ev::Chose(*at)),
            Do::Click => Msg::Close,
        }
    }

    fn flags() -> Flags {
        Flags::Find {
            keys: [KeyKind::Add].into(),
        }
    }

    /// The rows a drawing holds: each label with its hint.
    fn rows(seen: &[Seen], out: &mut Vec<String>) {
        for s in seen {
            if let Seen::Element { attrs, kids, .. } = s {
                if attrs.get("class").is_some_and(|c| c.starts_with("palrow")) {
                    out.push(text_of(kids));
                }
                rows(kids, out);
            }
        }
    }

    fn shown(rt: &Runtime<Sheet>) -> Vec<String> {
        let mut out = Vec::new();
        rows(
            &fresh(&<Sheet as viewtree::Program>::view(rt.model())),
            &mut out,
        );
        out
    }

    proptest! {
        /// Every step of every run is total, a drawing equals a fresh one and the host listens to
        /// what the model names.
        #[test]
        fn the_sheet_is_a_page(acts in script()) {
            let msgs: Vec<Msg> = acts.iter().map(msg).collect();
            page_laws::<Sheet>(flags, &msgs);
        }

        /// A mail row on screen answers the words typed now, and the box is asked only for words
        /// that were typed when the typing rested: an answer that came late, for words since
        /// changed, is dropped.
        #[test]
        fn a_late_answer_never_replaces_a_newer_list(acts in script()) {
            let (mut rt, _) = Runtime::<Sheet>::start(flags());
            let mut typed = "";
            for act in &acts {
                if let Do::Type(w) = act {
                    typed = w;
                }
                let (_, effects) = rt.step(msg(act));
                for e in effects {
                    if let Effect::Get { ask: Ask::Mail(q), .. } = e {
                        prop_assert_eq!(q, typed, "asked for words that are not typed");
                    }
                }
                for row in shown(&rt).iter().filter(|r| r.starts_with("hit-")) {
                    prop_assert!(row.starts_with(&format!("hit-{typed}")), "{row:?} is not for {typed:?}");
                }
            }
        }

        /// The press on the header lets the sheet go from any state a run leaves it in.
        #[test]
        fn the_header_closes_from_any_state(acts in script()) {
            let (mut rt, _) = Runtime::<Sheet>::start(flags());
            for act in &acts {
                rt.step(msg(act));
            }
            let (_, effects) = rt.step(msg(&Do::Click));
            prop_assert_eq!(effects, vec![Effect::Other(AppEffect::Shut)]);
        }

        /// Enter takes a row exactly when one is shown, and a row taken lets the sheet go or
        /// changes it to the shortcuts.
        #[test]
        fn enter_takes_the_chosen_row(acts in script()) {
            let (mut rt, _) = Runtime::<Sheet>::start(flags());
            for act in &acts {
                rt.step(msg(act));
            }
            let rows = shown(&rt).len();
            let (_, effects) = rt.step(msg(&Do::Enter));
            prop_assert_eq!(!effects.is_empty(), rows > 0);
        }
    }
}
