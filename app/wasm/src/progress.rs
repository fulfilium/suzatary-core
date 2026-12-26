//! How far each store's sync has come, in bytes: a pull of pieces, whose first piece says how
//! many bytes the whole pull brings, and the content fetched by name, whose sizes the skeleton
//! gives. Nothing here names a Suzatary store: a host keys it by its own names.

use std::collections::BTreeMap;
use std::num::NonZeroU64;

use serde::Deserialize;
use ts_rs::TS;

/// A pull: nothing lacking, or the bytes it brings and those still lacking after its latest
/// piece. A pull with nothing lacking is `Idle`, whatever it brought.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pull {
    Idle,
    Pulling { needed: u64, lacking: NonZeroU64 },
}

/// Content asked for by name: nothing out, or the bytes asked for and those that came. Every
/// byte settled is `Idle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fetch {
    Idle,
    Fetching { needed: u64, done: u64 },
}

impl Pull {
    fn of(needed: u64, lacking: u64) -> Pull {
        NonZeroU64::new(lacking).map_or(Pull::Idle, |lacking| Pull::Pulling { needed, lacking })
    }

    /// The first piece's size is the pull's; a later piece that says more lacking than was left
    /// grew the pull by as much.
    fn piece(self, size: u64, weight: u64) -> Pull {
        let lacking = size.saturating_sub(weight);
        match self {
            Pull::Idle => Pull::of(size, lacking),
            Pull::Pulling {
                needed,
                lacking: left,
            } => Pull::of(needed + size.saturating_sub(left.get()), lacking),
        }
    }
}

impl Fetch {
    fn of(needed: u64, done: u64) -> Fetch {
        if done >= needed {
            Fetch::Idle
        } else {
            Fetch::Fetching { needed, done }
        }
    }

    fn asked(self, bytes: u64) -> Fetch {
        match self {
            Fetch::Idle => Fetch::of(bytes, 0),
            Fetch::Fetching { needed, done } => Fetch::of(needed + bytes, done),
        }
    }

    fn came(self, bytes: u64) -> Fetch {
        match self {
            Fetch::Idle => Fetch::Idle,
            Fetch::Fetching { needed, done } => Fetch::of(needed, done + bytes),
        }
    }

    fn lost(self, bytes: u64) -> Fetch {
        match self {
            Fetch::Idle => Fetch::Idle,
            Fetch::Fetching { needed, done } => Fetch::of(needed.saturating_sub(bytes), done),
        }
    }
}

/// What happened to a store's sync, as the pull machine and the content fetch say it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type", deny_unknown_fields)]
pub(crate) enum SyncEvent {
    /// A piece came: `size` bytes were lacking when it was asked for, and it brought `weight`.
    Piece {
        #[ts(type = "number")]
        size: u64,
        #[ts(type = "number")]
        weight: u64,
    },
    /// The pull ended, whole or not.
    Pulled,
    /// A fetch will ask for `bytes`.
    Asked {
        #[ts(type = "number")]
        bytes: u64,
    },
    /// A batch of `bytes` came.
    Came {
        #[ts(type = "number")]
        bytes: u64,
    },
    /// A batch of `bytes` was lost.
    Lost {
        #[ts(type = "number")]
        bytes: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct One {
    pull: Pull,
    fetch: Fetch,
}

pub(crate) const IDLE: One = One {
    pull: Pull::Idle,
    fetch: Fetch::Idle,
};

/// A store's pull and fetch together, while either has bytes lacking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Bar {
    pub(crate) done: u64,
    /// More than zero, and never below `done`.
    pub(crate) needed: u64,
}

impl One {
    pub(crate) fn step(self, event: SyncEvent) -> One {
        match event {
            SyncEvent::Piece { size, weight } => One {
                pull: self.pull.piece(size, weight),
                ..self
            },
            SyncEvent::Pulled => One {
                pull: Pull::Idle,
                ..self
            },
            SyncEvent::Asked { bytes } => One {
                fetch: self.fetch.asked(bytes),
                ..self
            },
            SyncEvent::Came { bytes } => One {
                fetch: self.fetch.came(bytes),
                ..self
            },
            SyncEvent::Lost { bytes } => One {
                fetch: self.fetch.lost(bytes),
                ..self
            },
        }
    }

    pub(crate) fn bar(self) -> Option<Bar> {
        let (pulled, pull) = match self.pull {
            Pull::Idle => (0, 0),
            Pull::Pulling { needed, lacking } => (needed - lacking.get(), needed),
        };
        let (fetched, fetch) = match self.fetch {
            Fetch::Idle => (0, 0),
            Fetch::Fetching { needed, done } => (done, needed),
        };
        (self.pull != Pull::Idle || self.fetch != Fetch::Idle).then_some(Bar {
            done: pulled + fetched,
            needed: pull + fetch,
        })
    }
}

/// Each store's sync, by the host's key; a key never told is idle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Progress<K: Ord + Clone>(BTreeMap<K, One>);

impl<K: Ord + Clone> Default for Progress<K> {
    fn default() -> Self {
        Progress(BTreeMap::new())
    }
}

impl<K: Ord + Clone> Progress<K> {
    pub(crate) fn step(&mut self, store: K, event: SyncEvent) {
        let one = self.0.get(&store).copied().unwrap_or(IDLE).step(event);
        if one == IDLE {
            self.0.remove(&store);
        } else {
            self.0.insert(store, one);
        }
    }

    /// The stores with bytes lacking, in key order.
    #[must_use]
    pub(crate) fn bars(&self) -> Vec<(K, Bar)> {
        self.0
            .iter()
            .filter_map(|(store, one)| one.bar().map(|bar| (store.clone(), bar)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;

    fn event() -> impl Strategy<Value = SyncEvent> {
        let bytes = 0..5_000u64;
        prop_oneof![
            (bytes.clone(), bytes.clone())
                .prop_map(|(size, weight)| SyncEvent::Piece { size, weight }),
            Just(SyncEvent::Pulled),
            bytes.clone().prop_map(|bytes| SyncEvent::Asked { bytes }),
            bytes.clone().prop_map(|bytes| SyncEvent::Came { bytes }),
            bytes.prop_map(|bytes| SyncEvent::Lost { bytes }),
        ]
    }

    fn shown(all: &Progress<u8>, store: u8) -> Option<Bar> {
        all.bars()
            .into_iter()
            .find(|(s, _)| *s == store)
            .map(|(_, bar)| bar)
    }

    fn script() -> impl Strategy<Value = Vec<(u8, SyncEvent)>> {
        prop::collection::vec((0..3u8, event()), 0..40)
    }

    fn pulling(one: One) -> Option<(u64, u64)> {
        match one.pull {
            Pull::Idle => None,
            Pull::Pulling { needed, lacking } => Some((needed - lacking.get(), needed)),
        }
    }

    proptest! {
        /// What a pull brings never falls below what came of it; the pull is idle exactly when
        /// nothing is lacking, and a pull's piece moves what came on, never back.
        #[test]
        fn a_pull_brings_at_least_what_came(script in script()) {
            let mut pull = Pull::Idle;
            for (size, weight) in script.into_iter().filter_map(|(_, e)| match e {
                SyncEvent::Piece { size, weight } => Some((size, weight)),
                _ => None,
            }) {
                let was = match pull {
                    Pull::Idle => None,
                    Pull::Pulling { needed, lacking } => Some((needed - lacking.get(), needed)),
                };
                pull = pull.piece(size, weight);
                match (was, pull) {
                    (_, Pull::Pulling { needed, lacking }) => {
                        prop_assert!(lacking.get() <= needed);
                        if let Some((came, brought)) = was {
                            prop_assert!(needed - lacking.get() >= came);
                            prop_assert!(needed >= brought);
                        }
                    }
                    (_, Pull::Idle) => prop_assert!(size <= weight),
                }
            }
        }

        /// A bar shows exactly while something is lacking, never says more came than was
        /// needed, and an event of one store moves no other store's bar.
        #[test]
        fn a_bar_shows_exactly_while_bytes_are_lacking(script in script()) {
            let mut all = Progress::<u8>::default();
            for (store, event) in script {
                let others = (0..3u8).filter(|s| *s != store).map(|s| (s, shown(&all, s))).collect::<Vec<_>>();
                all.step(store, event);
                for (s, bar) in others {
                    prop_assert_eq!(shown(&all, s), bar);
                }
                let one = all.0.get(&store).copied().unwrap_or(IDLE);
                match shown(&all, store) {
                    None => prop_assert!(one == IDLE),
                    Some(bar) => {
                        prop_assert!(bar.done < bar.needed);
                        prop_assert!(bar.needed > 0);
                    }
                }
                prop_assert_eq!(
                    all.bars().into_iter().map(|(s, _)| s).collect::<Vec<_>>(),
                    (0..3u8).filter(|s| shown(&all, *s).is_some()).collect::<Vec<_>>(),
                );
            }
        }

        /// A pull's events never move a fetch, nor a fetch's a pull, and `Pulled` ends the pull
        /// whatever was lacking.
        #[test]
        fn a_pull_and_a_fetch_do_not_move_each_other(script in script()) {
            let mut one = IDLE;
            for (_, event) in script {
                let was = one;
                one = one.step(event);
                match event {
                    SyncEvent::Piece { .. } | SyncEvent::Pulled => prop_assert_eq!(one.fetch, was.fetch),
                    SyncEvent::Asked { .. } | SyncEvent::Came { .. } | SyncEvent::Lost { .. } => {
                        prop_assert_eq!(one.pull, was.pull);
                    }
                }
                if event == SyncEvent::Pulled {
                    prop_assert_eq!(pulling(one), None);
                }
            }
        }

        /// A fetch shows what came of what was asked, a lost batch leaves what is needed, and it
        /// settles once every byte came or was lost.
        #[test]
        fn a_fetch_counts_what_came_of_what_was_asked(
            batches in prop::collection::vec((1..4_000u64, any::<bool>()), 1..6),
        ) {
            let asked: u64 = batches.iter().map(|(bytes, _)| bytes).sum();
            let mut all = Progress::<u8>::default();
            all.step(0, SyncEvent::Asked { bytes: asked });
            let (mut needed, mut came) = (asked, 0);
            for (bytes, lost) in &batches {
                if *lost {
                    all.step(0, SyncEvent::Lost { bytes: *bytes });
                    needed -= bytes;
                } else {
                    all.step(0, SyncEvent::Came { bytes: *bytes });
                    came += bytes;
                }
                let want = (came < needed).then_some(Bar { done: came, needed });
                prop_assert_eq!(shown(&all, 0), want);
            }
        }
    }

    #[test]
    fn a_pulls_first_piece_names_the_bytes_the_whole_pull_brings() {
        let mut all = Progress::<u8>::default();
        all.step(
            1,
            SyncEvent::Piece {
                size: 900,
                weight: 300,
            },
        );
        assert_eq!(
            shown(&all, 1),
            Some(Bar {
                done: 300,
                needed: 900
            })
        );
        all.step(
            1,
            SyncEvent::Piece {
                size: 600,
                weight: 300,
            },
        );
        assert_eq!(
            shown(&all, 1),
            Some(Bar {
                done: 600,
                needed: 900
            })
        );
        all.step(
            1,
            SyncEvent::Piece {
                size: 300,
                weight: 300,
            },
        );
        assert_eq!(shown(&all, 1), None);
    }
}
