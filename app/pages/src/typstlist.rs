//! The open list drawn by a Typst view compiled in the tab; its controls answer as intents
//! from a closed vocabulary, parsed here.

use prosopon::ToastKind;
use std::str::FromStr;

use prodrome_json::FromJson;
use serde::Serialize;
use suzatary_base::reference::Reference;
use ts_rs::TS;
use viewtree::{Node, Program, view};

use crate::chrome::{self, Chrome, Masthead, Shape, Width};
use crate::held::{Folded, Unsents};
use crate::needsyou::{PageKind, Route};
use crate::pile::Taps;
use crate::places::Place;
use crate::runtime::{self, Context, Effect, Gate, Input, Listening, Local, Opens};
use crate::todoparts::{Acting, Asked, Verb, applicable, headline, offered, press, preview};
use crate::todos::{Filter, Worth};
use crate::zone::ms;
use prosopon::{Slot, read, watch};
use suzatary_base::escape::{Escaped, unescape_markup};
use suzatary_todo::wire::todo::{Entry, Fulfillment};
use viewtree::kit::Reading;

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "TypstFlags")]
pub struct Flags {
    pub context: Context,
    pub chain: String,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Fold,
    /// Where the app is: the todo the view has open.
    Route,
    Unsent,
}

viewtree::kinded!(Hold: Fold, Route, Unsent);

pub type Ask = Asked;

/// What a control in the view may ask: a verb, one space, a todo's reference.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Intent {
    Open(String),
    Act(Verb, String),
}

impl Intent {
    fn of(words: &str, chain: &str) -> Option<Intent> {
        let (verb, reference) = words.split_once(' ')?;
        let Ok(Reference::Todo(t)) = Reference::from_str(reference) else {
            return None;
        };
        if t.chain.to_string() != chain {
            return None;
        }
        let id = t.id.as_str().to_owned();
        match verb {
            "open" => Some(Intent::Open(id)),
            word => Verb::of_word(word).map(|v| Intent::Act(v, id)),
        }
    }
}

/// What the view reads, printed into its compile: today's open rows, most urgent first, and the
/// todo open in place. A field keeps its name for life; a change of meaning is a new name.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(rename = "TypstState")]
pub(crate) struct State {
    #[ts(type = "\"suzatary.view/1\"")]
    schema: &'static str,
    at: String,
    chain: String,
    rows: Vec<Row>,
    open: Opened,
}

/// A text the view prints verbatim, or a trusted actor's confirmed markup it evaluates: markup
/// only where the box rendered it, so an untrusted or unrendered text cannot become one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "TypstText")]
pub(crate) enum Text {
    Prose { text: String },
    Markup { source: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(rename = "TypstRow")]
pub(crate) struct Row {
    #[serde(rename = "ref")]
    #[ts(rename = "ref")]
    reference: String,
    title: Text,
    /// The groups the todo is a member of, in id order.
    groups: Vec<String>,
    /// The price the list shows (`needs::Needs`), none for `∅` or a value that does not link.
    value: Option<f64>,
    unconfirmed: bool,
    acts: Vec<Act>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(rename = "TypstAct")]
pub(crate) struct Act {
    verb: &'static str,
    label: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "TypstOpened")]
pub(crate) enum Opened {
    None,
    Todo {
        row: Box<Row>,
        created: String,
        detail: Text,
        why: Vec<Text>,
    },
}

/// Escaped prose reads back into the prose it was; a person's markup is markup only where the
/// box rendered it, kept byte for byte, since collapsing its whitespace could change it.
fn text(markup: &str, rendered: Option<(&str, &str)>) -> Text {
    match (unescape_markup(&Escaped::from_chain(markup)).ok(), rendered) {
        (None, Some(_)) => Text::Markup {
            source: markup.to_owned(),
        },
        (prose, _) => Text::Prose {
            text: preview(prose.as_deref().unwrap_or(markup)),
        },
    }
}

fn row(chain: &str, gate: Gate, f: &Folded, e: &Entry) -> Row {
    let needs = f.needs(chain);
    let a = e.authored.as_ref();
    let body = a.map_or("", |a| a.body.as_str());
    Row {
        reference: format!("todo:{chain}/{}", e.todo),
        title: if preview(body).is_empty() {
            Text::Prose {
                text: e.todo.clone(),
            }
        } else {
            text(body, a.and_then(|a| a.rich.body.drawn()))
        },
        groups: f.groups().holding(&e.todo).map(str::to_owned).collect(),
        value: match (needs.listed(&e.todo), &e.value) {
            (Some(listed), _) => listed.price(),
            (None, Some(Fulfillment::Number(v))) => Some(*v),
            (None, Some(Fulfillment::Absent(_)) | None) => None,
        },
        unconfirmed: e.unconfirmed,
        acts: offered(e, gate)
            .into_iter()
            .map(|v| Act {
                verb: v.word(),
                label: v.label(),
            })
            .collect(),
    }
}

/// The rows the list shows by default (`todos::Filter`), ordered as the list page orders its
/// lines (`todos::Worth`, at the shown price), ties by reference so a redraw never shuffles.
#[must_use]
pub(crate) fn shown<'a>(f: &'a Folded, chain: &str, taps: &Taps) -> Vec<&'a Entry> {
    let needs = f.needs(chain);
    let worth = |e: &Entry| {
        needs
            .listed(&e.todo)
            .map_or_else(|| Worth::of(e), |listed| Worth::Listed(listed.clone()))
    };
    let filter = Filter::default();
    let now = ms(&f.at).unwrap_or_default();
    let mut rows: Vec<&Entry> = f
        .entries
        .iter()
        .filter(|e| filter.takes(e, now) && taps.piled(&e.todo).is_none())
        .collect();
    rows.sort_by(|a, b| {
        worth(a)
            .by_urgency(&worth(b))
            .then_with(|| a.todo.cmp(&b.todo))
    });
    rows
}

#[must_use]
pub(crate) fn state(f: &Folded, chain: &str, open: &str, gate: Gate, taps: &Taps) -> State {
    let opened = f.entry(open).map_or(Opened::None, |e| {
        let a = e.authored.as_ref();
        Opened::Todo {
            row: Box::new(row(chain, gate, f, e)),
            created: a.map(|a| a.created.clone()).unwrap_or_default(),
            detail: text(
                a.map_or("", |a| a.detail.as_str()),
                a.and_then(|a| a.rich.detail.drawn()),
            ),
            why: a
                .map(|a| a.rationale.as_slice())
                .unwrap_or_default()
                .iter()
                .map(|l| {
                    preview(&unescape_markup(&Escaped::from_chain(l)).unwrap_or_else(|_| l.clone()))
                })
                .filter(|l| !l.is_empty())
                .map(|text| Text::Prose { text })
                .collect(),
        }
    });
    State {
        schema: "suzatary.view/1",
        at: f.at.clone(),
        chain: chain.to_owned(),
        rows: shown(f, chain, taps)
            .into_iter()
            .map(|e| row(chain, gate, f, e))
            .collect(),
        open: opened,
    }
}

#[derive(Debug, Clone)]
pub struct Model {
    context: Context,
    chain: String,
    fold: Option<Folded>,
    taps: Taps,
    unsent: Unsents,
    open: String,
}

impl Model {
    fn read_taps(&mut self) {
        self.taps.read(self.fold.as_ref(), &self.unsent);
    }

    fn at_ms(&self) -> i64 {
        self.fold
            .as_ref()
            .and_then(|f| ms(&f.at))
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input<Hold, Ask>>),
    /// A control of the view, by its intent's words.
    Intent(String),
}

#[derive(Debug)]
pub enum Typst {}

type Fx = Effect<Ask>;

impl Program for Typst {
    type Model = Model;
    type Msg = Msg;
    type Effect = Fx;
    type Flags = Flags;
    type Slot = Slot<Hold, Ask>;
    type Sub = runtime::Sub;

    fn init(f: Flags) -> (Model, Vec<Fx>) {
        let m = Model {
            context: f.context,
            chain: f.chain,
            fold: None,
            taps: Taps::default(),
            unsent: Unsents::default(),
            open: String::new(),
        };
        (m, Vec::new())
    }

    crate::runtime::holds_input!();

    fn subscriptions(_: &Model) -> Listening<Hold, Ask> {
        [
            watch(Hold::Fold, Local::Fold),
            watch(Hold::Route, Local::Route),
            watch(Hold::Unsent, Local::Unsent),
        ]
        .into_iter()
        .collect()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Fx> {
        match msg {
            Msg::Host(input) => match *input {
                Input::Context(c) => m.context = c,
                Input::Held {
                    ask: Hold::Fold,
                    reading,
                    ..
                } => {
                    if let Reading::Val { v } = read::<Option<Folded>>(reading) {
                        m.fold = v;
                        m.read_taps();
                    }
                }
                Input::Held {
                    ask: Hold::Unsent,
                    reading,
                    ..
                } => {
                    if let Reading::Val { v } = read::<Unsents>(reading) {
                        m.unsent = v;
                        m.read_taps();
                    }
                }
                Input::Held {
                    ask: Hold::Route,
                    reading,
                    ..
                } => {
                    // A todo open beside the list, as a tile of its own, is not open in it.
                    if let Reading::Val { v } = read::<Route>(reading) {
                        m.open = if v.page == PageKind::Typst {
                            v.selected
                        } else {
                            String::new()
                        };
                    }
                }
                Input::Answered { ask, answer } => {
                    let at = m.at_ms();
                    m.taps.heard(&ask, &answer, at, &m.unsent);
                    return ask.answered(&m.chain, answer, |asked| asked);
                }
                Input::Moved { .. } | Input::Kept { .. } => {}
                Input::Changed { ask, .. }
                | Input::Heard { ask, .. }
                | Input::Opened { ask }
                | Input::Lost { ask } => match ask {},
            },
            Msg::Intent(words) => match Intent::of(&words, &m.chain) {
                // Where a page opened from the list stands beside it, the todo opens as its own
                // tile; else it opens in its row.
                Some(Intent::Open(id)) => {
                    let href = match m.context.opens {
                        Opens::Beside => Place::Todo(&id).href(),
                        Opens::Over => Place::Typst(&id).href(),
                    };
                    return vec![Effect::Go { href }];
                }
                Some(Intent::Act(verb, id)) => {
                    return match m.fold.as_ref().and_then(|f| f.entry(&id)) {
                        Some(e) => {
                            let effects = press(&m.chain, e, m.context.gate, verb, |asked| asked);
                            let applies =
                                m.context.gate == Gate::Writes && applicable(e).contains(&verb);
                            if applies {
                                let (at, title) = (m.at_ms(), headline(e));
                                m.taps.take(&id, Acting::Verb(verb), &title, at, &m.unsent);
                            }
                            effects
                        }
                        None => vec![Effect::Toast {
                            words: format!("{id} is not on this list"),
                            kind: ToastKind::Error,
                        }],
                    };
                }
                None => {}
            },
        }
        Vec::new()
    }

    fn view(m: &Model) -> Node<Msg> {
        let c = Chrome {
            class: "typstpane",
            width: Width::Wide,
            title: "Todos, drawn by Typst".to_owned(),
            masthead: Masthead::Page,
            back: None,
            legend: None,
            now: Vec::new(),
            shape: Shape::Rows,
        };
        let status = match &m.fold {
            Some(_) => chrome::Status::Quiet,
            None => chrome::Status::Waiting,
        };
        let state = m.fold.as_ref().map(|f| crate::part::Part::TypstView {
            state: state(f, &m.chain, &m.open, m.context.gate, &m.taps),
        });
        let body = state
            .map(|s| view! { Div "typstview" @intent((), |(), words| Msg::Intent(words)) [crate::part::part(&m.chain, &s)] })
            .into_iter()
            .collect();
        chrome::page(c, status, body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::needs::Listed;
    use proptest::prelude::*;
    use serde_json::{Value, json};
    use suzatary_api::wire::Priced;

    fn entry() -> impl Strategy<Value = Value> {
        (
            0u8..12,
            prop::sample::select(vec![
                json!(0.3),
                json!(0.31),
                json!(0.6),
                json!(1.0),
                json!("absent"),
                Value::Null,
            ]),
            prop::sample::select(vec!["open", "completed", "cancelled"]),
        )
            .prop_map(|(n, value, state)| {
                let unlinked = if value.is_null() { "Ref(\"ghost\") names no known todo" } else { "" };
                json!({"todo": format!("t{n}"), "state": state, "states": [state], "at": "", "claimed": "",
                    "value": value, "unlinked": unlinked, "moves": [], "recurring": false, "noted": [], "unconfirmed": false, "conflicts": {},
                    "authored": null, "candidates": [], "stream": []})
            })
    }

    /// A row with a record whose body is plain words, a person's markup, escaped prose or
    /// hostile text, rendered by the box or not.
    fn authored() -> impl Strategy<Value = Value> {
        (
            0u8..6,
            prop::sample::select(vec![
                "File the *permit*",
                "\\#strong\\[x\\] \\<script\\>",
                "#strong[x] <script>alert(1)</script> #link(\"javascript:alert(1)\")[go]",
                "plain words",
                "  spaced   out ",
                "",
            ]),
            any::<bool>(),
            prop::sample::select(vec!["open", "completed"]),
            (any::<bool>(), any::<bool>()),
        )
            .prop_map(|(n, body, rendered, state, (recurring, unconfirmed))| {
                let source = json!({"kind": "source"});
                let drawn = json!({"kind": "drawn", "name": "k", "html": "<p>r</p>"});
                let rich = json!({"body": if rendered { &drawn } else { &source },
                    "detail": source, "rationale": source, "waiting_on": source});
                json!({"todo": format!("t{n}"), "state": state, "states": [state], "at": "", "claimed": "",
                    "value": 0.5, "unlinked": "", "moves": [], "recurring": recurring, "noted": [], "unconfirmed": unconfirmed, "conflicts": {},
                    "authored": {"rich": rich, "block": {"kind": "todo", "name": "todo"}, "created": "2026-10-01",
                        "body": body, "text": body, "detail": "", "waiting_on": "",
                        "rationale": [], "spec": null, "actor": "ada", "at": "", "source": null, "subtodos": []},
                    "candidates": [], "stream": []})
            })
    }

    /// An open todo `id` at fulfillment `value`, waiting on `waiting_on`.
    fn open_entry(id: &str, value: f64, waiting_on: &str) -> Value {
        json!({"todo": id, "state": "open", "states": ["open"], "at": "", "claimed": "",
            "value": value, "unlinked": "", "moves": [], "recurring": false, "noted": [], "unconfirmed": false, "conflicts": {},
            "authored": {"rich": {"body": {"kind": "source"}, "detail": {"kind": "source"}, "rationale": {"kind": "source"}, "waiting_on": {"kind": "source"}},
                "block": {"kind": "todo", "name": "todo"}, "created": "2026-10-01", "body": id, "text": id,
                "detail": "", "waiting_on": waiting_on, "rationale": [],
                "spec": null, "actor": "ada", "at": "", "source": null, "subtodos": []},
            "candidates": [], "stream": []})
    }

    fn fold(entries: &[Value]) -> Folded {
        serde_json::from_value(json!({"entries": entries, "at": "2026-09-04T12:00:00"}))
            .expect("a fold reads")
    }

    proptest! {
        /// Law (the Typst list's order rests on it): the order is the list page's urgency, then the
        /// reference, a total order, so the rows are one sequence whatever order the fold holds.
        #[test]
        fn the_rows_are_in_the_list_pages_order_whatever_the_folds(
            entries in proptest::collection::vec(entry(), 0..10).prop_shuffle(),
        ) {
            let f = fold(&entries);
            let mut reversed = entries;
            reversed.reverse();
            let g = fold(&reversed);
            prop_assert_eq!(shown_ids(&f), shown_ids(&g));
            for w in shown(&f, "life", &Taps::default()).windows(2) {
                let (a, b) = (Worth::of(w[0]), Worth::of(w[1]));
                prop_assert_ne!(a.by_urgency(&b), std::cmp::Ordering::Greater);
                if a.by_urgency(&b) == std::cmp::Ordering::Equal {
                    prop_assert!(w[0].todo <= w[1].todo);
                }
            }
        }

        /// Law (the closed world rests on it): a title is markup only where the box rendered it and
        /// it is not escaped prose, kept byte for byte; and nothing completes for a reader.
        #[test]
        fn a_title_is_markup_only_where_the_box_rendered_it(
            entries in proptest::collection::vec(authored(), 1..8),
            writes: bool,
        ) {
            let named = entries.into_iter().enumerate().map(|(i, mut e)| {
                e["todo"] = json!(format!("t{i}"));
                e
            });
            let f = fold(&named.collect::<Vec<_>>());
            let open = f.entries.first().map(|e| e.todo.clone()).unwrap_or_default();
            let gate = if writes { Gate::Writes } else { Gate::Reads };
            let s = state(&f, "life", &open, gate, &Taps::default());
            for r in &s.rows {
                let e = f.entries.iter().find(|e| format!("todo:life/{}", e.todo) == r.reference).expect("a row is a fold's");
                let a = e.authored.as_ref().expect("every generated row has a record");
                match &r.title {
                    Text::Markup { source } => {
                        prop_assert_eq!(source, &a.body);
                        prop_assert!(a.rich.body.drawn().is_some());
                        prop_assert!(unescape_markup(&Escaped::from_chain(&a.body)).is_err());
                    }
                    Text::Prose { .. } => {}
                }
                let words: Vec<_> = offered(e, gate).into_iter().map(|v| (v.word(), v.label())).collect();
                let drawn: Vec<_> = r.acts.iter().map(|a| (a.verb, a.label)).collect();
                prop_assert_eq!(drawn, words);
                prop_assert!(writes || r.acts.is_empty());
                for v in offered(e, gate) {
                    prop_assert_eq!(Verb::of_word(v.word()), Some(v));
                }
            }
            if let Opened::Todo { row, .. } = &s.open {
                prop_assert!(writes || row.acts.is_empty());
            }
        }

        /// Law: the filter is idempotent: the rows it keeps of what it kept are the same rows.
        #[test]
        fn the_filter_keeps_what_it_kept(entries in proptest::collection::vec(entry(), 0..10)) {
            let f = fold(&entries);
            let kept: Vec<Value> = shown(&f, "life", &Taps::default())
                .iter()
                .map(|e| serde_json::to_value(e).expect("an entry prints"))
                .collect();
            let again = fold(&kept);
            prop_assert_eq!(shown_ids(&again), shown_ids(&f));
        }
    }

    /// The six-todo fixture the box folded (`app/api/tests/web/fold.json`): the list shows the open
    /// todos in the box's own answer.
    #[test]
    fn the_fixture_fold_is_shown_in_the_boxs_order() {
        #[derive(serde::Deserialize)]
        struct Answer {
            open_ascending: Vec<String>,
            count: usize,
        }
        let read = |file: &str| {
            std::fs::read_to_string(format!(
                "{}/../api/tests/web/{file}",
                env!("CARGO_MANIFEST_DIR")
            ))
            .expect("the vector is in the tree")
        };
        let folded: Folded =
            serde_json::from_str(&read("fold.json")).expect("the fold vector reads");
        let want: Answer =
            serde_json::from_str(&read("fold.answer.json")).expect("its answer reads");
        assert_eq!(shown_ids(&folded), want.open_ascending);
        assert_eq!(shown(&folded, "life", &Taps::default()).len(), want.count);
    }

    /// The order a raised todo is listed in: at the price of the todo that waits on it, then by
    /// reference, as `todos open` orders it; a wait into another chain moves nothing.
    #[test]
    fn a_todo_is_listed_at_the_price_of_the_todo_that_waits_on_it() {
        let todo = open_entry;
        let table = [
            ("mid", 0.5, ""),
            ("need", 0.9, ""),
            ("urgent", 0.1, "todo:life/need"),
            ("elsewhere", 0.8, ""),
            ("other", 0.05, "todo:upkeep/elsewhere"),
        ];
        let entries: Vec<Value> = table
            .iter()
            .map(|(id, price, waits)| todo(id, *price, waits))
            .collect();
        let prices = table
            .iter()
            .map(|(id, price, _)| Priced {
                todo: (*id).to_owned(),
                price: suzatary_api::wire::Price::Open { price: *price },
                moves: vec!["calm".to_owned()],
            })
            .collect();
        let f = fold(&entries).priced(prices);
        assert_eq!(
            shown_ids(&f),
            ["other", "need", "urgent", "mid", "elsewhere"]
        );
        assert_eq!(
            f.needs("life").listed("need"),
            Some(&Listed::Raised {
                price: 0.1,
                by: "urgent".to_owned()
            })
        );
    }

    /// A table of prices, as a store of objectives gives them: the list is ordered by the exact
    /// price, as `todos open` orders it, which puts `s1` before `e1` and `s2` (98.01%) before `e3`
    /// (98.20%), and not by the own fulfillment, which puts `e1` first. `n` moves no situation, so
    /// it stands last, whatever its own fulfillment.
    #[test]
    fn a_store_with_objectives_is_listed_by_price_and_not_by_its_own_fulfillment() {
        let table = [
            ("s1", 0.4, 0.7210, "safety"),
            ("e1", 0.3, 0.7500, "ease"),
            ("e2", 0.6, 0.9045, "ease"),
            ("s2", 0.9, 0.9801, "safety"),
            ("e3", 0.9, 0.9820, "ease"),
            ("s3", 0.95, 0.9909, "safety"),
        ];
        let entries: Vec<Value> = table
            .iter()
            .map(|(id, own, ..)| open_entry(id, *own, ""))
            .chain([open_entry("n", 0.1, "")])
            .collect();
        let prices: Vec<Priced> = table
            .iter()
            .map(|(todo, _, price, group)| Priced {
                todo: (*todo).to_owned(),
                price: suzatary_api::wire::Price::Open { price: *price },
                moves: vec![(*group).to_owned()],
            })
            .collect();
        let unpriced = fold(&entries);
        assert_eq!(
            shown_ids(&unpriced),
            ["n", "e1", "s1", "e2", "e3", "s2", "s3"]
        );
        let by_objectives = unpriced.priced(prices);
        assert_eq!(
            shown_ids(&by_objectives),
            ["s1", "e1", "e2", "s2", "e3", "s3", "n"]
        );
    }

    fn shown_ids(f: &Folded) -> Vec<&str> {
        shown(f, "life", &Taps::default())
            .iter()
            .map(|e| e.todo.as_str())
            .collect()
    }
}
