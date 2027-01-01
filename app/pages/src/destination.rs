//! The applications, in Home's order: the one list Home and `g` read.

use components::{Application, Can, Offers, Panel, Verb, offers};
use tiles::Page as _;

use viewtree::Stroke::Char;

use crate::route::{Kind, Page, Route};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Destination {
    pub(crate) page: Page,
    pub(crate) label: &'static str,
}

impl Destination {
    pub(crate) fn application(self, panel: Panel) -> Application {
        Application {
            name: self.label.to_owned(),
            href: Route::from(self.page).href(),
            panel,
        }
    }
}

/// In Home's order. Briefing is today's briefing.
#[must_use]
pub(crate) fn all() -> [Destination; 8] {
    let at = |page, label| Destination { page, label };
    [
        at(Page::Todos, "Todos"),
        at(Page::Inbox, "Inbox"),
        at(Page::Secretary, "Secretary"),
        at(Page::Today, "Briefing"),
        at(Page::Mail, "Mail"),
        at(Page::Calendar, "Calendar"),
        at(Page::Settings, "Settings"),
        at(Page::About, "About"),
    ]
}

const TODOS: Verb = Verb::new("Todos", &[Char('t')]);
const INBOX: Verb = Verb::new("Inbox", &[Char('i')]);
const SECRETARY: Verb = Verb::new("Secretary", &[Char('s')]);
const BRIEFING: Verb = Verb::new("Briefing", &[Char('b')]);
const MAIL: Verb = Verb::new("Mail", &[Char('m')]);

/// The places that have a key after `g`, in Home's order, each going there as `go` says.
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

/// The word a page is named by over its window: a page of its own kind by what it is, a day's briefing by its
/// date, an application's first page by Home's word.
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
        | Page::About => of(page).label,
        Page::Unknown { .. } => "No such page",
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

    use super::{all, go_to};
    use crate::route::Route;

    #[test]
    fn every_destination_is_a_route_that_parses() {
        for d in all() {
            let route = Route::from(d.page);
            assert_eq!(Route::parse(&route.href()), route, "{}", d.label);
        }
    }

    /// Every key after `g` is a place of Home, under its words and going to its route.
    #[test]
    fn each_key_after_g_names_a_place_of_home_and_goes_there() {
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
