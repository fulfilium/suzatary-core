//! The folds a page keeps: one `Keyed<K, Fold>` of the folds a reader has set, each named by what it is about.
//!
//! A fold nobody has set has no part, and the page says what it reads as. A set fold has a part,
//! which `follow` drops when its key no longer names anything on the page. A key that finds the
//! capacity `N` full has no part, so it reads as unset and a press on it does nothing.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use clocked::{Keyed, Readout, Reset, Runner};
use components::gesture::Events;
use components::{Fold, Press};

pub(crate) struct Folds<K: Ord + Clone, const N: usize> {
    runner: Runner<Events>,
    parts: Keyed<K, Fold, (), N>,
}

impl<K: Ord + Clone, const N: usize> Folds<K, N> {
    pub(crate) fn new() -> Self {
        Self {
            runner: Runner::new(Events),
            parts: Keyed::new(|| Fold::Shut, |(), _| Some(())),
        }
    }

    /// The folds that were set, each as it stands.
    pub(crate) fn set_ones(&self) -> BTreeMap<K, Fold> {
        self.parts.reading()
    }

    /// `key` as set, or as `unset` where nobody set it.
    pub(crate) fn of(&self, key: &K, unset: Fold) -> Fold {
        self.set_ones().get(key).copied().unwrap_or(unset)
    }

    /// `key` as `want`; the key is kept from now on.
    pub(crate) fn set(&mut self, key: K, want: Fold) {
        let mut held = self.set_ones();
        if !held.contains_key(&key) {
            held.insert(key.clone(), Fold::Shut);
            self.hold(held.keys().cloned());
        }
        if held.get(&key) != Some(&want) {
            self.runner.step(&mut self.parts, (&(), (key, Press))).ok();
        }
    }

    /// The set folds are exactly `to`.
    pub(crate) fn replace(&mut self, to: impl IntoIterator<Item = (K, Fold)>) {
        self.parts.reset();
        for (key, fold) in to {
            self.set(key, fold);
        }
    }

    /// Keeps the set folds whose key `names` something on the page, and drops the others.
    pub(crate) fn follow(&mut self, names: impl Fn(&K) -> bool) {
        self.hold(self.set_ones().into_keys().filter(|k| names(k)));
    }

    fn hold(&mut self, keys: impl IntoIterator<Item = K>) {
        self.parts.reconcile(keys).ok();
    }
}

impl<K: Ord + Clone, const N: usize> Default for Folds<K, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// A key the restore shelf keeps by its printed form.
impl<K: Ord + Clone + fmt::Display + FromStr, const N: usize> Folds<K, N> {
    /// The open folds, each as its key prints.
    pub(crate) fn open_names(&self) -> Vec<String> {
        self.set_ones()
            .into_iter()
            .filter(|(_, fold)| *fold == Fold::Open)
            .map(|(key, _)| key.to_string())
            .collect()
    }

    /// Opens the folds that `names` print. A name this page does not print belongs to another
    /// part of the page, or to a fold that has gone, and says nothing.
    pub(crate) fn open_named(&mut self, names: &[String]) {
        for key in names.iter().filter_map(|n| n.parse::<K>().ok()) {
            self.set(key, Fold::Open);
        }
    }
}
/// `Keyed` has neither, so a page that prints or copies its model reads the parts.
impl<K: Ord + Clone + fmt::Debug, const N: usize> fmt::Debug for Folds<K, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.set_ones()).finish()
    }
}

impl<K: Ord + Clone, const N: usize> Clone for Folds<K, N> {
    fn clone(&self) -> Self {
        let mut copy = Self::new();
        copy.replace(self.set_ones());
        copy
    }
}

/// `aria-expanded` for a header drawn by hand beside a `Fold`.
pub(crate) fn expanded(fold: Fold) -> &'static str {
    match fold {
        Fold::Shut => "false",
        Fold::Open => "true",
    }
}

/// A fold as a page saved it: open or shut.
pub(crate) fn of(open: bool) -> Fold {
    if open { Fold::Open } else { Fold::Shut }
}
