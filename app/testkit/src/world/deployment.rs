//! A deployment of chains and nothing else: no viewer, no actor, no category, UTC.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::policy::Untrusted;
use suzatary_base::chains::{ChainName, ChainPolicy, Chains, Naming};
use suzatary_base::zone::Zone;
use suzatary_connect::cast::keys;
use suzatary_connect::deployment::Deployment;

/// A chain `name` signed by the cast's root key, whose actors on `untrusted` are inert to the fold.
#[must_use]
pub fn chain(name: &str, untrusted: Untrusted) -> ChainPolicy {
    ChainPolicy {
        name: ChainName::new(name).expect("a slug"),
        untrusted,
        roster: BTreeSet::new(),
        root: keys::root(),
        naming: Naming::AsActs,
    }
}

/// `chains`, in order, as a deployment that names no one.
#[must_use]
pub fn of(chains: Vec<ChainPolicy>) -> Deployment {
    Deployment {
        viewers: BTreeSet::new(),
        actors: BTreeMap::new(),
        chains: Chains::of(chains).expect("chains of different names"),
        categories: BTreeMap::new(),
        app_url: "https://example.test/".to_owned(),
        coding: None,
        upkeep: None,
        zone: Zone::UTC,
    }
}

/// One chain, `life`, that trusts every actor.
#[must_use]
pub fn life() -> Deployment {
    of(vec![chain("life", Untrusted::of([]))])
}
