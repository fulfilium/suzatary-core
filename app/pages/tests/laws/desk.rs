//! The desk driven as `web/src/shell/desk.ts` drives it: the host performs each `Navigate` the desk
//! answers by moving its address, and tells the desk the address moved.

use proptest::prelude::*;
use suzatary_pages::desk::{Desk, Model, Msg, Origin, Said};
use suzatary_pages::route::Route;
use tiles::Viewport;
use viewtree::{Navigate, Program, Requested};

use super::route::{hash, link, viewport};

/// The desk with the host's address, each move performed.
struct Host {
    desk: Model,
    at: String,
    room: Viewport,
}

impl Host {
    fn new(kept: Option<&str>, room: Viewport, url: &str) -> Host {
        let desk = Model::new(kept);
        let at = String::new();
        let mut host = Host { desk, at, room };
        host.resize(room);
        host.go(url);
        host
    }

    fn resize(&mut self, room: Viewport) {
        let (w, h) = (room.w.0, room.h.0);
        let moved = Desk::update(&mut self.desk, Msg::Said(Said::Room { w, h }));
        assert_eq!(moved, Vec::new(), "a room moves no address");
        self.room = room;
    }

    fn go(&mut self, url: &str) {
        url.clone_into(&mut self.at);
        for m in Desk::update(&mut self.desk, Msg::Changed(url.to_owned())) {
            let (Navigate::Push { url } | Navigate::Replace { url }) = m;
            self.go(&url);
        }
    }

    fn press(&mut self, from: Origin, href: &str) {
        let to = Navigate::Push {
            url: href.to_owned(),
        };
        for m in Desk::update(&mut self.desk, Msg::Requested(Requested { from, to })) {
            let (Navigate::Push { url } | Navigate::Replace { url }) = m;
            self.go(&url);
        }
    }

    fn close(&mut self, app: &str) {
        let app = app.to_owned();
        for m in Desk::update(&mut self.desk, Msg::Said(Said::Close { app })) {
            let (Navigate::Push { url } | Navigate::Replace { url }) = m;
            self.go(&url);
        }
    }

    fn here(&self) -> Route {
        self.desk.tiles().focused().page().clone()
    }

    fn about(&self) -> Route {
        Route::parse(self.desk.drawing(self.room).about.href())
    }

    /// The strip's press that shows the secretary about the page in focus, where it offers one.
    fn secretary(&self) -> Option<String> {
        let shown = serde_json::to_value(self.desk.drawing(self.room)).expect("a drawing is JSON");
        (shown["secretary"]["type"] == "Offered").then(|| Route::Aside.href())
    }

    /// The key of the drawn tile `page` stands in, in another pane than the secretary's.
    fn tile(&self, page: &Route) -> Option<Origin> {
        let paths = self.desk.tiles().panes().paths();
        let leaf = paths
            .iter()
            .filter(|path| *path.first().page() != Route::Aside)
            .flat_map(|path| path.pages())
            .find(|leaf| leaf.page() == page)?;
        let key = leaf.id().key();
        let tiles = self.desk.drawing(self.room).drawing.tiles;
        tiles
            .iter()
            .any(|t| t.key == key)
            .then_some(Origin::Tile { key })
    }
}

/// The tree an address carried until the panes held paths: an axis, then its places with a weight, a
/// page and a mark each.
fn old_tree() -> impl Strategy<Value = String> {
    "[|-](!|2|)\\((:|%2F|2%2Ftodo%2Fa\\*|%2Fmail%2Fm|,|\\(|\\)){0,8}\\)?"
}

/// The secretary's pane was left on a todo opened in it; its button shows the secretary.
#[test]
fn the_secretary_is_shown_where_its_pane_was_left_on_another_page() {
    let phone = Viewport {
        w: tiles::Px(412),
        h: tiles::Px(800),
    };
    let mut host = Host::new(None, phone, "#/todo/b");
    let to = host.secretary().expect("a todo offers the secretary");
    host.press(Origin::Outside, &to);
    host.press(Origin::Outside, "#/todo/b");
    host.press(Origin::Outside, "#/");
    let page = host.here();
    let to = host.secretary().expect("a page offers the secretary");
    host.press(Origin::Outside, &to);
    assert_eq!((host.here(), host.about()), (Route::Aside, page));
}

/// On a phone the desk without the todo prints as the secretary alone, which the strip's button names
/// too: the button closes no pane.
#[test]
fn the_secretary_s_button_keeps_the_page_beside_it() {
    let wide = Viewport {
        w: tiles::Px(1408),
        h: tiles::Px(800),
    };
    let phone = Viewport {
        w: tiles::Px(380),
        ..wide
    };
    let mut host = Host::new(None, wide, "#/todo/b");
    host.press(Origin::Outside, &Route::Aside.href());
    host.resize(phone);
    let page = host.about();
    let rows = host.desk.drawing(phone).drawing.rows;
    let mut crumbs = rows.iter().flat_map(|r| &r.crumbs);
    let back = crumbs.next().expect("the todo has a crumb").to.clone();
    host.press(Origin::Outside, &back);
    assert_eq!(host.here(), page);
    host.press(Origin::Outside, &Route::Aside.href());
    assert_eq!(host.here(), Route::Aside);
    host.resize(wide);
    assert!(host.tile(&page).is_some());
}

/// Two pages stand beside the secretary, and the second had the focus last: after Back from a
/// message opened in it, the secretary is about the second again, also once that pane is closed. The
/// second is a search, which took the place of its application's first page.
#[test]
fn of_two_pages_beside_it_the_secretary_is_about_the_one_in_focus_last() {
    let wide = Viewport {
        w: tiles::Px(1600),
        h: tiles::Px(900),
    };
    let mut host = Host::new(None, wide, "#/");
    let shown = host.desk.drawing(wide);
    let mail = shown
        .offered()
        .find(|to| to.contains("mail") && to.contains('~'));
    let mail = mail.expect("mail fits beside the list").to_owned();
    host.press(Origin::Outside, &mail);
    let mail = host.here();
    let tile = host.tile(&mail).expect("mail is drawn");
    host.press(tile, "#/mail?q=a");
    let page = host.here();
    assert_eq!(page, Route::parse("#/mail?q=a"));
    host.press(Origin::Outside, &Route::Aside.href());
    assert_eq!((host.here(), host.about()), (Route::Aside, page.clone()));
    let was = host.at.clone();
    let tile = host.tile(&page).expect("mail stands beside the secretary");
    assert!(host.tile(&Route::Todos).is_some());
    host.press(tile, "#/mail/m");
    assert_eq!(host.about(), Route::parse("#/mail/m"));
    host.go(&was);
    assert_eq!((host.here(), host.about()), (Route::Aside, page.clone()));
    let tiles = host.desk.drawing(wide).drawing.tiles;
    let mut closes = tiles.iter().filter_map(|t| t.closes.as_ref());
    let close = closes.find(|c| c.app.href() == mail.href());
    let close = close.expect("mail's pane closes");
    host.close(close.app.href());
    assert!(host.tile(&page).is_none());
    assert_eq!(host.about(), page);
}

proptest! {
    /// An address of the tree the app no longer writes opens the page it names, whatever `~` the page
    /// has of its own.
    #[test]
    fn an_old_address_opens_its_page(page in hash(), tree in old_tree(), room in viewport()) {
        let page = Route::parse(&page);
        let host = Host::new(None, room, &format!("{}~{tree}", page.href()));
        prop_assert_eq!(host.here(), page);
    }

    /// A press of an address the desk draws around its tiles goes to the desk that address prints,
    /// whichever page it is pressed from.
    #[test]
    fn an_address_the_desk_offers_goes_to_its_desk(walk in prop::collection::vec((link(), any::<prop::sample::Index>()), 1..8), room in viewport()) {
        let mut host = Host::new(None, room, "#/");
        for (page, offer) in walk {
            host.press(Origin::Outside, &Route::parse(&page).href());
            let shown = host.desk.drawing(room);
            let offered: Vec<&str> = shown.offered().collect();
            if offered.is_empty() {
                continue;
            }
            let to = *offer.get(&offered);
            host.press(Origin::Outside, to);
            prop_assert_eq!(&host.at, to);
        }
    }

    /// The secretary shown from a page is about that page, and once the two stand side by side about
    /// the page a link in it opens, and after Back about that page again. The device's own desk
    /// opens again about the same page.
    #[test]
    fn the_secretary_is_about_the_last_page_in_focus(pages in prop::collection::vec((link(), link()), 1..6), room in viewport()) {
        let mut host = Host::new(None, room, "#/");
        for (page, next) in pages {
            host.press(Origin::Outside, &Route::parse(&page).href());
            let page = host.here();
            let Some(to) = host.secretary() else { continue };
            prop_assert_eq!(host.about(), page.clone());
            host.press(Origin::Outside, &to);
            prop_assert_eq!(host.here(), Route::Aside);
            prop_assert_eq!(host.about(), page.clone());
            let kept = host.desk.drawing(room).kept;
            let again = Host::new(Some(&kept), room, &host.at);
            prop_assert_eq!((again.here(), again.about(), &again.at), (host.here(), host.about(), &host.at));
            if let Some(tile) = host.tile(&page) {
                let was = host.at.clone();
                host.press(tile, &Route::parse(&next).href());
                prop_assert_eq!(host.about(), host.here());
                host.go(&was);
                prop_assert_eq!(host.about(), page);
            }
        }
    }
}
