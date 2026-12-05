//! How a move of the tree enters a history of trees.

use super::Tiles;
use super::leaf::Leaf;
use super::node::{Fit, Node};
use super::page::Page;
use super::tree::Tree;

/// A history takes a move as a new entry or reads its current entry again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Push,
    Replace,
}

/// `Replace` where `to` holds the pages of `from` in the same shapes, and differs only in which
/// child a `Fits` node has focused, in shares, or in which leaf holds which page. `Push` where
/// a page comes or goes, and where the focused child of a `Never` node changes, as a switch of
/// workspace does.
#[must_use]
pub fn entry<P: Page>(from: &Tiles<P>, to: &Tiles<P>) -> Entry {
    if alike(&from.root, &to.root) && same_pages(leaves(&from.root), leaves(&to.root)) {
        Entry::Replace
    } else {
        Entry::Push
    }
}

fn alike<P>(a: &Node<Leaf<P>>, b: &Node<Leaf<P>>) -> bool {
    a.axis == b.axis
        && a.fit == b.fit
        && a.len() == b.len()
        && (a.fit == Fit::Fits || a.index() == b.index())
        && a.parts()
            .zip(b.parts())
            .all(|(x, y)| match (&x.tree, &y.tree) {
                (Tree::Leaf(_), Tree::Leaf(_)) => true,
                (Tree::Node(m), Tree::Node(n)) => alike(m, n),
                (Tree::Leaf(_), Tree::Node(_)) | (Tree::Node(_), Tree::Leaf(_)) => false,
            })
}

fn same_pages<P: Page>(a: Vec<&Leaf<P>>, b: Vec<&Leaf<P>>) -> bool {
    let mut rest: Vec<&P> = b.into_iter().map(Leaf::page).collect();
    a.len() == rest.len()
        && a.into_iter().all(|l| {
            rest.iter()
                .position(|p| *p == l.page())
                .map(|i| rest.swap_remove(i))
                .is_some()
        })
}

fn leaves<P>(n: &Node<Leaf<P>>) -> Vec<&Leaf<P>> {
    n.parts().flat_map(|p| p.tree.leaves()).collect()
}
