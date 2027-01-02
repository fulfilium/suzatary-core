//! The one thing a page is about, as a talk with the secretary takes it.

use suzatary_base::reference::Reference;

use crate::route::Page;

/// The reference `page` is about, none for a page of many things, or for one of the secretary's own.
/// A todo's address carries no chain: `chain` is the open one.
#[must_use]
pub(crate) fn of(page: &Page, chain: &str) -> Option<Reference> {
    let written = match page {
        Page::Todo { id } => format!("todo:{chain}/{id}"),
        Page::Message { id } => format!("mail:{id}"),
        Page::Thread { id } => format!("thread:{id}"),
        Page::Briefing { date } => format!("briefing:{date}"),
        Page::Todos
        | Page::Typst
        | Page::Inbox
        | Page::Mail
        | Page::Today
        | Page::Briefings
        | Page::Calendar
        | Page::Secretary
        | Page::Conversations
        | Page::Conversation { .. }
        | Page::Talk { .. }
        | Page::Memory
        | Page::Settings
        | Page::About
        | Page::Unknown { .. } => return None,
    };
    written.parse().ok()
}
