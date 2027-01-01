//! The todo chains a tab holds, as the set every row and proposal is priced through
//! (`suzatary_signatures::chain_set`), each chain's reading folded once until the chain is held
//! again. A chain's own rows are priced through the chains they name and no other. A chain whose
//! objects or policy do not read is held as that failure, so it moves nothing that does not refer
//! into it and never refuses an act.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use prodrome_data::event::Actor;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{self, Stores, link_term};
use prodrome_term::term::Term;
use prodrome_wasm_exports::linked::linked_json;
use prodrome_wasm_exports::wire::{parse_specs, parse_term};
use prodrome_wasm_exports::{Replica, SideReplica};
use serde::Serialize;
use suzatary_base::chains::ChainName;
use suzatary_signatures::chain_set::{ChainSet, Content, Readings, reads};
use suzatary_signatures::wire::signatures::FailedChain;
use ts_rs::TS;
use wasm_bindgen::prelude::*;

use crate::instant;
use crate::left_out::{self, LeftObject, Marks};
use crate::object_rows::Unread;
use crate::{Event, json, parsed, printed, refused};

/// One chain's readings, made when it is held, or why it did not read.
type Held = Result<Readings, String>;

/// How a chain is held.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum ChainHeld {
    /// It waits for the box's policy or for objects, and leaves nothing out of a reading.
    Unheld,
    /// It is damaged.
    Failed { why: String },
    /// It reads, but for what `excluded` names.
    Read { excluded: Vec<LeftObject> },
}

#[wasm_bindgen]
#[derive(Default)]
pub struct Chains(Vec<(ChainName, Held)>);

#[wasm_bindgen]
impl Chains {
    /// No chain: every reference into one reads `∅`.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Chains {
        Chains::default()
    }

    /// Hold the chain `name` as `chain` holds it now: what stands, under the policy the box last
    /// named for its rows. A chain is held only when the box has named that policy and every
    /// literal is here; else every reference into it reads `∅`, never is it held as a chain that
    /// believes everyone. Only a name that is no chain's is refused. Answers as `ChainHeld`.
    pub fn hold_chain(&mut self, name: &str, chain: &crate::Chain) -> Result<String, JsError> {
        let Some(policy) = chain.0.replica().policy() else {
            self.drop(name);
            return json(&ChainHeld::Unheld);
        };
        let name = ChainName::new(name).map_err(|e| refused(e.to_string()))?;
        let read = match chain.0.kept() {
            Err(Unread::Waiting(_)) => {
                self.drop(name.as_str());
                return json(&ChainHeld::Unheld);
            }
            Err(damaged @ Unread::Damaged(_)) => Err(damaged.to_string()),
            Ok(replica) => chain
                .0
                .standing_rows()
                .map_err(|e| e.to_string())
                .and_then(|rows| {
                    let actors = policy.untrusted.iter().map(|a| Actor::new(a.clone()));
                    let actors: Result<Vec<_>, _> = actors.collect();
                    let actors = actors.map_err(|e| format!("untrusted: {e}"))?;
                    Ok((replica, Marks::of(rows), Untrusted::of(actors)))
                }),
        };
        json(&self.hold(name, read))
    }

    /// Hold the chain `name` no more: every reference into it reads `∅`.
    pub fn drop(&mut self, name: &str) {
        self.0.retain(|(held, ..)| held.as_str() != name);
    }

    /// Whether the chain `name` is held, as a reading or as its failure: one that waits for the
    /// box's policy or for an object a reading reads is not.
    #[must_use]
    pub fn holds(&self, name: &str) -> bool {
        self.0.iter().any(|(held, _)| held.as_str() == name)
    }

    /// The chains of `known` (`[name, …]`) that a reading of `chain` at `at` (ISO, or `null` for
    /// the latest instant its objects stamp) reads, `chain` among them, as far as the chains held
    /// here say (`suzatary_signatures::chain_set::reads`).
    pub fn reads(&self, chain: &str, known: &str, at: Option<String>) -> Result<String, JsError> {
        let name = |text: &str| ChainName::new(text).map_err(|e| refused(e.to_string()));
        let known: Vec<String> = parsed("known", known)?;
        let known: BTreeSet<ChainName> = known.iter().map(|k| name(k)).collect::<Result<_, _>>()?;
        let at = at.map(|at| instant(&at)).transpose()?;
        json(&reads(&name(chain)?, at, &known, &self.readings()))
    }

    /// The set these chains make at `at` (ISO), to link every term of one reading in a chain
    /// whose functions are `specs` (`{todo: term}`). The caller frees it.
    pub fn linker(&self, specs: &str, at: &str) -> Result<Linker, JsError> {
        let specs = parse_specs(specs).map_err(refused)?;
        let at = instant(at)?;
        Ok(self.linker_of(specs, at))
    }
}

/// The set at one instant, read once, with the functions of the chain a term is read in as the
/// member `Linker::HOME`.
#[wasm_bindgen]
pub struct Linker {
    stores: Stores,
    failed: Vec<FailedChain>,
}

impl Linker {
    /// The key no chain of the set takes, since the set keys each by its genesis.
    const HOME: fpl::Prodrome = fpl::Prodrome::Legacy;

    /// `term` linked as [`Linker::link`] links it.
    pub(crate) fn linked(&self, term: &Term) -> fpl::Linked {
        link_term(term, &Linker::HOME, &self.stores)
    }
}

#[wasm_bindgen]
impl Linker {
    /// `term` with every reference bound as the box binds a row: a bare one to the chain's
    /// functions, a qualified one to its chain's function in the set. A chain not held, or held
    /// as a failure, reads `∅`, and so does a todo on a loop. The answer is the JSON of a link.
    pub fn link(&self, term: &str) -> Result<String, JsError> {
        let term = parse_term("term", term).map_err(refused)?;
        printed(&linked_json(&self.linked(&term)))
    }

    /// Every chain this set holds as a failure, `[{chain, why}]`, from the same reading as every
    /// link.
    pub fn failed(&self) -> Result<String, JsError> {
        json(&self.failed)
    }
}

impl Chains {
    /// Hold `name` as `read` reads under its policy, its marks saying which names it leaves out
    /// the box refused.
    pub(crate) fn hold(
        &mut self,
        name: ChainName,
        read: Result<(&Replica<Event>, Marks, Untrusted), String>,
    ) -> ChainHeld {
        let read = read.and_then(|(replica, marks, untrusted)| {
            let tips = left_out::cured(&prodrome_wasm_exports::tips(replica)?, &marks)?;
            let replica = SideReplica::<Event>::of(replica.clone());
            let (read, sides) = replica.read()?;
            let readings = Readings::of(Arc::new(Content {
                name: name.clone(),
                untrusted,
                dag: read.dag.clone(),
                sides: sides.clone(),
            }));
            Ok((readings, tips))
        });
        let (held, answer) = match read {
            Ok((readings, tips)) => (
                Ok(readings),
                ChainHeld::Read {
                    excluded: tips.excluded,
                },
            ),
            Err(why) => (Err(why.clone()), ChainHeld::Failed { why }),
        };
        self.drop(name.as_str());
        self.0.push((name, held));
        answer
    }

    fn readings(&self) -> Vec<&Readings> {
        self.0
            .iter()
            .filter_map(|(_, held)| held.as_ref().ok())
            .collect()
    }

    /// The set these chains make at `at`: each chain's kept readings, a failed one as its failure.
    pub(crate) fn set(&self, at: Datetime) -> ChainSet<'_> {
        self.folding(at, |_| true)
    }

    /// [`Chains::set`] of the chains a reading of `chain` at `at` reads, which prices that chain's
    /// rows as the set of all of them does.
    pub(crate) fn set_of(&self, chain: &ChainName, at: Datetime) -> ChainSet<'_> {
        let held = self.0.iter().map(|(name, _)| name.clone()).collect();
        let read = reads(chain, Some(at), &held, &self.readings());
        self.folding(at, |name| read.contains(name))
    }

    fn folding(&self, at: Datetime, keep: impl Fn(&ChainName) -> bool) -> ChainSet<'_> {
        self.0
            .iter()
            .filter(|(name, _)| keep(name))
            .fold(ChainSet::new(at), |set, (name, held)| match held {
                Ok(readings) => set.hold(readings),
                Err(why) => set.fail(name, why.as_str()),
            })
    }

    /// The set at `at`, linking a reading whose functions are `specs`.
    pub(crate) fn linker_of(&self, specs: BTreeMap<String, Term>, at: Datetime) -> Linker {
        let set = self.set(at);
        Linker {
            failed: set.failed(),
            stores: set.into_stores().with(
                Linker::HOME,
                fpl::Member {
                    specs,
                    env: fpl::Env::new(),
                },
            ),
        }
    }
}
