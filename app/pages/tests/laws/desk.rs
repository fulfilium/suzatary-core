//! What the app adds to the desktop: a link that says how its page is read. The laws of the windows
//! are the library's.

use proptest::prelude::*;
use suzatary_pages::desk::{Asked, Desk, Posted};
use suzatary_pages::route::{Page, Route};
use tiles::{Address, Desktop, Px, Size};
use tileshost::{Desk as _, Front, HomeStands, Press};

use super::route::{hash, link};

#[derive(Debug, Clone)]
enum Does {
    Opens(String),
    /// A link in the page in focus.
    Links(String),
    /// One that page has to itself.
    Turns(String),
    Arrives(String),
    Closes,
    TakesOut,
    Room(Size),
}

fn size() -> impl Strategy<Value = Size> {
    (200u32..2400, 0u32..1600).prop_map(|(w, h)| Size { w: Px(w), h: Px(h) })
}

fn does() -> impl Strategy<Value = Does> {
    prop_oneof![
        link().prop_map(Does::Opens),
        link().prop_map(Does::Links),
        link().prop_map(Does::Turns),
        hash().prop_map(Does::Arrives),
        Just(Does::Closes),
        Just(Does::TakesOut),
        size().prop_map(Does::Room),
    ]
}

fn address(link: &str) -> String {
    let href = Route::parse(link).href();
    href.trim_start_matches('#').to_owned()
}

fn desktop(desk: &Desk) -> &Desktop<Page> {
    desk.stage().desktop()
}

fn focused(desk: &Desk) -> Page {
    desktop(desk).focused().clone()
}

/// What `does` is on `desk`: a press of the host, or none where it is no press.
fn press(desk: &Desk, does: &Does) -> Option<Press> {
    let from = focused(desk).print();
    match does {
        Does::Opens(link) => Some(Press::Open {
            page: address(link),
        }),
        Does::Links(link) => Some(Press::Link {
            from,
            link: address(link),
        }),
        Does::Turns(link) => {
            let link = Route::parse(link);
            let link = (link.page() == focused(desk)).then(|| link.href())?;
            Some(Press::Link {
                from,
                link: address(&link),
            })
        }
        Does::Closes => Some(Press::Close { page: from }),
        Does::TakesOut => Some(Press::TakeOut { page: from }),
        Does::Arrives(_) | Does::Room(_) => None,
    }
}

pub(super) fn arrives(desk: &mut Desk, address: &str) {
    desk.stage_mut().arrives(address, None, Front::Windows);
    let address = address.to_owned();
    desk.posted(Posted::Arrived { address });
}

fn step(desk: &mut Desk, does: &Does) {
    match (press(desk, does), does) {
        (Some(press), _) => {
            desk.stage_mut().pressed(&press);
            desk.posted(Posted::Pressed { press });
        }
        (None, Does::Arrives(to)) => {
            arrives(desk, to.trim_start_matches('#'));
        }
        (None, Does::Room(size)) => desk.stage_mut().room(*size, HomeStands::Nowhere),
        (
            None,
            Does::Opens(_) | Does::Links(_) | Does::Turns(_) | Does::Closes | Does::TakesOut,
        ) => {}
    }
}

fn walked(walk: &[Does]) -> Desk {
    let mut desk = Desk::open(None, "/");
    desk.stage_mut().room(
        Size {
            w: Px(1440),
            h: Px(900),
        },
        HomeStands::Nowhere,
    );
    for does in walk {
        step(&mut desk, does);
    }
    desk
}

fn walk() -> impl Strategy<Value = Vec<Does>> {
    prop::collection::vec(does(), 0..10)
}

pub(super) fn desks() -> impl Strategy<Value = Desk> {
    walk().prop_map(|walk| walked(&walk))
}

/// A page the link says no more about is read as itself.
fn plain(desk: &Desk, page: &Page) -> Asked {
    let asked = desk.told(page);
    assert_eq!(asked.route.page(), *page);
    asked
}

proptest! {
    /// A link moves the windows as the link of its page alone does.
    #[test]
    fn how_a_page_is_read_moves_no_window(walk in walk(), to in link()) {
        let (mut said, mut bare) = (walked(&walk), walked(&walk));
        let page = Route::parse(&to).page();
        step(&mut said, &Does::Links(to));
        step(&mut bare, &Does::Links(Route::from(page.clone()).href()));
        prop_assert_eq!(desktop(&said), desktop(&bare));
        prop_assert_eq!(focused(&said), page);
    }

    /// A link that says how its page is read says it to that page, and to no other.
    #[test]
    fn a_link_is_heard_by_its_page_alone(walk in walk(), to in link(), other in link()) {
        let mut desk = walked(&walk);
        let (to, other) = (Route::parse(&to), Route::parse(&other).page());
        let was = plain(&desk, &other);
        let before = plain(&desk, &to.page());
        step(&mut desk, &Does::Opens(to.href()));
        let now = plain(&desk, &to.page());
        if to == Route::from(to.page()) {
            prop_assert_eq!(now, before);
        } else {
            prop_assert_eq!(&now.route, &to);
            prop_assert_ne!(now, before);
        }
        if other != to.page() && !desktop(&desk).around(&other).is_empty() {
            prop_assert_eq!(plain(&desk, &other), was);
        }
    }

    /// The link a page has to itself is how it is read, also where it says nothing more.
    #[test]
    fn a_page_s_own_link_is_how_it_is_read(walk in walk(), to in link(), then in link()) {
        let mut desk = walked(&walk);
        step(&mut desk, &Does::Opens(to));
        let then = match Route::parse(&then) {
            then if then.page() == focused(&desk) => then,
            _ => Route::from(focused(&desk)),
        };
        step(&mut desk, &Does::Turns(then.href()));
        prop_assert_eq!(plain(&desk, &focused(&desk)).route, then);
    }

    /// A page that is not open is read as its plain link says.
    #[test]
    fn a_closed_page_forgets_how_it_was_read(walk in walk(), page in link()) {
        let desk = walked(&walk);
        let page = Route::parse(&page).page();
        if desktop(&desk).around(&page).is_empty() {
            prop_assert_eq!(plain(&desk, &page), Asked { route: Route::from(page.clone()), nth: 0 });
        }
    }

    /// What the device keeps opens again as it stood.
    #[test]
    fn a_kept_desk_opens_as_it_was(walk in walk()) {
        let desk = walked(&walk);
        let kept = desk.kept().expect("a desk is kept");
        let again = Desk::open(Some(&kept), "/");
        prop_assert_eq!(desktop(&again), desktop(&desk));
        for page in desktop(&desk).windows().flat_map(|w| desktop(&desk).around(w)) {
            prop_assert_eq!(plain(&again, &page), plain(&desk, &page));
        }
    }

    /// An address kept from before the windows opens the page before its `~`.
    #[test]
    fn an_old_address_opens_its_page(page in link(), tree in "[|-](!|2|)\\((:|%2F|2%2Ftodo%2Fa\\*|%2Fmail%2Fm|,|\\(|\\)){0,8}\\)?") {
        let mut desk = walked(&[]);
        arrives(&mut desk, &format!("{}~{tree}", address(&page)));
        prop_assert_eq!(focused(&desk), Route::parse(&page).page());
    }
}

/// A desk of before the windows is not read.
#[test]
fn a_desk_kept_before_the_windows_opens_the_todos() {
    let desk = Desk::open(Some(r#"{"tiles":{"panes":[]},"address":"/inbox"}"#), "/");
    assert_eq!(focused(&desk), Page::Todos);
}
