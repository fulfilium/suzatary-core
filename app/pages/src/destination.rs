//! The places the bar offers, in its order: the one list the root's workspaces, the bar, the More
//! sheet, the crumbs' words and the keyboard's `g` table read.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use tiles::Page;

use crate::route::{Kind, Route};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Destination {
    pub(crate) route: Route,
    /// What a press beside a page of many things is kept under.
    pub(crate) name: &'static str,
    pub(crate) label: &'static str,
    pub(crate) part: Part,
    /// The key that goes there after `g`, if one does.
    pub(crate) key: Option<char>,
}

/// Where a destination is offered: the bar, the More sheet's places, or the sheet's part about
/// this app itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "BarPart")]
pub(crate) enum Part {
    Bar,
    Places,
    App,
}

/// The bar's four, then the sheet's. Briefing is today's briefing; the list of earlier days is
/// one tap back from it.
#[must_use]
pub(crate) fn all() -> [Destination; 8] {
    let at = |route, (name, label), part, key| Destination {
        route,
        name,
        label,
        part,
        key,
    };
    [
        at(Route::Todos, ("todos", "Todos"), Part::Bar, Some('t')),
        at(
            Route::Inbox { open: None },
            ("inbox", "Inbox"),
            Part::Bar,
            Some('i'),
        ),
        at(
            Route::Secretary {
                refs: Vec::new(),
                topics: Vec::new(),
                focus: false,
            },
            ("secretary", "Secretary"),
            Part::Bar,
            Some('s'),
        ),
        at(
            Route::Briefing {
                date: "today".to_owned(),
            },
            ("briefings", "Briefing"),
            Part::Bar,
            Some('b'),
        ),
        at(
            Route::Mail {
                query: String::new(),
                account: String::new(),
            },
            ("mail", "Mail"),
            Part::Places,
            Some('m'),
        ),
        at(
            Route::Calendar {
                date: String::new(),
            },
            ("calendar", "Calendar"),
            Part::Places,
            None,
        ),
        at(Route::Settings, ("settings", "Settings"), Part::App, None),
        at(Route::About, ("about", "About"), Part::App, None),
    ]
}

/// A destination as the bar draws it: lit where it is the focused workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) struct Tab {
    pub(crate) label: String,
    /// `#` first.
    pub(crate) href: String,
    pub(crate) route: Route,
    pub(crate) part: Part,
    pub(crate) active: bool,
}

/// Every destination, the one equal to `workspace` lit.
#[must_use]
pub(crate) fn bar(workspace: &Route) -> Vec<Tab> {
    all()
        .into_iter()
        .map(|d| Tab {
            label: d.label.to_owned(),
            href: d.route.href(),
            active: d.route == *workspace,
            route: d.route,
            part: d.part,
        })
        .collect()
}

/// The word a crumb names a page by: a page of its own kind by what it is, a workspace's home by
/// the bar's word for its workspace.
#[must_use]
pub(crate) fn word(route: &Route) -> &'static str {
    match route {
        Route::Todo { .. } => "Todo",
        Route::Message { .. } => "Message",
        Route::Thread { .. } => "Thread",
        Route::Briefing { .. } => "Briefing",
        Route::Conversation { .. } => "Conversation",
        Route::Conversations => "Conversations",
        Route::NewTopic => "New topic",
        Route::Memory => "Memory",
        Route::Aside { .. } => "Secretary",
        Route::Todos
        | Route::Add { .. }
        | Route::Typst { .. }
        | Route::Inbox { .. }
        | Route::Mail { .. }
        | Route::About
        | Route::Settings
        | Route::Briefings
        | Route::Calendar { .. }
        | Route::Secretary { .. }
        | Route::Unknown { .. } => of(route).label,
    }
}

/// The destination whose workspace a route stands in: the secretary beside a page stands in that
/// page's, or the list's where it is about no page.
#[must_use]
pub(crate) fn of(route: &Route) -> Destination {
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
    match route.kind() {
        Kind::Aside => route.subject().map_or(todos, |s| of(&s)),
        Kind::Todos | Kind::Todo => todos,
        Kind::Inbox => inbox,
        Kind::Secretary | Kind::Conversation => secretary,
        Kind::Briefings => briefing,
        Kind::Mail => mail,
        Kind::Calendar => calendar,
        Kind::Settings => settings,
        Kind::About => about,
    }
}

#[cfg(test)]
mod tests {
    // The one list of places: every destination is a route that parses back to itself, and the
    // bar lights exactly the workspace an address stands in, for every link that exists.

    use tiles::{Px, Viewport};
    use viewtree::{Navigate, Program};

    use super::{Part, all, of};
    use crate::desk::{Desk, Model, Msg};
    use crate::route::Route;

    #[test]
    fn every_destination_is_a_route_that_parses() {
        for d in all() {
            assert_eq!(Route::parse(&d.route.href()), d.route, "{}", d.label);
        }
        let rank = |p: &Part| match p {
            Part::Bar => 0,
            Part::Places => 1,
            Part::App => 2,
        };
        let parts: Vec<u8> = all().iter().map(|d| rank(&d.part)).collect();
        assert!(
            parts.is_sorted(),
            "the bar's first, then the sheet's places, then the app's"
        );
    }

    #[derive(serde::Deserialize)]
    struct Link {
        link: String,
    }

    #[test]
    fn the_bar_lights_the_workspace_alone() {
        let links: Vec<Link> =
            serde_json::from_str(include_str!("../tests/links.json")).expect("a list of links");
        for Link { link } in links {
            let mut desk = Model::new().expect("the destinations are a home");
            let mut moves = Desk::update(&mut desk, Msg::Changed(link.clone()));
            while let Some(m) = moves.pop() {
                let (Navigate::Push { url } | Navigate::Replace { url }) = m;
                moves.extend(Desk::update(&mut desk, Msg::Changed(url)));
            }
            let bar = desk
                .drawing(Viewport {
                    w: Px(412),
                    h: Px(800),
                })
                .bar;
            let routes: Vec<Route> = bar.iter().map(|t| t.route.clone()).collect();
            assert_eq!(routes, Route::destinations().to_vec(), "{link}");
            let lit: Vec<Route> = bar
                .into_iter()
                .filter(|t| t.active)
                .map(|t| t.route)
                .collect();
            assert_eq!(lit, vec![of(desk.tiles().focused().page()).route], "{link}");
        }
    }
}
