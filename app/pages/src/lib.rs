//! Suzatary's pages as `viewtree::Program`s, run as wasm in the tab and painted by
//! `web/src/painter`.
#![forbid(unsafe_code)]
// The crate's dependents are its own tests and the wasm boundary: an item is `pub` only where one
// names it, and the types reachable through it stay unnameable outside.
#![allow(private_interfaces)]

pub mod about;
mod actions;
pub mod answer;
pub mod briefing;
pub mod briefings;
pub mod calendar;
pub mod card;
pub mod chats;
mod chrome;
pub mod composer;
pub mod conversation;
pub mod conversations;
pub mod desk;
mod destination;
mod digest;
mod dock;
mod editing;
mod elsewhere;
mod erasure;
mod facts;
pub mod form;
mod forms;
pub mod frame;
mod groups;
pub mod held;
pub mod inbox;
mod keys;
mod layers;
mod level;
mod link;
mod listname;
mod login;
pub mod look;
pub mod mail;
mod mailrow;
mod measure;
pub mod memory;
pub mod message;
mod named;
mod nav;
mod needs;
pub mod onscreen;
mod outbox;
mod pairlink;
mod palette;
pub mod part;
pub mod pending;
mod phone_push;
mod pile;
pub mod places;
pub mod question;
mod rank;
pub mod reading;
mod refused;
pub mod releases;
mod restore;
pub mod route;
pub mod runtime;
mod samples;
pub mod secretary;
mod serves;
pub mod settings;
pub mod shared;
pub mod sheet;
pub mod shell;
mod slices;
mod span;
pub mod strip;
pub mod thread;
pub mod todo;
pub mod todoparts;
pub mod todos;
pub mod typstlist;
pub mod unknown;
pub mod verdict;
pub mod waiting;
mod worded;
pub mod zone;

/// Each page's `Hosted`, with the rehearsal file under `tests/rehearsal/` its first readings' code runs
/// through, where it has one. A rehearsal of flags alone constructs, paints and frees the page, so
/// leaving it for the stream compiles nothing on the page's thread.
macro_rules! hosted {
    ($($page:ident :: $program:ident $(= $rehearsal:literal)?),*) => {$(
        impl viewtree::host::Hosted for $page::$program {
            type Told = runtime::Effect<viewtree::Handle>;
            fn told(
                effect: <Self as viewtree::Program>::Effect,
                ask: impl FnMut(<Self as viewtree::Program>::Slot) -> viewtree::Handle,
            ) -> Self::Told {
                prosopon::told(effect, ask)
            }
            type Input = runtime::Wire;
            fn input(
                input: Self::Input,
                ask: impl FnOnce(viewtree::Handle) -> Option<<Self as viewtree::Program>::Slot>,
            ) -> Option<$page::Msg> {
                input
                    .resolve(ask)
                    .map(|i| $page::Msg::Host(Box::new(i.bare())))
            }
            type Reply = prosopon::Reply<viewtree::Handle, viewtree::Handle>;
            fn reply(
                reply: Self::Reply,
                text: Vec<u8>,
                ask: impl FnOnce(viewtree::Handle) -> Option<<Self as viewtree::Program>::Slot>,
            ) -> Option<$page::Msg> {
                reply.resolve(ask).map(|r| $page::Msg::Host(Box::new(r.with(text))))
            }
            $(fn rehearsal() -> Option<&'static str> {
                Some(include_str!(concat!("../tests/rehearsal/", $rehearsal)))
            })?
        }
    )*};
}

hosted!(
    mail::Mail,
    memory::Memory,
    settings::Settings = "settings.json",
    inbox::Inbox = "inbox.json",
    secretary::Secretary = "secretary.json",
    conversations::Conversations,
    strip::Strip = "strip.json",
    todo::Todo,
    typstlist::Typst,
    message::Message,
    unknown::Unknown,
    todos::Todos = "todos.json",
    sheet::Sheet = "sheet.json",
    conversation::Conversation = "conversation.json"
);

impl<V: reading::View> viewtree::host::Hosted for reading::One<V> {
    type Told = runtime::Effect<viewtree::Handle>;
    fn told(effect: Self::Effect, ask: impl FnMut(Self::Slot) -> viewtree::Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }
    type Input = runtime::Wire;
    fn input(
        input: Self::Input,
        ask: impl FnOnce(viewtree::Handle) -> Option<Self::Slot>,
    ) -> Option<reading::Msg> {
        input
            .resolve(ask)
            .map(|i| reading::Msg::Host(Box::new(i.bare())))
    }
    type Reply = prosopon::Reply<viewtree::Handle, viewtree::Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(viewtree::Handle) -> Option<Self::Slot>,
    ) -> Option<reading::Msg> {
        reply
            .resolve(ask)
            .map(|r| reading::Msg::Host(Box::new(r.with(text))))
    }
}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(SettingsPage = shared::Sharing<settings::Settings>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(MailPage = mail::Mail);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(MessagePage = message::Message);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ThreadPage = reading::One<thread::Thread>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(MemoryPage = memory::Memory);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(AboutPage = viewtree::reads::Reads<about::About, frame::Framed>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(CalendarPage = reading::One<calendar::Calendar>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(BriefingsPage = reading::One<briefings::Briefings>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(BriefingPage = reading::One<briefing::Briefing>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(InboxPage = shared::Sharing<inbox::Inbox>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(TodoPage = todo::Todo);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(TodosPage = todos::Todos);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(TypstPage = typstlist::Typst);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(SecretaryPage = secretary::Secretary);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ConversationPage = shared::Sharing<conversation::Conversation>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ConversationsPage = conversations::Conversations);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(StripPage = strip::Strip);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(UnknownPage = unknown::Unknown);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(SheetPage = sheet::Sheet);
#[cfg(target_arch = "wasm32")]
viewtree::export_application!(Desk = desk::Desk);

/// The desk's lines, beside the application's own door: `by` is JSON of `tileshost.ts`'s `Pull`.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl Desk {
    /// The person did `by` with the divider between the tiles `before` and `after`, and let it go.
    ///
    /// # Errors
    /// Where `by` is no `Pull`.
    pub fn pull(
        &mut self,
        before: u32,
        after: u32,
        by: &str,
    ) -> Result<Vec<u8>, wasm_bindgen::JsError> {
        let line = (before.into(), after.into());
        let by = serde_json::from_str(by)?;
        Ok(self.host.sent(desk::Msg::Pull { line, by }))
    }

    /// The drawing while the divider is held there, as the page's own drawing is written.
    ///
    /// # Errors
    /// Where `by` is no `Pull`.
    pub fn pulling(
        &self,
        before: u32,
        after: u32,
        by: &str,
    ) -> Result<String, wasm_bindgen::JsError> {
        let line = (before.into(), after.into());
        let by = serde_json::from_str(by)?;
        Ok(serde_json::to_string(&self.host.model().pulling(line, by))?)
    }
}

#[cfg(target_arch = "wasm32")]
viewtree::export_circuit!(
    Onscreen = onscreen::Fold,
    wake(ask: onscreen::WakeAsk),
    banner(ask: onscreen::BannerAsk)
);
#[cfg(target_arch = "wasm32")]
viewtree::export_circuit!(Settling = components::Settle, shown(at: u64));
#[cfg(target_arch = "wasm32")]
viewtree::export_circuit!(Editor = sourcefield::SourceField);
#[cfg(target_arch = "wasm32")]
viewtree::export_circuit!(Stacking = layers::Sheets);

/// The boundary's types that only this crate names.
pub fn boundary(visit: &mut impl ts_rs::TypeVisitor) {
    visit.visit::<strip::Route>();
    visit.visit::<runtime::LocalAnswers>();
    visit.visit::<onscreen::Fold>();
    visit.visit::<onscreen::Event>();
    visit.visit::<onscreen::WakeAsk>();
    visit.visit::<onscreen::Wake>();
    visit.visit::<onscreen::BannerAsk>();
    visit.visit::<onscreen::Banner>();
    visit.visit::<<layers::Sheets as clocked::Circuit>::In<'static>>();
    visit.visit::<<layers::Sheets as clocked::Circuit>::Out>();
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn ask(json: &str) -> Result<String, wasm_bindgen::JsError> {
    serde_json::from_str(json)
        .and_then(|a| serde_json::to_string(&shell::answer(a)))
        .map_err(|e| wasm_bindgen::JsError::new(&format!("ask: {e}")))
}

/// `viewtree::stays` over keys: the places in `new` of the
/// keys that stay where they are when `old` becomes `new`.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn keyed_stays(old: Vec<String>, new: Vec<String>) -> Vec<usize> {
    viewtree::stays(&old, &new)
}
