//! The todo readings a page takes beside the class's generic ones.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::policy::Policy;
use prodrome_dag::registers;
use prodrome_data::event::{Hash, TodoId};
use prodrome_data::instant::{instant_of, iso};
use prodrome_reading::fold;
use prodrome_reading::groups::{Located, located};
use prodrome_term::fpl::{Candidates, Env};
use prodrome_wasm_exports::json;
use prodrome_wasm_exports::wire::{
    json_candidates, json_env, json_marker, json_reading, json_tended, json_terms, object,
    parse_moment, parse_untrusted,
};
use serde_json::{Map, Value, json};
use suzatary_record::record::{Entry, Node, TodoEvent};
use wasm_bindgen::prelude::*;

use suzatary_api::routes;
use suzatary_base::chains::ChainName;

use prodrome_data::event::canonical;
use prodrome_data::instant::{Instant, datetime_of};
use prodrome_data::policy::Untrusted;
use prodrome_term::term::Term;
use prodrome_wasm_exports::wire::History;
use prodrome_wasm_exports::wire::parse_instant;
use suzatary_base::capability::Datetime;
use suzatary_base::thirty::{self, Thirty};
use suzatary_todo::authoring;

use crate::unrendered::Unrendered;
use crate::{Chains, Todos, printed, refused};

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

    /// The thirty days of todo `id` and of its goals at `at` (ISO to the millisecond, so what the
    /// box authored earlier in that second is believed) under `untrusted`, as a row of the chain
    /// `chain` of `chains`, the set that [`Todos::list`] prices it through: a `thirty::Days`.
    /// Writers that disagree about the goals give no line for one, since no one line is theirs.
    pub fn thirty(
        &self,
        id: &str,
        at: &str,
        untrusted: &str,
        chain: &str,
        chains: &Chains,
    ) -> Result<String, JsError> {
        let f = self.folded(Some(at.to_owned()), untrusted)?;
        let (window, from, to) = thirty::Window::around(f.now);
        let name = ChainName::new(chain).map_err(|e| refused(e.to_string()))?;
        let set = chains.set(datetime_of(f.now).map_err(|e| refused(format!("at: {e}")))?);
        let rows = set.entries(&name).map_err(|e| refused(e.to_string()))?;
        let Some(row) = rows.iter().find(|row| row.key.as_str() == id) else {
            return crate::json(&thirty::Days {
                stream: Vec::new(),
                own: Thirty::Unheld,
                goals: Vec::new(),
            });
        };
        let past = History::parse(&f.history.to_string()).map_err(refused)?;
        let through = |row: &Entry, done: &BTreeSet<Located>| {
            let knots = set
                .level_series(&name, &rows, (row, done), (from, to), |t| past.at(t))
                .map_err(|e| refused(e.to_string()))?;
            Ok::<_, JsError>(thirty::through(
                window,
                knots.into_iter().map(|k| (k.at, k.value)),
            ))
        };
        let (left, done) = (BTreeSet::new(), BTreeSet::from([located(row)]));
        let goals = match row.reading.effects.as_slice() {
            [effects] => effects.situations(),
            _ => Vec::new(),
        };
        let goals = rows
            .iter()
            .filter(|goal| goals.contains(&&goal.key))
            .map(|goal| {
                let fork = thirty::Fork::of(through(goal, &left)?, through(goal, &done)?);
                Ok(fork.map(|fork| thirty::Goal {
                    goal: goal.key.to_string(),
                    fork,
                }))
            })
            .filter_map(Result::transpose)
            .collect::<Result<_, JsError>>()?;
        crate::json(&thirty::Days {
            stream: row.stream.iter().map(|name| name.to_hex()).collect(),
            own: if f.flat.keys().any(|todo| todo.as_str() == id) {
                through(row, &left)?
            } else {
                Thirty::Nothing
            },
            goals,
        })
    }
}

/// The events that revise a todo from what the replica holds of it: the functions the box calls
/// (`suzatary_todo::authoring`), over the same nodes, so the tab and the box print the same event.
/// `at` is the caller's claim, which nothing clamps.
#[wasm_bindgen]
impl Todos {
    /// The latest provisional record of todo `id`, re-appended as `actor`'s own.
    pub fn confirm(
        &self,
        id: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
        note: &str,
    ) -> Result<String, JsError> {
        let (at, untrusted) = revising(at, untrusted)?;
        let (_, sides) = self.0.read().map_err(refused)?;
        let event = authoring::confirm_todo(sides, id, at, actor, &untrusted, note)
            .map_err(|e| refused(e.to_string()))?;
        Ok(canonical(&event))
    }

    /// The inverse of the last event of todo `id`.
    pub fn undo(
        &self,
        id: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let (at, untrusted) = revising(at, untrusted)?;
        let (_, (nodes, _)) = self.0.read().map_err(refused)?;
        let stream = suzatary_todo::view::stream_of(nodes, id);
        let event = authoring::undo(&stream, id, at, actor, &untrusted)
            .map_err(|e| refused(e.to_string()))?;
        Ok(canonical(&event))
    }

    /// The last undone event of todo `id`, again.
    pub fn redo(
        &self,
        id: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let (at, untrusted) = revising(at, untrusted)?;
        let (_, (nodes, _)) = self.0.read().map_err(refused)?;
        let stream = suzatary_todo::view::stream_of(nodes, id);
        let event = authoring::redo(&stream, id, at, actor, &untrusted)
            .map_err(|e| refused(e.to_string()))?;
        Ok(canonical(&event))
    }
}

fn revising(at: &str, untrusted: &str) -> Result<(Datetime, Untrusted), JsError> {
    let at = parse_instant("at", at).map_err(refused)?;
    let at = datetime_of(at).map_err(|e| refused(format!("at: {e}")))?;
    Ok((at, parse_untrusted(untrusted).map_err(refused)?))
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
        let (read, (nodes, _)) = self.0.read().map_err(refused)?;
        let policy = parse_untrusted(untrusted).map_err(refused)?;
        let moment = read
            .moment(parse_moment("at", at).map_err(refused)?)
            .map_err(refused)?;
        let state = registers::fold(nodes);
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
            streams(nodes)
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
    /// The box's `GET …/fold` answered from these objects as the chain `chain`, priced with the
    /// chains `others` holds, this one among them, its fields' keys beside no HTML.
    pub fn list(
        &self,
        at: Option<String>,
        untrusted: &str,
        chain: &str,
        others: &Chains,
    ) -> Result<String, JsError> {
        let (read, _) = self.0.read().map_err(refused)?;
        let policy = parse_untrusted(untrusted).map_err(refused)?;
        let moment = read
            .moment(parse_moment("at", at).map_err(refused)?)
            .map_err(refused)?;
        let name = ChainName::new(chain).map_err(|e| refused(e.to_string()))?;
        let set = others.set(moment);
        let fold = routes::fold(&Unrendered, &name, &policy, &set, None)
            .map_err(|e| refused(e.to_string()))?;
        crate::json(&fold)
    }
}

/// Per todo, its events in causal order with the object carrying each.
fn streams(nodes: &[Node]) -> BTreeMap<&str, Vec<(&Hash, &TodoEvent)>> {
    let mut out: BTreeMap<&str, Vec<(&Hash, &TodoEvent)>> = BTreeMap::new();
    for node in nodes {
        if let Some(event) = node.event() {
            out.entry(event.todo().as_str())
                .or_default()
                .push((node.name(), event));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::canonical_envelope;
    use prodrome_data::instant::datetime_of;
    use prodrome_wasm_exports::wire::parse_instant;
    use prodrome_wasm_exports::{Opening, Replica};
    use suzatary_base::chains::ChainName;
    use suzatary_record::record::{
        ChainEvent, MarkupSource, Record, chain_vocabulary, mk_authored, stored,
    };
    use suzatary_store::store::{Prodrome as _, Reads as _};
    use suzatary_stores::stores::{Healthy, InMemory};

    use crate::left_out::Marks;
    use crate::{Chains, Todos};

    /// The objects of the chain written under `written`, as `Todos::from_keeper` takes them.
    fn written_objects(written: &std::path::Path) -> String {
        let objects: Vec<serde_json::Value> = std::fs::read_dir(written.join("events/objects"))
            .expect("the objects")
            .map(|entry| {
                let path = entry.expect("an entry").path();
                let hash = path
                    .file_stem()
                    .expect("a name")
                    .to_string_lossy()
                    .into_owned();
                let text = std::fs::read_to_string(&path).expect("a print");
                serde_json::json!({ "hash": hash, "text": text })
            })
            .collect();
        serde_json::Value::Array(objects).to_string()
    }

    /// Law 1 in the tab: any sequence of asks of one kept `Todos` and `Chains`, at any instants of
    /// the pinned chain, answers each as the same ask of a chain held anew for it.
    #[test]
    fn a_kept_chain_answers_each_ask_as_a_fresh_one() {
        let written = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../io-chains/tests/fixtures/written-0.11");
        let objects = written_objects(&written);
        let untrusted = r#"["triage"]"#;
        let held = || {
            let mut chains = Chains::new();
            let name = ChainName::new("life").expect("a name");
            let replica =
                Replica::composed(Opening::keeper(&objects).expect("rows")).expect("reads");
            let actor = prodrome_data::event::Actor::new("triage").expect("an actor");
            let policy = prodrome_data::policy::Untrusted::of([actor]);
            chains.hold(name, Ok((&replica, Marks::default(), policy)));
            (Todos::from_keeper(&objects).expect("reads"), chains)
        };
        let pinned = std::fs::read_to_string(written.join("readings.txt")).expect("the pin");
        let instants: Vec<&str> = pinned
            .lines()
            .filter_map(|l| l.split('\t').next())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let (todos, chains) = held();
        let ask = |todos: &Todos, chains: &Chains, at: &str, entries: bool| {
            if entries {
                todos.entries(Some(at.to_owned()), untrusted)
            } else {
                todos.list(Some(at.to_owned()), untrusted, "life", chains)
            }
            .unwrap_or_else(|_| panic!("answers at {at}"))
        };
        proptest::proptest!(|(asks in proptest::collection::vec(
            (0..instants.len(), proptest::bool::ANY),
            1..12,
        ))| {
            for (at, entries) in asks {
                let (fresh, again) = held();
                proptest::prop_assert_eq!(
                    ask(&todos, &chains, instants[at], entries),
                    ask(&fresh, &again, instants[at], entries),
                    "at {}", instants[at]
                );
            }
        });
    }

    /// The fixture `suzatary-io-chains`' `a_chain_the_last_pin_wrote_reads_the_same_at_the_composed_schema`
    /// reads: a chain the box wrote at Prodrome 0.11.0, and that box's readings of it. The tab's
    /// module, at the composed schema, reads every row of it at every instant as that box did.
    #[test]
    fn a_chain_the_last_pin_wrote_reads_the_same_in_the_tab() {
        let written = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../io-chains/tests/fixtures/written-0.11");
        let pinned = std::fs::read_to_string(written.join("readings.txt")).expect("the pin");
        let objects = written_objects(&written);
        let todos = Todos::from_keeper(&objects).expect("reads");
        let instants: std::collections::BTreeSet<&str> = pinned
            .lines()
            .filter_map(|line| line.split('\t').next())
            .collect();
        let mut read = Vec::new();
        for instant in instants {
            let answer = todos
                .entries(Some(instant.to_owned()), r#"["triage"]"#)
                .unwrap_or_else(|_| panic!("entries at {instant}"));
            let answer: serde_json::Value = serde_json::from_str(&answer).expect("JSON");
            let mut rows = Vec::new();
            rows_of(&answer, &mut rows);
            for row in rows {
                let reading = match (&row["value"], &row["unlinked"]) {
                    (serde_json::Value::Number(value), _) => {
                        format!("{:.12}", value.as_f64().expect("a number"))
                    }
                    (serde_json::Value::String(_), _) => "absent".to_owned(),
                    (_, why) => format!("does not link ({})", why.as_str().expect("a sentence")),
                };
                read.push(format!(
                    "{instant}\t{}\t{reading}",
                    row["todo"].as_str().expect("a todo")
                ));
            }
        }
        read.sort();
        assert_eq!(read.join("\n") + "\n", pinned);
    }

    /// The thirty days' law: the curve's knot at now is the number the page shows. A situation
    /// judged at 30% with finished work linked to it that gives 70% reads 70% in both.
    #[test]
    fn the_curve_at_now_is_the_number_on_the_page() {
        use prodrome_data::level::{Likelihood, Share};
        use prodrome_data::moves::{Bound, Move};
        use prodrome_todo::event::{Effects, mk_completed, mk_effects_revised};

        let store = InMemory::<ChainEvent, Healthy>::at(chain_vocabulary());
        let day =
            |at: &str| datetime_of(parse_instant("at", at).expect("an instant")).expect("a day");
        let judged = day("2026-11-01T12:00:00");
        for (name, kind, value) in [("calm", "situation", 0.3), ("sweep", "todo", 0.9)] {
            let record = mk_authored(
                name,
                judged,
                "ada",
                kind,
                judged,
                MarkupSource::escaped(name),
                prodrome_term::fpl::mk_flat(value).expect("a term"),
                vec!["Because.".to_owned()],
                "",
                MarkupSource::empty(),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("a record");
            store.append(stored(record)).expect("appended");
        }
        let gives_seventy = Move {
            bound: Bound::Closes {
                share: Share::new(4.0 / 7.0).expect("a share"),
            },
            likelihood: Likelihood::CERTAIN,
        };
        let calm = prodrome_data::event::TodoId::new("calm").expect("an id");
        let linked = mk_effects_revised::<Record>(
            "sweep",
            judged,
            "ada",
            Effects::Open {
                moves: [(calm, gives_seventy)].into(),
            },
            "moves",
        )
        .expect("effects");
        store.append(stored(linked)).expect("appended");
        let done =
            mk_completed("sweep", day("2026-11-20T12:00:00"), "ada", "").expect("a completion");
        store.append(stored(done)).expect("appended");

        let objects: Vec<serde_json::Value> = store
            .objects()
            .expect("read")
            .iter()
            .map(|(name, envelope)| {
                serde_json::json!({ "hash": name.to_hex(), "text": canonical_envelope(envelope) })
            })
            .collect();
        let objects = serde_json::Value::Array(objects).to_string();
        let replica = Replica::composed(Opening::keeper(&objects).expect("rows")).expect("reads");
        let mut chains = Chains::new();
        let name = ChainName::new("life").expect("a name");
        let policy = prodrome_data::policy::Untrusted::of([]);
        chains.hold(name, Ok((&replica, Marks::default(), policy)));
        let todos = Todos::from_keeper(&objects).expect("reads");
        let now = "2026-12-01T12:00:00";

        let list = todos
            .list(Some(now.to_owned()), "[]", "life", &chains)
            .unwrap_or_else(|_| panic!("a list"));
        let list: serde_json::Value = serde_json::from_str(&list).expect("JSON");
        let mut rows = Vec::new();
        rows_of(&list, &mut rows);
        let number = rows
            .iter()
            .find(|row| row["todo"] == "calm")
            .and_then(|row| row["value"].as_f64())
            .expect("a number");
        let thirty = todos
            .thirty("calm", now, "[]", "life", &chains)
            .unwrap_or_else(|_| panic!("a curve"));
        let thirty: serde_json::Value = serde_json::from_str(&thirty).expect("JSON");
        let knot = thirty["own"]["drawn"]["now"]["v"].as_f64().expect("a knot");

        assert!((number - 0.7).abs() < 1e-9, "the page says {number}");
        assert!((knot - number).abs() < 1e-9, "the curve says {knot}");
    }

    /// Every row of an answer: each object that names a `todo`.
    fn rows_of<'a>(value: &'a serde_json::Value, rows: &mut Vec<&'a serde_json::Value>) {
        match value {
            serde_json::Value::Object(map) if map.contains_key("todo") => rows.push(value),
            serde_json::Value::Object(map) => map.values().for_each(|v| rows_of(v, rows)),
            serde_json::Value::Array(items) => items.iter().for_each(|v| rows_of(v, rows)),
            _ => {}
        }
    }
}
