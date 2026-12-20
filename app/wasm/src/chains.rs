//! The todo chains a tab holds, as the set every row and proposal is priced through
//! (`suzatary_signatures::chain_set`), each chain's reading folded once until the chain is held
//! again. A chain whose objects or policy do not read is held as that failure, so it moves
//! nothing that does not refer into it and never refuses an act.

use std::collections::BTreeMap;
use std::sync::Arc;

use prodrome_data::instant::datetime_of;
use prodrome_data::literal::Datetime;
use prodrome_fpl::fpl::{self, Stores, link_term};
use prodrome_term::term::Term;
use prodrome_wasm_exports::linked::linked_json;
use prodrome_wasm_exports::wire::{parse_instant, parse_specs, parse_term, parse_untrusted};
use prodrome_wasm_exports::{Replica, SideReplica};
use suzatary_base::chains::ChainName;
use suzatary_signatures::chain_set::{ChainSet, Content, Readings};
use suzatary_signatures::wire::signatures::FailedChain;
use wasm_bindgen::prelude::*;

use crate::{Event, json, printed, refused};

/// One chain's readings, made when it is held, or why it did not read.
type Held = Result<Readings, String>;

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

    /// Hold the chain `name`: its objects, `[{hash, text}]`, under `untrusted` (a JSON array of
    /// actor names); only a name that is no chain's is refused. Answers `{excluded}`, what the
    /// chain's reading leaves out as `tips` answers it, or `{why}`, why the chain did not read.
    pub fn hold(&mut self, name: &str, objects: &str, untrusted: &str) -> Result<String, JsError> {
        let name = ChainName::new(name).map_err(|e| refused(e.to_string()))?;
        // The todo schema has no husks: every print is read as a stranger's.
        let read = Replica::composed(objects, prodrome_wasm_exports::Sender::Stranger).and_then(
            |replica| {
                let untrusted = parse_untrusted(untrusted)?;
                let tips = prodrome_wasm_exports::tips(&replica)?;
                let replica = SideReplica::<Event>::of(replica);
                let (read, sides) = replica.read()?;
                let readings = Readings::of(Arc::new(Content {
                    name: name.clone(),
                    untrusted,
                    dag: read.dag.clone(),
                    sides: sides.clone(),
                }));
                Ok((readings, tips))
            },
        );
        let answer = read
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|(_, tips)| {
                crate::left_out::cured(tips, &crate::left_out::Marks::of_rows(objects)?)
            })
            .unwrap_or_else(|why| serde_json::json!({ "why": why }).to_string());
        self.0.retain(|(held, ..)| *held != name);
        self.0.push((name, read.map(|(readings, _)| readings)));
        Ok(answer)
    }

    /// Hold the chain `name` as `chain` holds it now: what stands, under the policy the box last
    /// named for its rows. Before the box has named one the chain is not held, as a chain this
    /// device never pulled is not, and every reference into it reads `∅`; never is it held as a
    /// chain that believes everyone. Answers as [`Chains::hold`], or `"Unheard"`.
    pub fn hold_chain(&mut self, name: &str, chain: &crate::Chain) -> Result<String, JsError> {
        let Some(policy) = chain.0.replica().policy() else {
            self.drop(name);
            return json(&"Unheard");
        };
        let untrusted: Vec<&String> = policy.untrusted.iter().collect();
        match chain.0.standing() {
            Ok(objects) => self.hold(name, &objects, &json(&untrusted)?),
            // A chain whose literals are not all held is read as a failure until they are.
            Err(why) => {
                let name = ChainName::new(name).map_err(|e| refused(e.to_string()))?;
                self.0.retain(|(held, ..)| *held != name);
                let answer = json(&serde_json::json!({ "why": why }))?;
                self.0.push((name, Err(why)));
                Ok(answer)
            }
        }
    }

    /// Hold the chain `name` no more: every reference into it reads `∅`.
    pub fn drop(&mut self, name: &str) {
        self.0.retain(|(held, ..)| held.as_str() != name);
    }

    /// The set these chains make at `at` (ISO), to link every term of one reading in a chain
    /// whose functions are `specs` (`{todo: term}`). The caller frees it.
    pub fn linker(&self, specs: &str, at: &str) -> Result<Linker, JsError> {
        let specs = parse_specs(specs).map_err(refused)?;
        let at = datetime_of(parse_instant("at", at).map_err(refused)?)
            .map_err(|e| refused(format!("at: {e}")))?;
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
    /// The set these chains make at `at`: each chain's kept readings, a failed one as its failure.
    pub(crate) fn set(&self, at: Datetime) -> ChainSet<'_> {
        self.0
            .iter()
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
