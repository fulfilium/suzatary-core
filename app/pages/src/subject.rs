//! The one thing a page is about, as the secretary beside it takes it.

use suzatary_base::reference::Reference;

use crate::route::Route;

/// The reference `route` is about, none for a page of many things, which is about the whole conversation.
/// A todo's address carries no chain: `chain` is the open one. `named` is the reference the page names
/// itself by: a message's is its row's hash, whatever id its address used, so the talk is asked about the
/// text the rounds carry.
#[must_use]
pub(crate) fn of(route: &Route, chain: &str, named: Option<&str>) -> Option<Reference> {
    if let Some(named) = named {
        return named.parse().ok();
    }
    let written = match route {
        Route::Todo { id } => format!("todo:{chain}/{id}"),
        Route::Message { id } => format!("mail:{id}"),
        Route::Thread { id } => format!("thread:{id}"),
        Route::Briefing { date } => format!("briefing:{date}"),
        Route::Talk { about } => about.clone(),
        Route::Todos
        | Route::Add { .. }
        | Route::Typst { .. }
        | Route::Inbox { .. }
        | Route::Mail { .. }
        | Route::About
        | Route::Settings { .. }
        | Route::Briefings
        | Route::Calendar { .. }
        | Route::Secretary { .. }
        | Route::Memory
        | Route::Conversations
        | Route::Conversation { .. }
        | Route::Aside
        | Route::Unknown { .. } => return None,
    };
    written.parse().ok()
}
