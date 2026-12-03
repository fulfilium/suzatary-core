//! The order a drawing keeps running pages in: each page once, the drawn first, the hidden
//! bounded and drawn last, a page never mounted let go.

use proptest::prelude::*;
use tiles::{Fate, Running, Wanted, kept};

fn mounted(key: u64, page: u8, seen: u64) -> Running<u8> {
    Running::Mounted { key, page, seen }
}

fn want(key: u64, page: u8) -> Wanted<u8> {
    Wanted { key, page }
}

/// The pages running, the leaves drawn, those behind, and how many of those a host keeps.
type Drawing = (Vec<Running<u8>>, Vec<Wanted<u8>>, Vec<Wanted<u8>>, usize);

/// Distinct pages running, as a tree holds a page once, and leaves of fresh keys over the same
/// pages.
fn drawing() -> impl Strategy<Value = Drawing> {
    let running = prop::collection::btree_set(0..16u8, 0..12).prop_flat_map(|pages| {
        let n = pages.len();
        (
            Just(pages),
            prop::collection::vec((0..100u64, 0..1000u64, prop::bool::weighted(0.9)), n),
        )
            .prop_map(|(pages, each)| {
                pages
                    .into_iter()
                    .zip(each)
                    .map(|(page, (key, seen, up))| {
                        if up {
                            mounted(key, page, seen)
                        } else {
                            Running::Waiting
                        }
                    })
                    .collect::<Vec<_>>()
            })
    });
    (
        running,
        prop::collection::vec(0..16u8, 1..4),
        prop::collection::vec(0..16u8, 0..30),
        0..12usize,
    )
        .prop_map(|(running, tiles, behind, keep)| {
            let tiles: Vec<_> = tiles
                .into_iter()
                .enumerate()
                .map(|(i, p)| want(100 + i as u64, p))
                .collect();
            let behind = behind
                .into_iter()
                .enumerate()
                .map(|(i, p)| want(200 + i as u64, p))
                .collect();
            (running, tiles, behind, keep)
        })
}

fn page(r: &Running<u8>) -> Option<(u8, u64)> {
    match r {
        Running::Waiting => None,
        Running::Mounted { page, seen, .. } => Some((*page, *seen)),
    }
}

proptest! {
    #[test]
    fn each_page_is_drawn_hidden_or_let_go_once((running, tiles, behind, keep) in drawing()) {
        let fates = kept(&running, &tiles, &behind, keep);
        prop_assert_eq!(fates.len(), running.len());
        let mut leaves: Vec<Fate> = fates.iter().copied().filter(|f| *f != Fate::Gone).collect();
        leaves.sort_by_key(|f| format!("{f:?}"));
        leaves.dedup();
        prop_assert_eq!(leaves.len(), fates.iter().filter(|f| **f != Fate::Gone).count(), "a leaf keeps one page");
        prop_assert!(fates.iter().filter(|f| matches!(f, Fate::Hidden(_))).count() <= keep);
        for (r, f) in running.iter().zip(&fates) {
            match (*f, page(r)) {
                (Fate::Gone, _) => {}
                (_, None) => prop_assert!(false, "a page never mounted is kept"),
                (Fate::Drawn(j), Some((p, _))) => prop_assert_eq!(tiles[j].page, p),
                (Fate::Hidden(j), Some((p, _))) => prop_assert_eq!(behind[j].page, p),
            }
        }
        // A drawn leaf whose page runs, mounted, takes it.
        for (j, w) in tiles.iter().enumerate() {
            if !fates.contains(&Fate::Drawn(j)) {
                let others = running.iter().zip(&fates).filter(|(_, f)| !matches!(f, Fate::Drawn(_)));
                prop_assert!(!others.into_iter().any(|(r, _)| page(r).is_some_and(|(p, _)| p == w.page)), "{} runs but is not drawn", w.page);
            }
        }
        // A mounted page let go that a leaf behind would hold was drawn no later than each hidden.
        let hidden: Vec<u64> = running.iter().zip(&fates).filter(|(_, f)| matches!(f, Fate::Hidden(_))).filter_map(|(r, _)| page(r).map(|(_, s)| s)).collect();
        if hidden.len() == keep {
            let least = hidden.iter().copied().min().unwrap_or(u64::MAX);
            for (r, f) in running.iter().zip(&fates) {
                if let (Fate::Gone, Some((p, seen))) = (*f, page(r))
                    && behind.iter().any(|w| w.page == p)
                {
                    prop_assert!(seen <= least, "{seen} let go before {least}");
                }
            }
        }
    }
}

#[test]
fn a_page_drawn_is_never_let_go_for_a_page_held_behind() {
    let fates = kept(&[mounted(1, 0, 1)], &[want(7, 0)], &[want(8, 0)], 10);
    assert_eq!(fates, [Fate::Drawn(0)]);
}

#[test]
fn of_two_leaves_of_one_page_each_running_page_goes_to_the_leaf_it_drew_last() {
    let fates = kept(
        &[mounted(3, 0, 1), mounted(4, 0, 2)],
        &[want(4, 0)],
        &[want(3, 0)],
        10,
    );
    assert_eq!(fates, [Fate::Hidden(0), Fate::Drawn(0)]);
}

#[test]
fn a_page_never_mounted_is_let_go_so_it_is_made_again() {
    let waiting = [Running::Waiting];
    assert_eq!(kept(&waiting, &[], &[want(1, 0)], 10), [Fate::Gone]);
    assert_eq!(kept(&waiting, &[want(1, 0)], &[], 10), [Fate::Gone]);
}
