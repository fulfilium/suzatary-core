//! The places the bar offers, in its order: the one list the bar, the sheet and `g` read.

use components::{Can, Offers, Verb, offers};
use serde::{Deserialize, Serialize};
use tiles::Page as _;
use ts_rs::TS;

use viewtree::Stroke::Char;

use crate::route::{Kind, Page, Route};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Destination {
    pub(crate) page: Page,
    pub(crate) label: &'static str,
    pub(crate) part: Part,
}

/// Where the More sheet offers a destination the bar has no room for: with the places, or in the
/// sheet's part about this app itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "BarPart")]
pub(crate) enum Part {
    Places,
    App,
}

/// In the bar's order. Briefing is today's briefing.
#[must_use]
pub(crate) fn all() -> [Destination; 8] {
    let at = |page, label, part| Destination { page, label, part };
    [
        at(Page::Todos, "Todos", Part::Places),
        at(Page::Inbox, "Inbox", Part::Places),
        at(Page::Secretary, "Secretary", Part::Places),
        at(Page::Today, "Briefing", Part::Places),
        at(Page::Mail, "Mail", Part::Places),
        at(Page::Calendar, "Calendar", Part::Places),
        at(Page::Settings, "Settings", Part::App),
        at(Page::About, "About", Part::App),
    ]
}

const TODOS: Verb = Verb::new("Todos", &[Char('t')]);
const INBOX: Verb = Verb::new("Inbox", &[Char('i')]);
const SECRETARY: Verb = Verb::new("Secretary", &[Char('s')]);
const BRIEFING: Verb = Verb::new("Briefing", &[Char('b')]);
const MAIL: Verb = Verb::new("Mail", &[Char('m')]);

/// The places that have a key after `g`, in the bar's order, each going there as `go` says.
pub(crate) fn go_to<M: Clone + 'static>(go: impl Fn(Route) -> M) -> Offers<M> {
    let [todos, inbox, secretary, briefing, mail, ..] = all();
    offers![
        TODOS => Can::now(go(todos.page.into())),
        INBOX => Can::now(go(inbox.page.into())),
        SECRETARY => Can::now(go(secretary.page.into())),
        BRIEFING => Can::now(go(briefing.page.into())),
        MAIL => Can::now(go(mail.page.into())),
    ]
}

/// The bar: the destinations that fit its width, in order, then the ones More holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) struct Bar {
    pub(crate) shown: Vec<Tab>,
    pub(crate) more: Vec<Tab>,
}

/// A destination as the bar draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) struct Tab {
    pub(crate) label: String,
    /// `#` first: the application's first page, whose press goes to it.
    pub(crate) href: String,
    pub(crate) route: Route,
    pub(crate) part: Part,
    pub(crate) stands: Standing,
}

impl Tab {
    #[must_use]
    pub(crate) fn of(d: Destination, stands: Standing) -> Tab {
        let route = Route::from(d.page);
        Tab {
            label: d.label.to_owned(),
            href: route.href(),
            route,
            part: d.part,
            stands,
        }
    }
}

/// Where a destination stands: with the page in focus, elsewhere on the screen, or on neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "TabStanding")]
pub(crate) enum Standing {
    Focused,
    Shown,
    Away,
}

/// The word a page is named by over its window: a page of its own kind by what it is, a day's briefing by its
/// date, an application's first page by the bar's word.
#[must_use]
pub(crate) fn word(page: &Page) -> String {
    match page {
        Page::Todo { .. } => "Todo",
        Page::Typst => "Typst",
        Page::Message { .. } => "Message",
        Page::Thread { .. } => "Thread",
        Page::Briefing { date } => date,
        Page::Briefings => "Earlier briefings",
        Page::Conversation { .. } => "Conversation",
        Page::Conversations => "Conversations",
        Page::Memory => "Memory",
        Page::Talk { .. } => "Talk",
        Page::Todos
        | Page::Inbox
        | Page::Mail
        | Page::Today
        | Page::Calendar
        | Page::Secretary
        | Page::Settings
        | Page::About
        | Page::Unknown { .. } => of(page).label,
    }
    .to_owned()
}

/// The destination a page belongs to by what it is, whatever way led to it.
#[must_use]
pub(crate) fn of(page: &Page) -> Destination {
    let [
        todos,
        inbox,
        secretary,
        briefing,
        mail,
        calendar,
        settings,
        about,
    ] = all();
    match page.kind() {
        Kind::Todos | Kind::Typst | Kind::Todo | Kind::Unknown => todos,
        Kind::Inbox => inbox,
        Kind::Secretary | Kind::Conversation | Kind::Memory | Kind::Talk => secretary,
        Kind::Briefing | Kind::Briefings => briefing,
        Kind::Mail | Kind::Message => mail,
        Kind::Calendar => calendar,
        Kind::Settings => settings,
        Kind::About => about,
    }
}

#[cfg(test)]
mod tests {
    // The one list of places: every destination is a route that parses back to itself.

    use components::{Keyboard, Pressed};
    use viewtree::Moment;

    use super::{Part, all, go_to};
    use crate::route::Route;

    #[test]
    fn every_destination_is_a_route_that_parses() {
        for d in all() {
            let route = Route::from(d.page);
            assert_eq!(Route::parse(&route.href()), route, "{}", d.label);
        }
        let rank = |p: &Part| match p {
            Part::Places => 0,
            Part::App => 1,
        };
        let parts: Vec<u8> = all().iter().map(|d| rank(&d.part)).collect();
        assert!(parts.is_sorted(), "the places first, then the app's");
    }

    /// Every key after `g` is a place of the bar, under its words and going to its route.
    #[test]
    fn each_key_after_g_names_a_place_of_the_bar_and_goes_there() {
        #[derive(Clone)]
        enum Msg {
            Keys(Pressed<Msg>),
            Go(Route),
        }
        let mut keyboard = Keyboard::default();
        let mut reached = Vec::new();
        keyboard
            .clone()
            .over(go_to(Msg::Go), Msg::Keys)
            .rows()
            .into_iter()
            .for_each(|row| {
                let Some(Msg::Keys(pressed)) = row.can.ok().map(|does| does.call(Moment(0))) else {
                    panic!("{} cannot go", row.words);
                };
                let Some(Msg::Go(route)) = keyboard.heard(pressed) else {
                    panic!("{} goes nowhere", row.words);
                };
                reached.push((row.words, route));
            });
        let places: Vec<(String, Route)> = all()
            .into_iter()
            .take(reached.len())
            .map(|d| (d.label.to_owned(), d.page.into()))
            .collect();
        assert_eq!(reached, places);
    }
}
