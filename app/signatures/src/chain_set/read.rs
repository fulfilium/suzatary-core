//! The chains read once per request, so every reading sees one instant of every chain; a chain is
//! read again only when its heads moved.

use prodrome_reading::sides::Sided as _;
use std::sync::Arc;

use prodrome_dag::dag::Dag;
use prodrome_data::event::{Envelope, Hash};
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;

use super::{ChainSet, Content, Readings};
use suzatary_base::chains::{ChainName, ChainPolicy};
use suzatary_record::record::ChainEvent;
use suzatary_store::store::Prodrome;

/// Every chain's objects and their nodes, or why they did not read.
#[derive(Debug, Clone, Default)]
pub struct Read(Vec<Arc<Chain>>);

#[derive(Debug)]
struct Chain {
    /// The store's heads when it was read; `None` for objects handed over or unread heads.
    heads: Option<Vec<Hash>>,
    read: Result<Readings, Unread>,
}

#[derive(Debug)]
struct Unread {
    name: ChainName,
    untrusted: Untrusted,
    why: String,
}

impl Chain {
    fn of(
        name: ChainName,
        untrusted: Untrusted,
        heads: Option<Vec<Hash>>,
        objects: Result<Vec<(Hash, Envelope<ChainEvent>)>, String>,
    ) -> Chain {
        let parsed = objects.and_then(|objects| {
            let dag = Dag::from_iter(objects);
            let sides = dag
                .nodes()
                .map(ChainEvent::sides)
                .map_err(|failed| failed.to_string())?;
            Ok((dag, sides))
        });
        let read = match parsed {
            Ok((dag, sides)) => Ok(Readings::of(Arc::new(Content {
                name,
                untrusted,
                dag,
                sides,
            }))),
            Err(why) => Err(Unread {
                name,
                untrusted,
                why,
            }),
        };
        Chain { heads, read }
    }

    fn policy(&self) -> (&ChainName, &Untrusted) {
        match &self.read {
            Ok(readings) => {
                let held = readings.held();
                (held.name, held.untrusted)
            }
            Err(unread) => (&unread.name, &unread.untrusted),
        }
    }

    fn is(&self, policy: &ChainPolicy, heads: &[Hash]) -> bool {
        self.policy() == (&policy.name, &policy.untrusted) && self.heads.as_deref() == Some(heads)
    }
}

impl Read {
    #[must_use]
    pub fn of_objects(
        chains: impl IntoIterator<Item = (ChainName, Untrusted, Vec<(Hash, Envelope<ChainEvent>)>)>,
    ) -> Read {
        Read(
            chains
                .into_iter()
                .map(|(name, untrusted, objects)| {
                    Arc::new(Chain::of(name, untrusted, None, Ok(objects)))
                })
                .collect(),
        )
    }

    #[must_use]
    pub fn with(
        mut self,
        name: ChainName,
        untrusted: Untrusted,
        objects: Result<Vec<(Hash, Envelope<ChainEvent>)>, String>,
    ) -> Read {
        self.0
            .push(Arc::new(Chain::of(name, untrusted, None, objects)));
        self
    }

    /// A store that does not read is held as that failure, never a refusal of the others.
    #[must_use]
    pub fn of_stores<'s>(
        chains: impl IntoIterator<Item = (&'s ChainPolicy, &'s dyn Prodrome<ChainEvent>)>,
    ) -> Read {
        Read::default().moved(chains)
    }

    /// Keeps each chain whose heads and policy did not move, and reads every other again.
    #[must_use]
    pub fn moved<'s>(
        &self,
        chains: impl IntoIterator<Item = (&'s ChainPolicy, &'s dyn Prodrome<ChainEvent>)>,
    ) -> Read {
        Read(
            chains
                .into_iter()
                .map(|(policy, store)| {
                    // Heads first: a write between the two keeps under older heads, so the next
                    // ask reads again.
                    let heads = store.tips().ok();
                    let kept = heads
                        .as_deref()
                        .and_then(|heads| self.0.iter().find(|chain| chain.is(policy, heads)));
                    kept.cloned().unwrap_or_else(|| {
                        Arc::new(Chain::of(
                            policy.name.clone(),
                            policy.untrusted.clone(),
                            heads,
                            store.objects().map_err(|failed| failed.to_string()),
                        ))
                    })
                })
                .collect(),
        )
    }

    #[must_use]
    pub fn set(&self, at: Datetime) -> ChainSet<'_> {
        self.0
            .iter()
            .fold(ChainSet::new(at), |set, chain| match &chain.read {
                Ok(readings) => set.hold(readings),
                Err(unread) => set.fail(&unread.name, unread.why.as_str()),
            })
    }

    /// Whether some chain's history holds the object `name`.
    #[must_use]
    pub fn holds(&self, name: &Hash) -> bool {
        self.0.iter().any(|chain| {
            chain
                .read
                .as_ref()
                .is_ok_and(|readings| readings.held().dag.get(name).is_some())
        })
    }

    /// Whether `other` holds the same reading of chain `name`, not a copy.
    #[cfg(any(test, feature = "nothing"))]
    #[must_use]
    pub fn shares(&self, other: &Read, name: &ChainName) -> bool {
        let of = |read: &Read| {
            read.0
                .iter()
                .find(|chain| chain.policy().0 == name)
                .cloned()
        };
        matches!((of(self), of(other)), (Some(a), Some(b)) if Arc::ptr_eq(&a, &b))
    }
}
