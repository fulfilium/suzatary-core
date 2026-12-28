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
pub mod chrome;
pub mod composer;
pub mod conversation;
pub mod conversations;
pub mod desk;
mod destination;
pub mod digest;
mod dock;
mod editing;
mod erasure;
pub mod form;
mod forms;
pub mod frame;
mod groups;
mod header;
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
pub mod mailrow;
mod measure;
pub mod memory;
pub mod message;
mod named;
mod nav;
mod needs;
pub mod needsyou;
pub mod onscreen;
mod outbox;
mod pairlink;
pub mod palette;
pub mod part;
pub mod pending;
mod phone_push;
mod pile;
pub mod places;
pub mod question;
mod rank;
pub mod reading;
pub mod refused;
pub mod releases;
pub mod restore;
pub mod route;
pub mod runtime;
mod samples;
pub mod secretary;
mod serves;
pub mod settings;
pub mod shared;
pub mod sheet;
pub mod shell;
pub mod slices;
mod span;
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
            type Input = runtime::Heard;
            fn input(
                input: Self::Input,
                ask: impl FnOnce(viewtree::Handle) -> Option<<Self as viewtree::Program>::Slot>,
            ) -> Option<$page::Msg> {
                input
                    .0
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
    needsyou::NeedsYou = "needsyou.json",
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
    type Input = runtime::Heard;
    fn input(
        input: Self::Input,
        ask: impl FnOnce(viewtree::Handle) -> Option<Self::Slot>,
    ) -> Option<reading::Msg> {
        input
            .0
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
viewtree::export_element!(NeedsYouPage = needsyou::NeedsYou);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(UnknownPage = unknown::Unknown);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(SheetPage = sheet::Sheet);
#[cfg(target_arch = "wasm32")]
viewtree::export_application!(Desk = desk::Desk);

#[cfg(target_arch = "wasm32")]
viewtree::export_machine!(
    Onscreen = onscreen::Fold,
    wake(ask: onscreen::WakeAsk),
    banner(ask: onscreen::BannerAsk)
);
#[cfg(target_arch = "wasm32")]
viewtree::export_machine!(Settling = components::Settle, shown(at: u64));
#[cfg(target_arch = "wasm32")]
viewtree::export_machine!(Editor = sourcefield::SourceField);
#[cfg(target_arch = "wasm32")]
viewtree::export_machine!(Stacking = layers::Sheets);

/// The boundary's types that only this crate names.
pub fn boundary(visit: &mut impl ts_rs::TypeVisitor) {
    visit.visit::<runtime::LocalAnswers>();
    visit.visit::<onscreen::Fold>();
    visit.visit::<onscreen::Event>();
    visit.visit::<onscreen::WakeAsk>();
    visit.visit::<onscreen::Wake>();
    visit.visit::<onscreen::BannerAsk>();
    visit.visit::<onscreen::Banner>();
    visit.visit::<<layers::Sheets as clocked::Machine>::In<'static>>();
    visit.visit::<<layers::Sheets as clocked::Machine>::Out>();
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
