//! What can be done from every page, and what a page offers of its own.

use components::{Can, Offers, Verb, offers};
use viewtree::Program;
use viewtree::Stroke::Char;

use crate::destination;
use crate::route::Route;

const GO_TO: Verb = Verb::new("Go to", &[Char('g')]);
const ASK: Verb = Verb::new("Ask the secretary", &[Char('a')]);

/// Whether the secretary's compose box is away, so that a key goes to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Composer {
    Away,
    /// On screen already.
    Here,
}

/// A page that says what can be done on it.
pub trait Offered: Program {
    const COMPOSER: Composer = Composer::Away;

    /// What can be done on the page as it stands.
    #[must_use]
    fn offers(_: &Self::Model) -> Offers<Self::Msg> {
        Offers::default()
    }
}

/// "Ask the secretary", where its compose box is not on screen already.
pub(crate) fn asking<M: Clone + 'static>(composer: Composer, go: impl Fn(Route) -> M) -> Offers<M> {
    match composer {
        Composer::Away => offers![ASK => Can::now(go(ask()))],
        Composer::Here => Offers::default(),
    }
}

/// What holds on every page: the palette, and the places after `g`.
pub(crate) fn everywhere<M: Clone + 'static>(commands: M, go: impl Fn(Route) -> M) -> Offers<M> {
    offers![
        Verb::COMMANDS => Can::now(commands),
        GO_TO => destination::go_to(go),
    ]
}

/// "Ask the secretary" from anywhere: the compose box of the default conversation.
pub(crate) fn ask() -> Route {
    Route::Conversation {
        id: "default".to_owned(),
        focus: true,
        at: None,
    }
}

/// The pages that offer nothing of their own.
macro_rules! offered {
    ($($page:ty),*) => {$(
        impl Offered for $page {}
    )*};
}

offered!(
    crate::mail::Mail,
    crate::memory::Memory,
    crate::settings::Settings,
    crate::inbox::Inbox,
    crate::secretary::Secretary,
    crate::conversations::Conversations,
    crate::todo::Todo,
    crate::typstlist::Typst,
    crate::message::Message,
    crate::unknown::Unknown,
    viewtree::reads::Reads<crate::about::About, crate::frame::Framed>
);

impl Offered for crate::conversation::Conversation {
    const COMPOSER: Composer = Composer::Here;
}

impl<V: crate::reading::View> Offered for crate::reading::One<V> {}

impl<P: Offered + crate::shared::Shares<Msg: 'static>> Offered for crate::shared::Sharing<P> {
    const COMPOSER: Composer = P::COMPOSER;

    fn offers(m: &Self::Model) -> Offers<Self::Msg> {
        P::offers(m).map(crate::shared::Msg::Page)
    }
}
