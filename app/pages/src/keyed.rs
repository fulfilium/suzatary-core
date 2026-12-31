//! A page with its keys: the page's own program, the list of what can be done on it, the sheet of
//! keys and the command palette, all read from that one list.

use std::convert::Infallible;
use std::marker::PhantomData;

use components::layers::Opener;
use components::sheet::Sheet as Panel;
use components::stack::Named as _;
use components::{Edge, Fold, Inset, Keyboard, Pressed, Switch};
use prodrome_json::{At, FromJson, Refused};
use serde::Serialize;
use serde_json::json;
use suzatary_topics::wire::topics::ConversationsPayload;
use viewtree::Attr::{Class, Data, Tabindex};
use viewtree::host::Hosted;
use viewtree::kit::Reading;
use viewtree::node::{el, slot};
use viewtree::page;
use viewtree::program::{Program, Sealed};
use viewtree::subs::Subs;
use viewtree::{
    Answerable, Answerer, Frontier, Handle, Kinded, Moment, Node, ReadAt, Source, Tag, view,
};

use crate::keys::{self, Offered};
use crate::layers::Sheeted;
use crate::palette::{self, Find, Row, Stage, Then};
use crate::route::Route;
use crate::runtime::{self, AppEffect, Local, Register};
use prosopon::{Never, read, watch};

/// The device's register of the letters that are keys.
const LETTERS: &str = "keys.letters";

const BOX: &str = "sheet";

/// Each act that can be done now, by its words.
type Acts<M> = Vec<(String, Msg<M>)>;

pub struct Offering<P>(Infallible, PhantomData<P>);

/// What the wrapper itself holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hold {
    Todos,
    Talks,
    Inset,
    Letters,
}

viewtree::kinded!(Hold: Todos, Talks, Inset, Letters);

type Input = runtime::Input<Hold, palette::Ask>;

type Own = prosopon::Slot<Hold, palette::Ask>;

#[derive(Debug, Clone)]
pub struct Model<M> {
    page: M,
    keyboard: Keyboard,
    palette: Option<Find>,
    inset: Inset,
}

#[derive(Debug, Clone)]
pub enum Msg<M> {
    Page(M),
    Keys(Pressed<Msg<M>>),
    /// The palette asked for.
    Commands,
    Go(Route),
    Palette(palette::Ev),
    /// The press on the palette's header, which Escape and a tap beside it make too.
    Shut,
    Host(Box<Input>),
}

#[derive(Debug, Clone)]
pub enum Effect<E> {
    Page(E),
    Own(runtime::Effect<palette::Ask>),
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Told<T> {
    Page(T),
    Own(runtime::Effect<Handle>),
}

impl<T: Answerable> Answerable for Told<T> {
    fn answerer(&self) -> Option<Answerer> {
        match self {
            Told::Page(told) => told.answerer(),
            Told::Own(told) => told.answerer(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot<S> {
    Page(S),
    Own(Own),
}

impl<S: Kinded> Kinded for Slot<S> {
    fn kind(&self) -> &'static str {
        match self {
            Slot::Page(slot) => slot.kind(),
            Slot::Own(slot) => slot.kind(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Sub<S> {
    Page(S),
    Own(runtime::Sub),
}

impl<P: Offered<Msg: 'static> + 'static> Program for Offering<P> {
    type Model = Model<P::Model>;
    type Msg = Msg<P::Msg>;
    type Effect = Effect<P::Effect>;
    type Flags = P::Flags;
    type Slot = Slot<P::Slot>;
    type Sub = Sub<P::Sub>;

    fn init(flags: P::Flags) -> (Self::Model, Vec<Self::Effect>) {
        let (page, effects) = P::init(flags);
        let model = Model {
            page,
            keyboard: Keyboard::default(),
            palette: None,
            inset: Inset::NONE,
        };
        (model, effects.into_iter().map(Effect::Page).collect())
    }

    fn update(m: &mut Self::Model, msg: Self::Msg) -> Vec<Self::Effect> {
        match msg {
            Msg::Page(msg) => P::update(&mut m.page, msg)
                .into_iter()
                .map(Effect::Page)
                .collect(),
            Msg::Keys(pressed) => {
                let letters = m.keyboard.letters();
                let heard = m.keyboard.heard(pressed);
                let now = m.keyboard.letters();
                let mut out = Vec::new();
                if now != letters {
                    out.push(Effect::Own(runtime::Effect::Other(
                        AppEffect::SetRegister {
                            register: Register::Kept {
                                key: LETTERS.to_owned(),
                            },
                            value: json!(now == Switch::On),
                        },
                    )));
                }
                if let Some(msg) = heard {
                    out.extend(Self::update(m, msg));
                }
                out
            }
            Msg::Commands => open(m),
            Msg::Go(route) => go(m, &route),
            Msg::Shut => {
                m.palette = None;
                Vec::new()
            }
            Msg::Palette(ev) => Self::chose(m, ev),
            Msg::Host(input) => hosted(m, *input),
        }
    }

    fn view(m: &Self::Model) -> Node<Self::Msg> {
        let offers = Self::of_page(m).then(keys::everywhere(Msg::Commands, Msg::Go));
        m.keyboard.with_sheet(offers, Msg::Keys, |keys| {
            el(Tag::Div)
                .set(Class, "keyed")
                .child(P::view(&m.page).map(Msg::Page))
                .child(keys.said())
                .child(m.palette.as_ref().map(|find| {
                    let (acts, _) = Self::acts(m);
                    frame(m.inset, find.view(&acts).map(Msg::Palette))
                }))
        })
    }

    fn holds(msg: &Self::Msg) -> Option<Source<Self::Slot>> {
        let of = |source, slot: fn(_) -> Self::Slot| match source {
            Source::Context => Source::Context,
            Source::Slot(s) => Source::Slot(slot(s)),
        };
        match msg {
            Msg::Page(msg) => P::holds(msg).map(|source| of(source, Slot::Page)),
            Msg::Host(input) => input.reading_of().map(|source| match source {
                Source::Context => Source::Context,
                Source::Slot(s) => Source::Slot(Slot::Own(s)),
            }),
            Msg::Keys(_) | Msg::Commands | Msg::Go(_) | Msg::Palette(_) | Msg::Shut => None,
        }
    }

    fn sealed(m: &Self::Model) -> Sealed {
        P::sealed(&m.page)
    }

    fn subscriptions(m: &Self::Model) -> Subs<Self::Slot, Self::Sub> {
        let mut own = vec![watch(
            Hold::Letters,
            Local::Kept {
                key: LETTERS.to_owned(),
            },
        )];
        if let Some(find) = &m.palette {
            own.push(watch(Hold::Inset, Local::Inset));
            match find.stage() {
                Stage::Opening => {}
                Stage::Reading => own.extend([
                    watch(Hold::Todos, Local::Fold),
                    watch(Hold::Talks, Local::Conversations),
                ]),
            }
        }
        let own: runtime::Listening<Hold, palette::Ask> = own.into_iter().collect();
        let own = own.map(Slot::Own, Sub::Own);
        let page = P::subscriptions(&m.page).map(Slot::Page, Sub::Page);
        page.iter()
            .chain(own.iter())
            .map(|(slot, source)| (slot.clone(), source.clone()))
            .collect()
    }
}

impl<P: Offered<Msg: 'static> + 'static> Offering<P> {
    /// What the page in front offers: its own, and the secretary.
    fn of_page(m: &Model<P::Model>) -> components::Offers<Msg<P::Msg>> {
        P::offers(&m.page)
            .map(Msg::Page)
            .then(keys::asking(P::COMPOSER, Msg::Go))
    }

    /// The palette's rows of what can be done on the page, the help among them, and the message
    /// of each that can be done now.
    fn acts(m: &Model<P::Model>) -> (Vec<Row>, Acts<P::Msg>) {
        let mut rows = Vec::new();
        let mut does = Vec::new();
        // The help's row is in no list but the one a sheet is drawn from.
        // The node is not drawn: the rows are read as the sheet would be given them.
        let _ = m.keyboard.with_sheet(Self::of_page(m), Msg::Keys, |keys| {
            for row in keys.rows() {
                let can = row.can.map(|handler| handler.call(Moment(0)));
                let said = can.as_ref().map(|_| ()).map_err(|why| (*why).to_owned());
                if let Ok(msg) = can {
                    does.push((row.words.clone(), msg));
                }
                rows.push(Row::act(&row.words, row.keys, said));
            }
            el(Tag::Div)
        });
        (rows, does)
    }

    fn chose(m: &mut Model<P::Model>, ev: palette::Ev) -> Vec<Effect<P::Effect>> {
        let (acts, does) = Self::acts(m);
        let Some(find) = &mut m.palette else {
            return Vec::new();
        };
        let then = match ev {
            palette::Ev::Typed(words) => {
                return find.typed(words).into_iter().map(Effect::Own).collect();
            }
            palette::Ev::Move(by) => {
                find.move_by(&acts, by);
                None
            }
            palette::Ev::Enter => find.chosen(&acts),
            palette::Ev::Chose(at) => find.choose(&acts, at),
        };
        match then {
            Some(Then::Go(route)) => go(m, &route),
            Some(Then::Do(words)) => {
                m.palette = None;
                match does.into_iter().find(|(w, _)| *w == words) {
                    Some((_, msg)) => Self::update(m, msg),
                    None => Vec::new(),
                }
            }
            None => Vec::new(),
        }
    }
}

/// The palette opens, its field focused, and reads once that frame is out.
fn open<M, E>(m: &mut Model<M>) -> Vec<Effect<E>> {
    if m.palette.is_some() {
        return Vec::new();
    }
    m.palette = Some(Find::open());
    vec![
        Effect::Own(runtime::Effect::Focus {
            field: palette::FIELD.to_owned(),
        }),
        Effect::Own(runtime::Effect::Timer {
            ask: palette::Ask::Opened,
            after: 0,
        }),
    ]
}

fn go<M, E>(m: &mut Model<M>, route: &Route) -> Vec<Effect<E>> {
    m.palette = None;
    vec![Effect::Own(runtime::Effect::Go { href: route.href() })]
}

/// What the host told the wrapper.
fn hosted<M, E>(m: &mut Model<M>, input: Input) -> Vec<Effect<E>> {
    let effects = match input {
        Input::Held { ask, reading, .. } => {
            match (ask, &mut m.palette) {
                (Hold::Letters, _) => {
                    // A register never written reads as no bool, and the letters stay as they are.
                    if let Reading::Val { v } = read::<bool>(reading)
                        && Switch::from(v) != m.keyboard.letters()
                    {
                        m.keyboard = Keyboard::new(v.into());
                    }
                }
                (Hold::Inset, _) => {
                    if let Reading::Val { v } = read::<f64>(reading) {
                        m.inset = Inset::clamped(v);
                    }
                }
                (Hold::Todos, Some(find)) => find.todos(reading),
                (Hold::Talks, Some(find)) => find.talks(read::<ConversationsPayload>(reading)),
                (Hold::Todos | Hold::Talks, None) => {}
            }
            Vec::new()
        }
        Input::Answered { ask, answer } => match &mut m.palette {
            Some(find) => match ask {
                palette::Ask::Opened => {
                    find.read();
                    Vec::new()
                }
                palette::Ask::Rested(q) => find.rested(q),
                palette::Ask::Mail(q) => {
                    find.found(&q, answer);
                    Vec::new()
                }
            },
            None => Vec::new(),
        },
        Input::Context(_) | Input::Moved { .. } | Input::Kept { .. } => Vec::new(),
    };
    effects.into_iter().map(Effect::Own).collect()
}

/// The palette in a `components::Sheet` of the app's stack, named `Find` there.
fn frame<M: Clone + 'static>(inset: Inset, body: Node<Msg<M>>) -> Node<Msg<M>> {
    let panel = Panel::new(
        Sheeted::Find.id(),
        "Command palette",
        Fold::Open,
        "sheetbody",
        Edge::Foot(inset),
        Opener::Page,
    );
    view! { Div {Data("field") => BOX, Tabindex => "-1"} [slot(panel.drawn(Msg::Shut, || body))] }
}

/// An input as the host prints it, whose handle says whether the page or the wrapper asked.
pub trait Routed: Sized {
    fn handle(&self) -> Option<Handle>;
    /// The input as the wrapper reads it, where the handle is one of its own.
    fn own(self) -> Option<runtime::Wire>;
}

impl Routed for runtime::Wire {
    fn handle(&self) -> Option<Handle> {
        match self {
            runtime::Wire::Held { ask, .. }
            | runtime::Wire::Answered { ask, .. }
            | runtime::Wire::Kept { ask, .. }
            | runtime::Wire::Changed { ask, .. }
            | runtime::Wire::Heard { ask, .. }
            | runtime::Wire::Opened { ask }
            | runtime::Wire::Lost { ask } => Some(*ask),
            runtime::Wire::Context(_) | runtime::Wire::Moved { .. } => None,
        }
    }

    fn own(self) -> Option<runtime::Wire> {
        Some(self)
    }
}

impl Routed for viewtree::node::Never {
    fn handle(&self) -> Option<Handle> {
        match *self {}
    }

    fn own(self) -> Option<runtime::Wire> {
        match self {}
    }
}

impl<I: Routed> Routed for page::Input<I> {
    fn handle(&self) -> Option<Handle> {
        match self {
            page::Input::Unreached(handle)
            | page::Input::Refused(handle, _)
            | page::Input::Online(handle) => Some(*handle),
            page::Input::Page(input) => input.handle(),
        }
    }

    fn own(self) -> Option<runtime::Wire> {
        match self {
            page::Input::Page(input) => input.own(),
            page::Input::Unreached(_) | page::Input::Refused(..) | page::Input::Online(_) => None,
        }
    }
}

impl<I: Routed> Routed for page::Pressed<I> {
    fn handle(&self) -> Option<Handle> {
        match self {
            page::Pressed::Offer(page::Offer::Undo { ask } | page::Offer::Waited { ask }) => {
                Some(*ask)
            }
            page::Pressed::Page(input) => input.handle(),
        }
    }

    fn own(self) -> Option<runtime::Wire> {
        match self {
            page::Pressed::Page(input) => input.own(),
            page::Pressed::Offer(_) => None,
        }
    }
}

type Answers = prosopon::Reply<Handle, Handle>;

/// What the host sends the page's program, or the wrapper's own: a page may take no input at all, so
/// what it cannot read is read as the wrapper's.
pub enum Either<P, O> {
    Page(P),
    Own(O),
}

impl<P: FromJson, O: FromJson> FromJson for Either<P, O> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        at.read()
            .map(Self::Page)
            .or_else(|_| at.read().map(Self::Own))
    }
}

impl<P: Frontier, O: Frontier> Frontier for Either<P, O> {
    fn at(&self) -> ReadAt {
        match self {
            Self::Page(input) => input.at(),
            Self::Own(input) => input.at(),
        }
    }
}

/// [`Routed`], for the inputs whose answer comes beside them.
pub trait RoutedReply: Sized {
    fn handle(&self) -> Option<Handle>;
    fn own(self) -> Option<Answers>;
}

impl RoutedReply for Answers {
    fn handle(&self) -> Option<Handle> {
        match self {
            prosopon::Reply::Held { ask, .. } | prosopon::Reply::Answered { ask } => Some(*ask),
        }
    }

    fn own(self) -> Option<Answers> {
        Some(self)
    }
}

impl RoutedReply for viewtree::node::Never {
    fn handle(&self) -> Option<Handle> {
        match *self {}
    }

    fn own(self) -> Option<Answers> {
        match self {}
    }
}

impl<R: RoutedReply> RoutedReply for page::Reply<R> {
    fn handle(&self) -> Option<Handle> {
        match self {
            page::Reply::Store(handle, ..) => Some(*handle),
            page::Reply::Page(reply) => reply.handle(),
        }
    }

    fn own(self) -> Option<Answers> {
        match self {
            page::Reply::Page(reply) => reply.own(),
            page::Reply::Store(..) => None,
        }
    }
}

impl<P> Hosted for Offering<P>
where
    P: Offered<Msg: 'static> + Hosted<Input: Routed, Reply: RoutedReply> + 'static,
    P::Model: Clone,
{
    type Told = Told<P::Told>;
    fn told(effect: Self::Effect, mut ask: impl FnMut(Self::Slot) -> Handle) -> Self::Told {
        match effect {
            Effect::Page(effect) => Told::Page(P::told(effect, |slot| ask(Slot::Page(slot)))),
            Effect::Own(effect) => Told::Own(prosopon::told(
                effect,
                |slot: prosopon::Slot<Hold, _, Never>| ask(Slot::Own(slot)),
            )),
        }
    }

    type Input = Either<P::Input, runtime::Wire>;
    fn input(
        input: Self::Input,
        ask: impl FnOnce(Handle) -> Option<Self::Slot>,
    ) -> Option<Self::Msg> {
        let handle = match &input {
            Either::Page(input) => input.handle(),
            Either::Own(input) => input.handle(),
        };
        match handle.and_then(ask) {
            Some(Slot::Own(own)) => match input {
                Either::Page(input) => input.own()?,
                Either::Own(input) => input,
            }
            .resolve(|_| Some(own))
            .map(|i| Msg::Host(Box::new(i.bare()))),
            slot => match input {
                Either::Page(input) => P::input(input, |_| match slot {
                    Some(Slot::Page(slot)) => Some(slot),
                    Some(Slot::Own(_)) | None => None,
                })
                .map(Msg::Page),
                Either::Own(_) => None,
            },
        }
    }

    type Reply = Either<P::Reply, Answers>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Self::Slot>,
    ) -> Option<Self::Msg> {
        let handle = match &reply {
            Either::Page(reply) => reply.handle(),
            Either::Own(reply) => reply.handle(),
        };
        match handle.and_then(ask) {
            Some(Slot::Own(own)) => match reply {
                Either::Page(reply) => reply.own()?,
                Either::Own(reply) => reply,
            }
            .resolve(|_| Some(own))
            .map(|r| Msg::Host(Box::new(r.with(text)))),
            slot => match reply {
                Either::Page(reply) => P::reply(reply, text, |_| match slot {
                    Some(Slot::Page(slot)) => Some(slot),
                    Some(Slot::Own(_)) | None => None,
                })
                .map(Msg::Page),
                Either::Own(_) => None,
            },
        }
    }

    fn rehearsal() -> Option<&'static str> {
        P::rehearsal()
    }
}

#[cfg(test)]
mod tests {
    //! The palette over a page, over runs of what a person and the host do to it: keys, answers that come
    //! late, readings that move.

    use proptest::prelude::*;
    use serde_json::{Value, json};
    use viewtree::Runtime;
    use viewtree::dom::{Seen, fresh, page_laws};
    use viewtree::kit::Reading;

    use super::{Effect, Hold, Input, Msg, Offering};
    use crate::palette::{Ask, Ev};
    use crate::runtime::{self, Context, Keys, Opened};
    use crate::unknown::{self, Unknown};
    use viewtree::{Answer, Text};

    type Page = Offering<Unknown>;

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
        /// The press on the header.
        Click,
        /// The palette asked for, as its chord does.
        Ask,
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
                2 => Just(Do::Ask),
            ],
            0..24,
        )
    }

    fn done(body: &Value) -> Answer {
        Answer::Done {
            body: Text::printed(body),
        }
    }

    fn host(input: Input) -> Msg<unknown::Msg> {
        Msg::Host(Box::new(input))
    }

    fn msg(act: &Do) -> Msg<unknown::Msg> {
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
            Do::Type(w) => Msg::Palette(Ev::Typed((*w).to_owned())),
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
            Do::Move(by) => Msg::Palette(Ev::Move(*by)),
            Do::Enter => Msg::Palette(Ev::Enter),
            Do::Chose(at) => Msg::Palette(Ev::Chose(*at)),
            Do::Click => Msg::Shut,
            Do::Ask => Msg::Commands,
        }
    }

    fn flags() -> Opened<unknown::At> {
        Opened {
            context: Context::writer(Keys::Touch),
            at: unknown::At {
                hash: "nowhere".to_owned(),
            },
        }
    }

    /// The rows a drawing holds: each label with its hint.
    fn rows(seen: &[Seen], out: &mut Vec<(String, String)>) {
        for s in seen {
            if let Seen::Element { attrs, kids, .. } = s {
                if attrs.get("class").is_some_and(|c| c.starts_with("palrow")) {
                    let class = attrs.get("class").cloned().unwrap_or_default();
                    out.push((class, text_of(kids)));
                }
                rows(kids, out);
            }
        }
    }

    fn shown(rt: &Runtime<Page>) -> Vec<(String, String)> {
        let mut out = Vec::new();
        rows(
            &fresh(&<Page as viewtree::Program>::view(rt.model())),
            &mut out,
        );
        out
    }

    /// A run with the palette asked for first.
    fn started() -> Runtime<Page> {
        let (mut rt, _) = Runtime::<Page>::start(flags());
        rt.step(msg(&Do::Ask));
        rt
    }

    proptest! {
        /// Every step of every run is total, a drawing equals a fresh one and the host listens to
        /// what the model names.
        #[test]
        fn the_palette_is_a_page(acts in script()) {
            let msgs: Vec<Msg<unknown::Msg>> =
                std::iter::once(&Do::Ask).chain(&acts).map(msg).collect();
            page_laws::<Page>(flags, &msgs);
        }

        /// A mail row on screen answers the words typed now, and the box is asked only for words
        /// that were typed when the typing rested: an answer that came late, for words since
        /// changed, is dropped.
        #[test]
        fn a_late_answer_never_replaces_a_newer_list(acts in script()) {
            let mut rt = started();
            let mut typed = "";
            for act in &acts {
                let open = rt.model().palette.is_some();
                match act {
                    Do::Type(w) if open => typed = w,
                    // A palette asked for anew has nothing typed.
                    Do::Ask if !open => typed = "",
                    _ => {}
                }
                let (_, effects) = rt.step(msg(act));
                for e in effects {
                    if let Effect::Own(runtime::Effect::Get { ask: Ask::Mail(q), .. }) = e {
                        prop_assert_eq!(q, typed, "asked for words that are not typed");
                    }
                }
                for (_, row) in shown(&rt).iter().filter(|(_, r)| r.starts_with("hit-")) {
                    prop_assert!(row.starts_with(&format!("hit-{typed}")), "{row:?} is not for {typed:?}");
                }
            }
        }

        /// Enter takes a row exactly when one can be taken, and a row taken closes the palette.
        #[test]
        fn enter_takes_the_chosen_row(acts in script()) {
            let mut rt = started();
            for act in &acts {
                rt.step(msg(act));
            }
            rt.step(msg(&Do::Ask));
            let takes = shown(&rt).iter().any(|(class, _)| !class.ends_with("shut"));
            rt.step(msg(&Do::Enter));
            prop_assert_eq!(rt.model().palette.is_none(), takes);
        }
    }
}
