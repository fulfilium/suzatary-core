//! The asks a program wrote, which its host never reads: the module keeps each ask and hands the
//! host a [`Handle`], and the host hands the handle back with the answer.

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A number that stands for one ask in one [`Asks`].
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, FromJson, TS,
)]
pub struct Handle(pub u32);

/// What a program calls an ask, for a host's log line, which must not print the ask's body.
pub trait Kinded {
    fn kind(&self) -> &'static str;
}

/// [`Kinded`] for an enum, from the names of its cases; a case left out does not compile.
#[macro_export]
macro_rules! kinded {
    ($ty:ty: $($case:ident),+ $(,)?) => {
        impl $crate::asks::Kinded for $ty {
            fn kind(&self) -> &'static str {
                match self {
                    $(Self::$case { .. } => stringify!($case),)+
                }
            }
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Life {
    /// Answered once: its entry goes with the answer.
    Once,
    /// A source's: its entry goes when the source stops, and each answer reaches the same ask.
    Subscribed,
}

#[derive(Debug)]
struct Entry<K> {
    handle: Handle,
    ask: K,
    life: Life,
}

/// The asks a host's program wrote and its host has not finished with. An entry goes when its ask
/// is answered, when its source stops, when the host lets it go, and with the table. A page holds
/// a few dozen at most, so entries are a list.
#[derive(Debug)]
pub struct Asks<K> {
    next: u32,
    held: Vec<Entry<K>>,
}

impl<K> Default for Asks<K> {
    fn default() -> Self {
        Self {
            next: 0,
            held: Vec::new(),
        }
    }
}

impl<K: PartialEq + Clone> Asks<K> {
    fn fresh(&mut self, ask: K, life: Life) -> Handle {
        let handle = Handle(self.next);
        self.next += 1;
        self.held.push(Entry { handle, ask, life });
        handle
    }

    fn position(&self, handle: Handle) -> Option<usize> {
        self.held.iter().position(|entry| entry.handle == handle)
    }

    fn source(&self, ask: &K) -> Option<usize> {
        self.held
            .iter()
            .position(|entry| entry.life == Life::Subscribed && entry.ask == *ask)
    }

    /// A new handle for an ask that is answered once, even where an equal ask is held.
    pub fn once(&mut self, ask: K) -> Handle {
        self.fresh(ask, Life::Once)
    }

    /// The handle of a source's ask, the same for equal asks while the source runs.
    pub fn subscribe(&mut self, ask: K) -> Handle {
        match self.source(&ask) {
            Some(at) => self.held[at].handle,
            None => self.fresh(ask, Life::Subscribed),
        }
    }

    /// The handle a source's ask had, which no longer names it; none if no such source runs.
    pub fn stop(&mut self, ask: &K) -> Option<Handle> {
        let at = self.source(ask)?;
        Some(self.held.remove(at).handle)
    }

    /// The ask `handle` stands for: an ask answered once is let go with it. None for a handle
    /// that stands for nothing now.
    pub fn resolve(&mut self, handle: Handle) -> Option<K> {
        let at = self.position(handle)?;
        match self.held[at].life {
            Life::Once => Some(self.held.remove(at).ask),
            Life::Subscribed => Some(self.held[at].ask.clone()),
        }
    }

    /// Let go an ask answered once that nothing will answer, as an effect the host dropped. A
    /// source's ask stays until its source stops.
    pub fn let_go(&mut self, handle: Handle) {
        if let Some(at) = self.position(handle)
            && self.held[at].life == Life::Once
        {
            self.held.remove(at);
        }
    }

    /// How many handles stand for an ask now.
    #[must_use]
    pub fn live(&self) -> usize {
        self.held.len()
    }
}

impl<K: Kinded> Asks<K> {
    #[must_use]
    pub fn kind(&self, handle: Handle) -> Option<&'static str> {
        self.held
            .iter()
            .find(|entry| entry.handle == handle)
            .map(|entry| entry.ask.kind())
    }
}
