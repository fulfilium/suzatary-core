//! The app's route as the layout's page: every hash a person has keeps its meaning. The hashes are
//! every route's print, drawn over every variant, and strings near them. `hashes.json` lists what
//! hashes print as; `links.json` is frozen: the links the TypeScript parser of 2.1.304 printed
//! (its list, the scenes' addresses and the Android app's), each with the route it read, which
//! exist in bookmarks, notifications and older builds. As in the generated half of `hashes.json`,
//! a link whose text or route spells a letter or a byte past ASCII as an escape is left out: the
//! published tree refuses a file of many, and `hashes.json`'s hand-written cases hold them. The
//! links with a `ref=`, which no page reads any more, are in `hashes.json`: each opens its page.

use proptest::prelude::*;
use suzatary_pages::route::Route;
use suzatary_pages::settings::Section;
use tiles::{Address, Home, Policy, Px, Viewport};

/// A word with bytes that need escaping, and some that are malformed escapes.
fn word() -> impl Strategy<Value = String> {
    let piece = "[a-z0-9]{0,3}|%2F|%E2%80%94|%ZZ|%|%\\+1|%-1|\\+|thread|memory|new|-|,|\\.|~|\\(|\\||!|'|\\*|/|\\?|&|=|—";
    prop::collection::vec(piece, 0..4).prop_map(|p| p.concat())
}

/// Every variant, by `variant`'s exhaustive match.
fn route() -> impl Strategy<Value = Route> {
    let w = word;
    let words = || prop::collection::vec(word(), 0..3);
    prop_oneof![
        Just(Route::Todos),
        (w(), w()).prop_map(|(text, title)| Route::Add { text, title }),
        w().prop_map(|id| Route::Todo { id }),
        w().prop_map(|open| Route::Typst { open }),
        prop::option::of(w()).prop_map(|open| Route::Inbox { open }),
        (w(), w()).prop_map(|(query, account)| Route::Mail { query, account }),
        w().prop_map(|id| Route::Message { id }),
        w().prop_map(|id| Route::Thread { id }),
        Just(Route::About),
        Just(Route::Settings { at: Section::Top }),
        Just(Route::Settings {
            at: Section::Device
        }),
        Just(Route::Briefings),
        w().prop_map(|date| Route::Briefing { date }),
        w().prop_map(|date| Route::Calendar { date }),
        words().prop_map(|topics| Route::Secretary { topics }),
        Just(Route::Memory),
        Just(Route::Conversations),
        (w(), any::<bool>(), prop::option::of(0..=(1u64 << 53) - 1))
            .prop_map(|(id, focus, at)| Route::Conversation { id, focus, at }),
        Just(Route::Aside),
        w().prop_map(|about| Route::Talk { about }),
        w().prop_map(|hash| Route::Unknown { hash }),
    ]
}

/// A variant added to `Route` stops this match from compiling: the reminder to draw it in `route`.
#[test]
fn every_variant_is_drawn() {
    let variant = |r: &Route| match r {
        Route::Todos
        | Route::Add { .. }
        | Route::Todo { .. }
        | Route::Typst { .. }
        | Route::Inbox { .. }
        | Route::Mail { .. }
        | Route::Message { .. }
        | Route::Thread { .. }
        | Route::About
        | Route::Settings { .. }
        | Route::Briefings
        | Route::Briefing { .. }
        | Route::Calendar { .. }
        | Route::Secretary { .. }
        | Route::Memory
        | Route::Conversations
        | Route::Conversation { .. }
        | Route::Aside
        | Route::Talk { .. }
        | Route::Unknown { .. } => (),
    };
    Route::applications().iter().for_each(variant);
}

/// A route's print, the same print cut or extended, or a string of its own.
pub(super) fn hash() -> impl Strategy<Value = String> {
    prop_oneof![
        route().prop_map(|r| r.href()),
        (route(), word()).prop_map(|(r, w)| format!("{}{w}", r.href())),
        (route(), 0usize..12).prop_map(|(r, n)| r.href().chars().take(n).collect()),
        word(),
    ]
}

/// Any room, down to nothing tall: height takes no tile away.
pub(super) fn viewport() -> impl Strategy<Value = Viewport> {
    (200u32..2400, 0u32..1600).prop_map(|(w, h)| Viewport { w: Px(w), h: Px(h) })
}

#[derive(serde::Deserialize)]
struct Pair {
    hash: String,
    href: String,
}

fn shared() -> Vec<Pair> {
    serde_json::from_str(include_str!("../hashes.json")).expect("hashes.json is a list of pairs")
}

/// Each hash of the list prints as its `href`.
#[test]
fn the_shared_hashes_print_as_listed() {
    let wrong: Vec<(String, String, String)> = shared()
        .into_iter()
        .filter_map(|p| {
            let got = Route::parse(&p.hash).href();
            (got != p.href).then_some((p.hash, p.href, got))
        })
        .collect();
    assert_eq!(wrong, Vec::new(), "(hash, listed, printed)");
}

#[derive(serde::Deserialize)]
struct Link {
    link: String,
    route: serde_json::Value,
}

/// A link that exists reads as the route it read before, as data, and prints as itself: the
/// grammar has not moved by one byte.
#[test]
fn every_link_that_exists_reads_and_prints_as_it_did() {
    let links: Vec<Link> =
        serde_json::from_str(include_str!("../links.json")).expect("links.json is a list of links");
    assert!(links.len() > 190);
    let moved: Vec<(String, String, serde_json::Value)> = links
        .into_iter()
        .filter_map(|l| {
            let r = Route::parse(&l.link);
            let read = serde_json::to_value(&r).expect("a route prints");
            (r.href() != l.link || read != l.route).then(|| (l.link, r.href(), read))
        })
        .collect();
    assert_eq!(moved, Vec::new(), "(link, printed, read)");
}

/// The generated half of `hashes.json`: `cargo test -p suzatary-pages --test laws -- --ignored
/// --nocapture draw_shared_hashes` prints it from a fixed seed. A string that escapes a byte past
/// ASCII or a letter is left to the laws above: the published tree refuses a file of many, and the
/// hand-written cases take such a decode through both parsers.
#[test]
#[ignore = "prints the generated half of hashes.json"]
fn draw_shared_hashes() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
    let rng = TestRng::from_seed(RngAlgorithm::ChaCha, &[7; 32]);
    let mut runner = TestRunner::new_with_rng(Config::default(), rng);
    let pairs: Vec<serde_json::Value> = (0..200)
        .map(|_| {
            let h = hash().new_tree(&mut runner).expect("a hash").current();
            (Route::parse(&h).href(), h)
        })
        .filter(|(href, h)| !spells(h) && !spells(href))
        .map(|(href, h)| serde_json::json!({ "href": href, "hash": h }))
        .collect();
    println!("{}", serde_json::to_string_pretty(&pairs).expect("JSON"));
}

/// Whether `s` spells a byte past ASCII, or a letter or digit, as a `%` escape.
fn spells(s: &str) -> bool {
    s.as_bytes().windows(3).any(|w| {
        let digit = |c: &u8| char::from(*c).to_digit(16);
        w[0] == b'%'
            && matches!((digit(&w[1]), digit(&w[2])), (Some(hi), Some(lo))
                if hi * 16 + lo >= 0x80 || char::from_u32(hi * 16 + lo).is_some_and(|c| c.is_ascii_alphanumeric()))
    })
}

/// A hash with a `~` before `|`, `-` or `>` is read as an address with a tree, damaged or not, and
/// stands for its head when the tree does not read; one that ends with `~*` is a tree of one page.
/// A route prints none of these: it spells such a `~` as `%7E`.
fn bare(h: &str) -> bool {
    !(["~|", "~-", "~>"].iter().any(|tree| h.contains(tree)) || h.ends_with("~*"))
}

proptest! {
    /// A card or setup step is one place, and its address opens that card on a cold load: the
    /// route it parses to names the same id, whichever of an object name's characters it holds.
    #[test]
    fn a_cards_address_parses_back_to_its_id(id in "[A-Za-z0-9_:/+.=-]{1,24}") {
        prop_assert_eq!(
            Route::parse(&suzatary_pages::places::card_href(&id)),
            Route::Inbox { open: Some(id) }
        );
    }
}

proptest! {
    /// `print` is a section of `parse`: a route parsed from any hash prints as a hash that parses
    /// back to it, so every link the app writes reads as the page it names, to the desk also, whatever
    /// `~` stands in the words of the page.
    #[test]
    fn a_printed_route_parses_back(h in hash()) {
        let r = Route::parse(&h);
        prop_assert_eq!(Route::parse(&r.href()), r.clone());
        prop_assert_eq!(<Route as Address>::parse(&r.print()), Some(r.clone()));
        if !matches!(r, Route::Unknown { .. }) {
            let desk = tiles::parse(&r.print(), &tiles::Desk::new(&Route::Todos, Policy::default()));
            prop_assert_eq!(desk.focused().page(), &r);
        }
    }

    /// A bare hash focuses its route, and the desk prints as the same bare hash.
    #[test]
    fn a_bare_hash_is_its_own_address(h in hash().prop_filter("bare", |h| bare(h))) {
        let r = Route::parse(&h);
        let desk = tiles::parse(h.trim_start_matches('#'), &tiles::Desk::new(&Route::Todos, Policy::default()));
        prop_assert_eq!(desk.focused().page(), &r);
        prop_assert_eq!(tiles::print(&desk), r.print());
    }

    /// Every route's `home` chain ends at an application, in as many steps as a path holds pages after
    /// its first.
    #[test]
    fn every_chain_ends_at_an_application(h in hash()) {
        let r = Route::parse(&h);
        let ends = (0..Policy::default().more().get()).fold(r.clone(), |at, _| at.home());
        prop_assert!(Route::applications().contains(&ends), "{:?} ends at {:?}", r, ends);
    }
}

/// A page a link opens: any hash, or often one of the pages that stand beside one another.
pub(super) fn link() -> impl Strategy<Value = String> {
    prop_oneof![
        1 => hash(),
        2 => prop::sample::select(vec!["#/todo/a", "#/todo/b", "#/mail/m", "#/mail/thread/t", "#/secretary/c", "#/briefings/2026-01-02", "#/inbox"]).prop_map(str::to_owned),
    ]
}
