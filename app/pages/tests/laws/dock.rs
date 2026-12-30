//! The secretary held beside the pages is erased by its absence: whatever the shell says of it,
//! a person's pages, their order, the focus among them, the address and the pages each divider stands between are
//! those of the same acts with the secretary never said.

use proptest::prelude::*;
use proptest::sample::Index;
use proptest::strategy::ValueTree;
use suzatary_pages::desk::{Dock, Model};
use tileshost::{Pinned, Pull};

use super::desk::Host;
use suzatary_pages::route::Route;
use tiles::{Act, Dir, Leaf, Page, Pin, Px, Tiles, Viewport};

/// The shell's say on the secretary.
#[derive(Debug, Clone)]
enum Say {
    Absent,
    Held(String),
}

fn tell(desk: &mut Model, s: &Say) {
    desk.dock(match s {
        Say::Absent => Dock::Absent,
        Say::Held(about) => Dock::Held {
            about: about.clone(),
        },
    });
}

/// A person's act, or the shell's say. An act in the secretary's own tile is made in the world
/// without it from the free leaf before it.
#[derive(Debug, Clone)]
enum Step {
    /// A link followed in the tile of the person's page at the index.
    Open(Index, String),
    /// A link followed in the tile of a page of any workspace, by its place among them all.
    OpenAny(Index, String),
    /// A link followed in the secretary's tile.
    OpenInAside(String),
    /// A crumb taken to the person's page at the index.
    Focus(Index),
    /// The secretary's crumb taken.
    FocusAside,
    /// Back, or Forward, to an address the run went through.
    Back(Index),
    /// A page of any workspace focused, its tree kept: the bar's visit and a crumb's return.
    Visit(Index),
    /// A tree address typed.
    Typed(String),
    /// The divider between two of the person's pages, the one at the index, dragged.
    Pull(Index, Index),
    /// The divider beside the secretary dragged: a line no tree without it has.
    PullAside(Index),
    /// A crumb taken, by its place in a drawing of a room of the width at the index.
    Crumb(Index, Index),
    /// Show where the secretary stands behind the drawn pages: the host goes to `Pinned::Behind`'s
    /// address.
    Show,
    /// Hide where the secretary has the focus: the host goes to `Pinned::Drawn`'s address without it.
    Hide,
    Say(Say),
}

/// The rooms crumbs are read at: a phone's, and a window that draws two tiles.
const ROOMS: [Viewport; 2] = [
    Viewport {
        w: Px(400),
        h: Px(800),
    },
    Viewport {
        w: Px(900),
        h: Px(800),
    },
];

fn about() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "",
        "todo:life/a",
        "todo:life/b",
        "mail:m",
        "proposal:default/1",
    ])
    .prop_map(str::to_owned)
}

fn say() -> impl Strategy<Value = Say> {
    prop_oneof![1 => Just(Say::Absent), 3 => about().prop_map(Say::Held)]
}

fn link() -> impl Strategy<Value = String> {
    prop_oneof![
        6 => prop::sample::select(vec![
            "#/todo/a", "#/todo/b", "#/todo/c", "#/todo/d", "#/todo/e", "#/mail/m",
            "#/mail/thread/t", "#/secretary/c", "#/briefings/2026-01-02", "#/inbox", "#/",
        ]).prop_map(str::to_owned),
        1 => about().prop_map(|about| Route::Aside { about }.href()),
    ]
}

/// A tree act a typed address is made by: nested nodes, nodes down and tabs among them.
#[derive(Debug, Clone)]
enum Made {
    Open(String),
    /// A leaf of any workspace focused, by its place among them all.
    Switch(Index),
    Below(String),
    Close,
    Focus(Index),
    Move(Dir),
}

fn made() -> impl Strategy<Value = Made> {
    let free = || {
        prop::sample::select(vec![
            "#/todo/a",
            "#/todo/b",
            "#/todo/c",
            "#/mail/m",
            "#/mail/thread/t",
            "#/inbox",
            "#/secretary/c",
            "#/briefings/2026-01-02",
        ])
        .prop_map(str::to_owned)
    };
    let dir = prop_oneof![
        Just(Dir::Left),
        Just(Dir::Right),
        Just(Dir::Up),
        Just(Dir::Down)
    ];
    prop_oneof![
        3 => free().prop_map(Made::Open),
        2 => free().prop_map(Made::Below),
        1 => Just(Made::Close),
        2 => any::<Index>().prop_map(Made::Focus),
        1 => any::<Index>().prop_map(Made::Switch),
        1 => dir.prop_map(Made::Move),
    ]
}

fn typed() -> impl Strategy<Value = String> {
    prop::collection::vec(made(), 0..8).prop_map(|acts| {
        let desk = Model::new().expect("the destinations are a home");
        let t = acts.into_iter().fold(desk.tiles().clone(), |t, m| {
            let a = match m {
                Made::Open(h) => return tiles::follow(t, Route::parse(&h)),
                Made::Below(h) => Act::Below(Route::parse(&h)),
                Made::Close => Act::Close,
                Made::Focus(i) => {
                    let ids: Vec<_> = t.root().focus.leaves().iter().map(|l| l.id()).collect();
                    Act::Focus(ids[i.index(ids.len())])
                }
                Made::Switch(i) => {
                    let ids: Vec<_> = t
                        .root()
                        .iter()
                        .flat_map(|p| p.leaves())
                        .map(Leaf::id)
                        .collect();
                    Act::Focus(ids[i.index(ids.len())])
                }
                Made::Move(d) => Act::Move(d),
            };
            tiles::act(t, a)
        });
        format!("#{}", tiles::print(&t))
    })
}

/// A typed address holding the secretary: bare, alone in its workspace, and in a node down.
fn typed_aside() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "#/aside/todo%3Alife%2Fa",
        "#/aside/mail%3Aabcdef12",
        "#/aside/proposal%3Adefault%2F1",
        "#/aside",
        "#/aside/todo%3Alife%2Fa~|!(*,,,,,,,)",
        "#/aside/todo%3Alife%2Fa~|!(-(%2Ftodo%2Fa,*),,,,,,,)",
        "#/aside~|!(|(%2F,%2Ftodo%2Fb,*),,,,,,,)",
    ])
    .prop_map(str::to_owned)
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => (any::<Index>(), link()).prop_map(|(i, h)| Step::Open(i, h)),
        2 => link().prop_map(Step::OpenInAside),
        2 => any::<Index>().prop_map(Step::Focus),
        1 => Just(Step::FocusAside),
        2 => any::<Index>().prop_map(Step::Back),
        2 => any::<Index>().prop_map(Step::Visit),
        1 => typed().prop_map(Step::Typed),
        1 => typed_aside().prop_map(Step::Typed),
        2 => (any::<Index>(), link()).prop_map(|(i, h)| Step::OpenAny(i, h)),
        1 => any::<Index>().prop_map(Step::PullAside),
        3 => (any::<Index>(), any::<Index>()).prop_map(|(i, w)| Step::Crumb(i, w)),
        1 => Just(Step::Show),
        1 => Just(Step::Hide),
        2 => (any::<Index>(), any::<Index>()).prop_map(|(i, to)| Step::Pull(i, to)),
        5 => say().prop_map(Step::Say),
    ]
}

fn workspace(t: &Tiles<Route>) -> Vec<&Leaf<Route>> {
    t.root().focus.leaves()
}

fn free(t: &Tiles<Route>) -> Vec<&Leaf<Route>> {
    workspace(t)
        .into_iter()
        .filter(|l| l.page().pin() == Pin::Free)
        .collect()
}

fn pinned(t: &Tiles<Route>) -> Option<&Leaf<Route>> {
    workspace(t)
        .into_iter()
        .find(|l| l.page().pin() == Pin::Pinned)
}

/// The tree with every focused secretary closed, the focus on the page before it.
fn released(t: &Tiles<Route>) -> Tiles<Route> {
    let close = |t: Tiles<Route>, l: &Leaf<Route>| match l.page().pin() {
        Pin::Pinned => tiles::act(tiles::act(t, Act::Focus(l.id())), Act::Close),
        Pin::Free => t,
    };
    // Every other workspace's focused secretary first, the person's place in each kept.
    let here = t.root().index();
    let others: Vec<Leaf<Route>> = t
        .root()
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != here)
        .map(|(_, p)| p.focused().clone())
        .collect();
    let r = others.iter().fold(t.clone(), close);
    match t.focused().page().pin() {
        Pin::Pinned => close(r, t.focused()),
        Pin::Free => tiles::act(r, Act::Focus(t.focused().id())),
    }
}

/// Where the focus stands among the person's pages: the focused one, or, in the secretary, the
/// page before it.
fn focus(t: &Tiles<Route>) -> Option<usize> {
    let r = released(t);
    let at = r.focused().id();
    free(&r).iter().position(|l| l.id() == at)
}

/// The tree the address of `t` focused on `id` prints, as a crumb's address is made.
fn focused_on(t: &Tiles<Route>, id: tiles::Id) -> String {
    format!("#{}", tiles::print(&tiles::act(t.clone(), Act::Focus(id))))
}

const WIDE: Viewport = Viewport {
    w: Px(4000),
    h: Px(1200),
};

/// A divider between two tiles: their pages either side, its place, and the first and last
/// place it may be drawn at.
#[derive(Debug, Clone)]
struct Divider {
    before: String,
    after: String,
    from: u32,
    to: u32,
}

fn lines(desk: &Model) -> Vec<Divider> {
    let d = desk.drawing(WIDE).drawing;
    let href = |k: u64| {
        d.tiles
            .iter()
            .find(|t| t.key == k)
            .map(|t| t.leaf.href().to_owned())
            .unwrap_or_default()
    };
    d.dividers
        .iter()
        .map(|l| Divider {
            before: href(l.before),
            after: href(l.after),
            from: l.from,
            to: l.to,
        })
        .collect()
}

fn aside(href: &str) -> bool {
    matches!(Route::parse(href), Route::Aside { .. })
}

/// The dividers between two of a person's pages on a room that draws every tile.
fn dividers(desk: &Model) -> Vec<Divider> {
    let mut all = lines(desk);
    all.retain(|d| !aside(&d.before) && !aside(&d.after));
    all
}

/// What a person sees of their own: each workspace's pages, the focused workspace, the focus
/// among its pages, the address and the pages each divider stands between. Where one stands is
/// left out: a held secretary takes part of the row.
type Seen = (
    Vec<Vec<Route>>,
    usize,
    Option<usize>,
    String,
    Vec<(String, String)>,
);

fn seen(desk: &Model) -> Seen {
    let t = desk.tiles();
    let r = released(t);
    let pages = r
        .root()
        .iter()
        .map(|p| {
            p.leaves()
                .into_iter()
                .filter(|l| l.page().pin() == Pin::Free)
                .map(|l| l.page().clone())
                .collect()
        })
        .collect();
    let address = format!("#{}", tiles::print(&tiles::act(r.clone(), Act::Release)));
    let places = dividers(desk)
        .into_iter()
        .map(|d| (d.before, d.after))
        .collect();
    (pages, r.root().index(), focus(t), address, places)
}

fn key(l: &Leaf<Route>) -> u32 {
    u32::try_from(l.id().key()).expect("a run's keys are small")
}

fn keys_of(desk: &Model, before: &str, after: &str) -> Option<(u32, u32)> {
    let d = desk.drawing(WIDE).drawing;
    let k = |h: &str| d.tiles.iter().find(|t| t.leaf.href() == h).map(|t| t.key);
    let line = d
        .dividers
        .iter()
        .find(|l| Some(l.before) == k(before) && Some(l.after) == k(after))?;
    Some((
        u32::try_from(line.before).ok()?,
        u32::try_from(line.after).ok()?,
    ))
}

/// The free leaf at `i` among `leaves`, none where there is none.
fn at<'t>(leaves: &[&'t Leaf<Route>], i: Index) -> Option<&'t Leaf<Route>> {
    (!leaves.is_empty()).then(|| leaves[i.index(leaves.len())])
}

/// Every free leaf of every workspace, the workspaces in order.
fn every(t: &Tiles<Route>) -> Vec<&Leaf<Route>> {
    t.root()
        .iter()
        .flat_map(|p| p.leaves())
        .filter(|l| l.page().pin() == Pin::Free)
        .collect()
}

/// The free leaf before the secretary in `said`, at its place among `bare`'s free leaves: what a
/// focus on the secretary is in the world without it, where that world holds none.
fn before_aside(said: &Tiles<Route>, bare: &Model) -> Option<String> {
    // Where the world without the say holds a secretary of the person's own, the act is the same.
    if let Some(own) = pinned(bare.tiles()) {
        return Some(focused_on(bare.tiles(), own.id()));
    }
    let a = pinned(said)?.id();
    let on = tiles::act(said.clone(), Act::Focus(a));
    let b = free(bare.tiles());
    let to = b.get(focus(&on)?.min(b.len().checked_sub(1)?))?;
    Some(focused_on(bare.tiles(), to.id()))
}

/// The address a focused secretary drawn alone is hidden to, where it is.
fn hidden(desk: &Model) -> Option<String> {
    match (
        desk.tiles().focused().page().pin(),
        desk.drawing(ROOMS[0]).drawing.pinned,
    ) {
        (Pin::Pinned, Pinned::Drawn { without, .. }) => Some(without),
        (Pin::Pinned | Pin::Free, Pinned::Drawn { .. } | Pinned::Behind { .. } | Pinned::None) => {
            None
        }
    }
}

/// A crumb of `said`'s drawing at the room at `w` taken, and the same page focused in `bare`.
fn crumb(said: &mut Model, bare: &mut Model, i: Index, w: Index) {
    let room = ROOMS[w.index(ROOMS.len())];
    let crumbs: Vec<_> = said
        .drawing(room)
        .drawing
        .rows
        .into_iter()
        .flat_map(|r| r.crumbs)
        .collect();
    if crumbs.is_empty() {
        return;
    }
    let c = &crumbs[i.index(crumbs.len())];
    let to_b = match Route::parse(c.leaf.href()) {
        Route::Aside { .. } => before_aside(said.tiles(), bare),
        page => {
            let named: Vec<_> = free(bare.tiles())
                .into_iter()
                .filter(|l| *l.page() == page)
                .collect();
            match named.as_slice() {
                [l] => Some(focused_on(bare.tiles(), l.id())),
                _ => None,
            }
        }
    };
    if let Some(to_b) = to_b {
        said.go(&c.to);
        bare.go(&to_b);
    }
}

/// The divider between two of the person's pages, the one at `i`, dragged in both worlds to a
/// place both may draw it at.
fn pull(said: &mut Model, bare: &mut Model, i: Index, to: Index) {
    let theirs = dividers(bare);
    if theirs.is_empty() {
        return;
    }
    let b = &theirs[i.index(theirs.len())];
    let found = dividers(said)
        .into_iter()
        .find(|s| (&s.before, &s.after) == (&b.before, &b.after));
    let (Some(s), Some(sk), Some(bk)) = (
        found,
        keys_of(said, &b.before, &b.after),
        keys_of(bare, &b.before, &b.after),
    ) else {
        return;
    };
    let (from, last) = (s.from.max(b.from), s.to.min(b.to));
    let Ok(span) = usize::try_from(last.saturating_sub(from)) else {
        return;
    };
    let at = from + u32::try_from(to.index(span + 1)).expect("a span of the room");
    let by = Pull::To {
        at: i32::try_from(at).expect("a place in the room"),
    };
    said.pull(sk.0, sk.1, by);
    bare.pull(bk.0, bk.1, by);
}

/// The divider beside the secretary dragged, in the world that holds it alone.
fn pull_aside(said: &mut Model, to: Index) {
    let Some(l) = lines(said)
        .into_iter()
        .find(|l| aside(&l.before) || aside(&l.after))
    else {
        return;
    };
    let Some((before, after)) = keys_of(said, &l.before, &l.after) else {
        return;
    };
    let Ok(span) = usize::try_from(l.to.saturating_sub(l.from)) else {
        return;
    };
    let at = l.from + u32::try_from(to.index(span + 1)).expect("a span of the room");
    let at = i32::try_from(at).expect("a place in the room");
    said.pull(before, after, Pull::To { at });
}

/// One step in both worlds: `said` with the say, `bare` with none.
fn both(said: &mut Model, bare: &mut Model, history: &mut Vec<(String, String)>, step: &Step) {
    match step {
        Step::Open(i, h) => {
            if let (Some(s), Some(b)) = (at(&free(said.tiles()), *i), at(&free(bare.tiles()), *i)) {
                let (ks, kb) = (key(s), key(b));
                said.open(ks, h);
                bare.open(kb, h);
            }
        }
        Step::OpenAny(i, h) => {
            if let (Some(s), Some(b)) = (at(&every(said.tiles()), *i), at(&every(bare.tiles()), *i))
            {
                let (ks, kb) = (key(s), key(b));
                said.open(ks, h);
                bare.open(kb, h);
            }
        }
        Step::OpenInAside(h) => {
            let Some(a) = pinned(said.tiles()).map(key) else {
                return;
            };
            let on = tiles::act(
                said.tiles().clone(),
                Act::Focus(
                    pinned(said.tiles()).map_or_else(|| said.tiles().focused().id(), Leaf::id),
                ),
            );
            let b = free(bare.tiles());
            if let Some(from) = focus(&on).and_then(|k| b.get(k.min(b.len().saturating_sub(1)))) {
                let kb = key(from);
                said.open(a, h);
                bare.open(kb, h);
            }
        }
        Step::Focus(i) => {
            if let (Some(s), Some(b)) = (at(&free(said.tiles()), *i), at(&free(bare.tiles()), *i)) {
                let (to_s, to_b) = (
                    focused_on(said.tiles(), s.id()),
                    focused_on(bare.tiles(), b.id()),
                );
                said.go(&to_s);
                bare.go(&to_b);
            }
        }
        Step::FocusAside => {
            if let (Some(a), Some(to_b)) = (
                pinned(said.tiles()).map(Leaf::id),
                before_aside(said.tiles(), bare),
            ) {
                said.go(&focused_on(said.tiles(), a));
                bare.go(&to_b);
            }
        }
        Step::Show => {
            if let (Pinned::Behind { to }, Some(to_b)) = (
                said.drawing(ROOMS[0]).drawing.pinned,
                before_aside(said.tiles(), bare),
            ) {
                said.go(&to);
                bare.go(&to_b);
            }
        }
        Step::Hide => {
            for desk in [&mut *said, &mut *bare] {
                if let Some(without) = hidden(desk) {
                    desk.go(&without);
                }
            }
        }
        Step::Crumb(i, w) => crumb(said, bare, *i, *w),
        Step::Visit(i) => {
            if let (Some(s), Some(b)) = (at(&every(said.tiles()), *i), at(&every(bare.tiles()), *i))
            {
                let (to_s, to_b) = (
                    focused_on(said.tiles(), s.id()),
                    focused_on(bare.tiles(), b.id()),
                );
                said.go(&to_s);
                bare.go(&to_b);
            }
        }
        Step::Back(i) => {
            let (s, b) = history[i.index(history.len())].clone();
            said.go(&s);
            bare.go(&b);
        }
        Step::Typed(s) => {
            said.go(s);
            bare.go(s);
        }
        Step::Pull(i, to) => pull(said, bare, *i, *to),
        Step::PullAside(to) => pull_aside(said, *to),
        Step::Say(s) => tell(said, s),
    }
    history.push((said.address(), bare.address()));
}

/// One run of the erasure law from the address `first` over `steps`: the steps taken with a held
/// secretary, and all steps.
fn erased(first: &str, steps: &[Step]) -> Result<(u32, u32), TestCaseError> {
    let mut said = Model::new().expect("the destinations are a home");
    let mut bare = Model::new().expect("the destinations are a home");
    let mut say = Say::Absent;
    said.go(first);
    bare.go(first);
    let mut history = vec![(said.address(), bare.address())];
    let (mut held_steps, mut all_steps) = (0, 0);
    for s in steps {
        let was = said.tiles().focused().clone();
        both(&mut said, &mut bare, &mut history, s);
        if let Step::Say(now) = s {
            say = now.clone();
            if was.page().pin() == Pin::Pinned {
                prop_assert_eq!(
                    said.tiles().focused(),
                    &was,
                    "a say moved a focused secretary"
                );
            }
        }
        all_steps += 1;
        if let (Say::Held(about), Pin::Free) = (&say, said.tiles().focused().page().pin()) {
            held_steps += 1;
            prop_assert_eq!(
                pinned(said.tiles()).map(Leaf::page),
                Some(&Route::Aside {
                    about: about.clone()
                }),
                "the say's secretary stands at the end"
            );
        }
        prop_assert_eq!(seen(&said), seen(&bare), "after {:?}", s);
        prop_assert!(said.tiles().check().is_ok());
        let mut cold = Model::new().expect("the destinations are a home");
        tell(&mut cold, &say);
        cold.go(&said.address());
        prop_assert_eq!(
            tiles::print(cold.tiles()),
            tiles::print(said.tiles()),
            "a cold read of {}",
            said.address()
        );
    }
    Ok((held_steps, all_steps))
}

/// Erasure: over any acts of a person interleaved with any says, what the person sees of their own
/// pages is what they see with the secretary never said; under `Held`, with the focus on a page of
/// theirs, the secretary said is the focused workspace's end; a say leaves a focused secretary,
/// and its page, where they stand; a desk that reads the address cold, told the same, holds the
/// same tree. Crumbs, Show and Hide are the host's acts on the addresses the drawing names. The
/// law reaches a held secretary in at least a fifth of its steps.
#[test]
fn the_secretary_is_erased_by_its_absence() {
    let config = ProptestConfig {
        source_file: Some(file!()),
        ..ProptestConfig::default()
    };
    let total = config.cases;
    let mut runner = proptest::test_runner::TestRunner::new(config);
    let (held_steps, all_steps) = (std::cell::Cell::new(0u32), std::cell::Cell::new(0u32));
    let result = runner.run(
        &(typed(), prop::collection::vec(step(), 1..14)),
        |(first, steps)| {
            let (held, all) = erased(&first, &steps)?;
            held_steps.set(held_steps.get() + held);
            all_steps.set(all_steps.get() + all);
            Ok(())
        },
    );
    result.expect("the secretary is erased by its absence");
    let (held, all) = (held_steps.get(), all_steps.get());
    eprintln!("erasure: {held} of {all} steps with a held secretary, over {total} runs");
    assert!(held * 5 >= all, "{held} of {all}");
}

/// The index at the front of every list: the value an `Index` shrinks to.
fn front() -> Index {
    let mut tree = any::<Index>()
        .new_tree(&mut proptest::test_runner::TestRunner::deterministic())
        .expect("an index is drawn");
    while tree.simplify() {}
    tree.current()
}

/// A counterexample of an older desk, kept: a page typed with an odd tree tail, the secretary
/// shown behind it, a link followed in the secretary's tile, then the list opened in the first
/// tile. The desk that was told the secretary kept the typed page beside the list.
#[test]
fn a_page_typed_with_a_tree_tail_is_erased_by_the_secretary() {
    let steps = [
        Step::Typed("#/mail/m~|!(|(%2F,*),,,,,,,)".to_owned()),
        Step::Say(Say::Held(String::new())),
        Step::Show,
        Step::OpenInAside("#/inbox".to_owned()),
        Step::Open(front(), "#/".to_owned()),
    ];
    erased("#/", &steps).expect("the secretary is erased by its absence");
}

/// An address kept from when each pane had a weight, a number before it, opens the pages it
/// held, not its head alone.
#[test]
fn an_address_with_weights_opens_the_pages_it_held() {
    let at = |address: &str| {
        let mut desk = Model::new().expect("the destinations are a home");
        desk.go(address);
        (desk.address(), desk.drawing(WIDE).drawing)
    };
    let old = at("#/mail/m~|!(|(2%2F,3*),,,,,,,)");
    assert_eq!(old, at("#/mail/m~|!(|(%2F,*),,,,,,,)"));
    assert_eq!(old.1.tiles.len(), 2);
    // A `~` of the page's own starts no tree, so its digits stay.
    let (own, _) = at("#/add?text=takes%20~10%20min%20(2%20steps)");
    assert!(own.contains("(2%20steps)"), "{own}");
}

/// A bare secretary address stands beside the page it is about, in that page's workspace, and its
/// Hide lands on that page; the whole conversation's lands on its workspace's home.
#[test]
fn a_bare_secretary_hides_to_the_page_it_is_about() {
    for (bare, workspace, lands) in [
        ("#/aside/todo%3Alife%2Fa", "#/", "#/todo/a"),
        ("#/aside/mail%3Aabcdef12", "#/mail", "#/mail/abcdef12"),
        ("#/aside/proposal%3Adefault%2F1", "#/inbox", "#/inbox"),
        ("#/aside", "#/", "#/"),
    ] {
        let mut desk = Model::new().expect("the destinations are a home");
        desk.go(bare);
        assert_eq!(
            desk.tiles().workspace().href(),
            workspace,
            "{bare}: its workspace"
        );
        let mut again = Model::new().expect("the destinations are a home");
        again.go(&desk.address());
        assert_eq!(
            again.address(),
            desk.address(),
            "{bare}: read and printed back"
        );
        let without = hidden(&desk).unwrap_or_else(|| panic!("{bare}: its Hide"));
        desk.go(&without);
        assert_eq!(desk.address(), lands, "{bare}: where its Hide lands");
    }
}
