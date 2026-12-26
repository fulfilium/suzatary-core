//! The app's addresses, which `route::Route` prints, and the box's routes as `app/cli` answers
//! them.

use suzatary_base::reference::Reference;
use suzatary_base::topic_target::Target;

use crate::route::Route;
use crate::settings::Section;
use prosopon::{component, search};

/// The box's own cap on mail rows per page (`MAX_MAIL`).
pub(crate) const PAGE: usize = 50;
/// How many rows a list beside others shows of one source, and asks the box for.
pub(crate) const GLANCE: usize = 5;

/// A longer thread comes back as its newest messages.
pub(crate) const THREAD: usize = 100;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Place<'a> {
    /// `""` for the inbox and for every account.
    Mail {
        query: &'a str,
        account: &'a str,
    },
    /// By its notmuch id or a prefix of its hash.
    Message(&'a str),
    Thread(&'a str),
    /// The secretary about the thing a reference names, beside the page it is asked from.
    Ask(&'a str),
    /// The stream, filtered to the rounds carrying every topic named.
    Secretary(&'a [String]),
    Memory,
    Conversations,
    Inbox(&'a str),
    Settings(Section),
    Todo(&'a str),
    Todos,
    /// A todo open, `""` for none.
    Typst(&'a str),
    /// An uploaded file, served as itself by the box.
    Attachment(&'a str),
    Conversation {
        id: &'a str,
        focus: bool,
        at: Option<u32>,
    },
    Briefings,
    Briefing(&'a str),
    Calendar(&'a str),
}

impl<'a> Place<'a> {
    /// Opened at its newest turn.
    #[must_use]
    pub(crate) const fn conversation(id: &'a str) -> Place<'a> {
        Place::Conversation {
            id,
            focus: false,
            at: None,
        }
    }

    #[must_use]
    pub(crate) fn href(self) -> String {
        let route = match self {
            Place::Mail { query, account } => Route::Mail {
                query: query.to_owned(),
                account: account.to_owned(),
            },
            Place::Message(id) => Route::Message { id: id.to_owned() },
            Place::Thread(id) => Route::Thread { id: id.to_owned() },
            Place::Ask(reference) => Route::Aside {
                about: reference.to_owned(),
            },
            Place::Secretary(topics) => Route::Secretary {
                topics: topics.to_vec(),
            },
            Place::Memory => Route::Memory,
            Place::Conversations => Route::Conversations,
            Place::Inbox(open) => Route::Inbox {
                open: (!open.is_empty()).then(|| open.to_owned()),
            },
            Place::Settings(at) => Route::Settings { at },
            Place::Todo(id) => Route::Todo { id: id.to_owned() },
            Place::Todos => Route::Todos,
            Place::Typst(open) => Route::Typst {
                open: open.to_owned(),
            },
            Place::Attachment(id) => {
                return format!("/api/secretary/attachments/{}", component(id));
            }
            Place::Conversation { id, focus, at } => Route::Conversation {
                id: id.to_owned(),
                focus,
                at: at.map(u64::from),
            },
            Place::Briefings => Route::Briefings,
            Place::Briefing(day) => Route::Briefing {
                date: day.to_owned(),
            },
            Place::Calendar(day) => Route::Calendar {
                date: day.to_owned(),
            },
        };
        route.href()
    }
}

/// The address that opens Inbox card or setup step `id` on a cold load.
#[must_use]
pub fn card_href(id: &str) -> String {
    Place::Inbox(id).href()
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Question<'a> {
    Inbox {
        /// `""` for every one.
        account: &'a str,
        /// The oldest row's instant already shown; the box answers older rows. `""` for the
        /// newest.
        before: &'a str,
    },
    /// A notmuch query, paged as the inbox is.
    Search {
        q: &'a str,
        account: &'a str,
        before: &'a str,
    },
    /// The few newest messages a query finds, for a list beside others.
    Glance {
        q: &'a str,
    },
    Message(&'a str),
    Thread(&'a str),
    Watches,
    Overview,
    /// A POST asking the box to trust this device, by a card for a trusted device to tap or by
    /// the code from the box.
    Device,
    Memory,
    /// The summaries of the owner's words a conversation is told.
    Record,
    Briefings,
    Briefing(&'a str),
    Calendar(&'a str),
    /// The prices of a chain's open todos under its objectives.
    Prices {
        chain: &'a str,
    },
    Todo {
        chain: &'a str,
        id: &'a str,
    },
}

impl Question<'_> {
    #[must_use]
    pub(crate) fn path(self) -> String {
        let limit = PAGE.to_string();
        match self {
            Question::Inbox { account, before } => format!(
                "/api/mail/inbox{}",
                search(&[("limit", &limit), ("account", account), ("before", before)])
            ),
            Question::Search { q, account, before } => format!(
                "/api/mail/search{}",
                search(&[
                    ("q", q),
                    ("limit", &limit),
                    ("account", account),
                    ("before", before),
                ])
            ),
            Question::Glance { q } => format!(
                "/api/mail/search{}",
                search(&[("q", q), ("limit", &GLANCE.to_string())])
            ),
            Question::Message(id) => format!("/api/mail/message/{}", component(id)),
            Question::Thread(id) => format!("/api/mail/thread/{}?limit={THREAD}", component(id)),
            Question::Watches => "/api/mail/watches".to_owned(),
            Question::Overview => "/api/overview".to_owned(),
            Question::Device => "/api/devices/ask".to_owned(),
            Question::Memory => "/api/secretary/memory".to_owned(),
            Question::Record => "/api/secretary/record".to_owned(),
            Question::Briefings => "/api/briefings".to_owned(),
            Question::Briefing(day) => format!("/api/briefings/{}", component(day)),
            Question::Calendar(day) => format!("/api/calendar/{}", component(day)),
            Question::Prices { chain } => format!("/api/{}/prices", component(chain)),
            Question::Todo { chain, id } => {
                format!("/api/{}/todo/{}", component(chain), component(id))
            }
        }
    }
}

/// Where a reference links: a todo's route drops the chain; a card is read with the secretary, so
/// it goes to the talk about it; a round or note goes to its conversation, a batch to the Inbox. A
/// todo named by its genesis links nowhere: the tab holds no store's genesis, so it cannot tell
/// which store, if any, holds that todo.
pub(crate) fn linked(r: &Reference) -> Option<String> {
    match r {
        Reference::Todo(todo) => Some(Place::Todo(todo.id.as_str()).href()),
        Reference::Global(_) => None,
        Reference::Mail { hash } => Some(Place::Message(hash.as_str()).href()),
        Reference::Thread { id } => Some(Place::Thread(id.as_str()).href()),
        Reference::Briefing { date } => {
            Some(Place::Briefing(&suzatary_base::day::day_text(*date)).href())
        }
        Reference::Proposal(_) => Some(Place::Ask(&r.to_string()).href()),
        Reference::Batch { .. } => Some(Place::Inbox("").href()),
        Reference::Target(
            Target::Round { conversation, .. } | Target::Note { conversation, .. },
        ) => Some(Place::conversation(conversation.as_str()).href()),
    }
}

/// The page the talk about a reference stands beside: the Inbox at a card, where a card waits, and
/// the page a link goes to for the rest.
pub(crate) fn page_of(reference: &str) -> Option<String> {
    let r = reference.parse::<Reference>().ok()?;
    if let Reference::Proposal(p) = &r {
        Some(card_href(&format!("{}/{}", p.conversation, p.index)))
    } else {
        linked(&r)
    }
}
