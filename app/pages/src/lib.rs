//! Suzatary's pages as `viewtree::Program`s, run as wasm in the tab and painted by
//! `web/src/painter`.
#![forbid(unsafe_code)]
// The crate's dependents are its own tests and the wasm boundary: an item is `pub` only where one
// names it, and the types reachable through it stay unnameable outside.
#![allow(private_interfaces)]

pub mod about;
pub mod answer;
pub mod authoring;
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
pub mod draft;
// The machine's one reader beside its tests is the wasm class `editor::Editor`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
mod editor;
pub mod form;
pub mod held;
pub mod inbox;
pub mod intents;
mod keys;
pub mod mail;
pub mod mailrow;
mod measure;
pub mod memory;
pub mod message;
mod named;
pub mod needsyou;
mod onscreen;
pub mod palette;
pub mod part;
pub mod places;
mod rank;
pub mod reading;
pub mod refused;
pub mod releases;
pub mod route;
pub mod runtime;
pub mod secretary;
pub mod settings;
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
pub mod zone;

/// Each page's `Hosted`, with the rehearsal file under `tests/rehearsal/` its first readings' code runs
/// through, where it has one.
macro_rules! hosted {
    ($($page:ident :: $program:ident $(= $rehearsal:literal)?),*) => {$(
        impl viewtree::host::Hosted for $page::$program {
            type Input = runtime::Input<$page::Hold, $page::Ask, runtime::Never, runtime::Beside>;
            fn input(input: Self::Input) -> $page::Msg {
                $page::Msg::Host(Box::new(input.bare()))
            }
            type Reply = runtime::Reply<$page::Hold, $page::Ask>;
            fn reply(reply: Self::Reply, text: Vec<u8>) -> $page::Msg {
                $page::Msg::Host(Box::new(reply.with(text)))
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
    about::About,
    settings::Settings = "settings.json",
    inbox::Inbox = "inbox.json",
    secretary::Secretary = "secretary.json",
    draft::Draft,
    conversations::Conversations,
    needsyou::NeedsYou = "needsyou.json",
    todo::Todo,
    typstlist::Typst,
    message::Message,
    unknown::Unknown
);

impl viewtree::host::Hosted for todos::Todos {
    type Input = runtime::Input<todos::Hold, todos::Ask, todos::Listen, runtime::Beside>;
    fn input(input: Self::Input) -> todos::Msg {
        todos::Msg::Host(Box::new(input.bare()))
    }
    type Reply = runtime::Reply<todos::Hold, todos::Ask>;
    fn reply(reply: Self::Reply, text: Vec<u8>) -> todos::Msg {
        todos::Msg::Host(Box::new(reply.with(text)))
    }
    /// Flags alone: the page a visit opens on is constructed, painted and freed, so leaving it
    /// for the stream compiles nothing on the page's thread.
    fn rehearsal() -> Option<&'static str> {
        Some(include_str!("../tests/rehearsal/todos.json"))
    }
}

impl viewtree::host::Hosted for sheet::Sheet {
    type Input = runtime::Input<sheet::Hold, palette::Ask, todos::Listen, runtime::Beside>;
    fn input(input: Self::Input) -> sheet::Msg {
        sheet::Msg::Host(Box::new(input.bare()))
    }
    type Reply = runtime::Reply<sheet::Hold, palette::Ask>;
    fn reply(reply: Self::Reply, text: Vec<u8>) -> sheet::Msg {
        sheet::Msg::Host(Box::new(reply.with(text)))
    }
    fn rehearsal() -> Option<&'static str> {
        Some(include_str!("../tests/rehearsal/sheet.json"))
    }
}

impl viewtree::host::Hosted for conversation::Conversation {
    type Input = runtime::Input<
        conversation::Hold,
        conversation::Ask,
        conversation::Stream,
        runtime::Beside,
    >;
    fn input(input: Self::Input) -> conversation::Msg {
        conversation::Msg::Host(Box::new(input.bare()))
    }
    type Reply = runtime::Reply<conversation::Hold, conversation::Ask>;
    fn reply(reply: Self::Reply, text: Vec<u8>) -> conversation::Msg {
        conversation::Msg::Host(Box::new(reply.with(text)))
    }
    fn rehearsal() -> Option<&'static str> {
        Some(include_str!("../tests/rehearsal/conversation.json"))
    }
}

impl<V: reading::View> viewtree::host::Hosted for reading::One<V> {
    type Input = runtime::Input<reading::Hold, runtime::Never, runtime::Never, runtime::Beside>;
    fn input(input: Self::Input) -> reading::Msg {
        reading::Msg::Host(Box::new(input.bare()))
    }
    type Reply = runtime::Reply<reading::Hold, runtime::Never>;
    fn reply(reply: Self::Reply, text: Vec<u8>) -> reading::Msg {
        reading::Msg::Host(Box::new(reply.with(text)))
    }
}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(SettingsPage = settings::Settings);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(MailPage = mail::Mail);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(MessagePage = message::Message);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ThreadPage = reading::One<thread::Thread>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(MemoryPage = memory::Memory);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(AboutPage = about::About);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(CalendarPage = reading::One<calendar::Calendar>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(BriefingsPage = reading::One<briefings::Briefings>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(BriefingPage = reading::One<briefing::Briefing>);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(InboxPage = inbox::Inbox);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(TodoPage = todo::Todo);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(TodosPage = todos::Todos);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(TypstPage = typstlist::Typst);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(SecretaryPage = secretary::Secretary);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ConversationPage = conversation::Conversation);
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(DraftPage = draft::Draft);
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
viewtree::export_machine!(Onscreen = onscreen::Fold);

/// `Editor`'s types.
pub fn editor(visit: &mut impl ts_rs::TypeVisitor) {
    visit.visit::<editor::Event>();
    visit.visit::<editor::Step>();
    visit.visit::<editor::Answer>();
}

/// `Onscreen`'s types.
pub fn onscreen(visit: &mut impl ts_rs::TypeVisitor) {
    viewtree::machine::declare::<onscreen::Fold>(visit);
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn ask(json: &str) -> Result<String, wasm_bindgen::JsError> {
    serde_json::from_str(json)
        .and_then(|a| serde_json::to_string(&shell::answer(a)))
        .map_err(|e| wasm_bindgen::JsError::new(&format!("ask: {e}")))
}
