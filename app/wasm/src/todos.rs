//! The todo readings a page takes beside the class's generic ones.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::policy::Policy;
use prodrome_dag::registers;
use prodrome_data::event::{Hash, TodoId};
use prodrome_data::instant::{instant_of, iso};
use prodrome_reading::fold;
use prodrome_term::fpl::{Candidates, Env};
use prodrome_wasm_exports::Read;
use prodrome_wasm_exports::json;
use prodrome_wasm_exports::wire::{
    json_candidates, json_env, json_marker, json_reading, json_tended, json_terms, object,
    parse_moment, parse_untrusted,
};
use serde_json::{Map, Value, json};
use wasm_bindgen::prelude::*;

use suzatary_api::routes;
use suzatary_base::chains::ChainName;
use suzatary_signatures::chain_set::Held;

use prodrome_data::instant::{Instant, datetime_of};
use prodrome_fpl::breaks::linked_series_knots;
use prodrome_term::fpl::mk_ref;
use prodrome_term::term::Term;
use prodrome_wasm_exports::wire::History;
use suzatary_base::thirty::{self, Thirty};

use crate::unrendered::Unrendered;
use crate::{Chains, Event, Todos, printed, refused};

#[wasm_bindgen]
impl Todos {
    /// §6.1 to §6.5 at `at` (ISO, or `null` for the latest instant the objects stamp) under
    /// `untrusted`.
    pub fn fold(&self, at: Option<String>, untrusted: &str) -> Result<String, JsError> {
        let f = self.folded(at, untrusted)?;
        printed(&object(vec![
            ("at", Value::String(iso(f.now))),
            ("env", json_env(&f.env)),
            ("specs", json_candidates(&f.specs, json::to_json)),
            ("flatten", json_terms(&f.flat)),
            ("functions", f.functions_json()),
            ("history", f.history),
            ("stream", f.stream),
        ]))
    }

    /// Todo `id`'s thirty days at `at` (ISO to the millisecond, so what the box authored earlier
    /// in that second is believed) under `untrusted`, each reference linked through `chains`, the
    /// set its row is priced through: a `thirty::Thirty`.
    pub fn thirty(
        &self,
        id: &str,
        at: &str,
        untrusted: &str,
        chains: &Chains,
    ) -> Result<String, JsError> {
        let f = self.folded(Some(at.to_owned()), untrusted)?;
        if !f.flat.keys().any(|todo| todo.as_str() == id) {
            return crate::json(&if f.stream.get(id).is_some() {
                Thirty::Unpriced
            } else {
                Thirty::Unheld
            });
        }
        let (window, from, to) = thirty::Window::around(f.now);
        let at = datetime_of(f.now).map_err(|e| refused(format!("at: {e}")))?;
        let term = mk_ref(id.to_owned()).map_err(|e| refused(e.to_string()))?;
        let linked = chains.linker_of(f.functions, at).linked(&term);
        let past = History::parse(&f.history.to_string()).map_err(refused)?;
        let knots = |from: Instant, to: Instant| {
            linked_series_knots(&linked, from, to, |t| past.at(t))
                .knots
                .into_iter()
                .map(|k| (k.at, k.value))
        };
        let before: Vec<_> = knots(from, f.now).filter(|(t, _)| *t < f.now).collect();
        crate::json(&Thirty::Drawn {
            span: thirty::span(window, before.into_iter().chain(knots(f.now, to))),
        })
    }
}

/// A fold's parts, before they are printed.
pub(crate) struct Folded {
    pub(crate) now: Instant,
    pub(crate) env: Env,
    pub(crate) specs: BTreeMap<TodoId, Vec<Term>>,
    flat: BTreeMap<TodoId, Term>,
    pub(crate) functions: BTreeMap<String, Term>,
    history: Value,
    stream: Value,
}

impl Folded {
    pub(crate) fn functions_json(&self) -> Value {
        Value::Object(
            self.functions
                .iter()
                .map(|(todo, term)| (todo.clone(), json::to_json(term)))
                .collect(),
        )
    }
}

impl Todos {
    pub(crate) fn folded(&self, at: Option<String>, untrusted: &str) -> Result<Folded, JsError> {
        let read = self.0.read().map_err(refused)?;
        let policy = parse_untrusted(untrusted).map_err(refused)?;
        let moment = read
            .moment(parse_moment("at", at).map_err(refused)?)
            .map_err(refused)?;
        let state = registers::fold(read.nodes);
        let now = instant_of(moment);
        let mut env = Env::new();
        let (mut specs, mut flat) = (BTreeMap::new(), BTreeMap::new());
        for prodrome in state.prodromes().values() {
            let one = fold::env(prodrome, now, &policy);
            env.outcomes.extend(one.outcomes);
            env.tended.extend(one.tended);
            specs.extend(fold::specs(prodrome, now, &policy));
            flat.extend(fold::flatten(prodrome, now, &policy).map_err(|e| refused(e.0))?);
        }
        let functions = fold::link_specs(&flat, state.entities().map(|(todo, _)| todo));

        let mut bindings = Map::new();
        let mut tended = BTreeMap::new();
        for (todo, stream) in state.entities() {
            let mut instants = BTreeSet::new();
            for stamp in stream
                .iter()
                .filter(|s| policy.standing(&s.name, &*s.event).binds())
            {
                for write in fold::Write::of(&stamp.event) {
                    match write {
                        fold::Write::State(_) => {
                            instants.insert(instant_of(stamp.event.at()));
                        }
                        fold::Write::Tend(at) => {
                            tended
                                .entry(todo.as_str().to_owned())
                                .or_insert_with(BTreeSet::new)
                                .insert(at);
                        }
                        _ => {}
                    }
                }
            }
            let mut timeline = Vec::new();
            let mut before = Candidates::from([None]);
            for at in instants {
                let reading = fold::read(stream, Some(at), &policy).outcomes();
                if reading != before {
                    timeline.push(json!({ "at": iso(at), "binding": json_reading(&reading) }));
                    before = reading;
                }
            }
            if !timeline.is_empty() {
                bindings.insert(todo.as_str().to_owned(), Value::Array(timeline));
            }
        }
        let history = json!({ "bindings": bindings, "tended": json_tended(&tended) });
        let stream = Value::Object(
            streams(&read)
                .iter()
                .map(|(todo, events)| {
                    let markers = events
                        .iter()
                        .map(|(name, event)| json_marker(name, event))
                        .collect();
                    ((*todo).to_owned(), Value::Array(markers))
                })
                .collect(),
        );

        Ok(Folded {
            now,
            env,
            specs,
            flat,
            functions,
            history,
            stream,
        })
    }
}

#[wasm_bindgen]
impl Todos {
    /// The box's `GET …/fold` answered from these objects as the chain `chain`, priced with every
    /// other chain `others` holds, its fields' keys beside no HTML.
    pub fn list(
        &self,
        at: Option<String>,
        untrusted: &str,
        chain: &str,
        others: &Chains,
    ) -> Result<String, JsError> {
        let read = self.0.read().map_err(refused)?;
        let policy = parse_untrusted(untrusted).map_err(refused)?;
        let moment = read
            .moment(parse_moment("at", at).map_err(refused)?)
            .map_err(refused)?;
        let name = ChainName::new(chain).map_err(|e| refused(e.to_string()))?;
        let own = Held {
            name: &name,
            dag: read.dag,
            nodes: read.nodes,
            untrusted: &policy,
        };
        let set = others.set(moment, Some(own));
        let fold = routes::fold(&Unrendered, &name, &policy, &set, None)
            .map_err(|e| refused(e.to_string()))?;
        crate::json(&fold)
    }
}

/// Per todo, its events in causal order with the object carrying each.
fn streams<'r>(read: &Read<'r, Event>) -> BTreeMap<&'r str, Vec<(&'r Hash, &'r Event)>> {
    let mut out: BTreeMap<&str, Vec<(&Hash, &Event)>> = BTreeMap::new();
    for node in read.nodes {
        if let Some(event) = node.event() {
            out.entry(event.todo().as_str())
                .or_default()
                .push((node.name(), event));
        }
    }
    out
}
