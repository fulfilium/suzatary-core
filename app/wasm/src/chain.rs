//! A todo chain as the tab's worker holds it: a store of objects at the todo schema, under the
//! policy the box serves it with, and the readings of it a page asks for.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::{Actor, Hash, parse_envelope};
use prodrome_data::instant::instant_of;
use prodrome_wasm_exports::SideReplica;
use serde::Serialize;
use suzatary_api::wire::Order;
use suzatary_record::record::todo_event;
use suzatary_signatures::signatures::{KeyStanding, Trust};
use suzatary_store::replica::held::Node as _;
use suzatary_store::replica::objects::Object;
use suzatary_store::replica::writes::{Answer, Refusal};
use ts_rs::TS;
use wasm_bindgen::prelude::*;

use crate::line_rows::{hash_list, hashes};
use crate::object_rows::Unread;
use crate::signatures::{key_of, root_of};
use crate::{Event, Todos, json, refused};

crate::object_rows::objects_store!(Chain = Event, chain);

/// Where a todo's act the box has not taken stands. Of two acts on one todo the one further from
/// going through is what the todo says, so the order is the join's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
pub(crate) enum Unsent {
    Sending,
    AwaitingTrust,
}

/// What a device's key is to a chain, as far as this tab has heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum ChainStanding {
    /// The chain is not whole here, or the box has not said whom it trusts. Not a refusal.
    Unheard,
    Heard {
        standing: KeyStanding,
    },
}

/// What the tab wrote to a chain that the box has not taken. A signature is counted with what it
/// signs, never beside it.
#[derive(Debug, Serialize, TS)]
pub(crate) struct UnsentWrites {
    /// Where each todo's unsent acts stand; none for an act the box refused.
    #[ts(type = "Record<string, Unsent>")]
    todos: BTreeMap<String, Unsent>,
    acts: Vec<UnsentAct>,
    refused: Vec<RefusedAct>,
    /// How many rest in a prodrome the box no longer serves.
    #[ts(type = "number")]
    stranded: usize,
    /// Every write a reset would lose, by name.
    losses: Vec<String>,
    /// How many wait for this device to be trusted.
    #[ts(type = "number")]
    waiting: usize,
}

#[derive(Debug, Serialize, TS)]
pub(crate) struct UnsentAct {
    todo: String,
    name: String,
    /// Naive UTC to the microsecond.
    at: String,
}

/// What the person did, for an act the box refused: the reading leaves it out, and its line names it.
#[derive(Debug, Serialize, TS)]
pub(crate) struct RefusedAct {
    name: String,
    turn: u32,
    words: String,
    todo: String,
    why: String,
}

#[wasm_bindgen]
impl Chain {
    /// The reading of what stands, the read objects of the landed row and the tab's writes.
    pub fn todos(&self) -> Result<Todos, JsError> {
        Ok(Todos(SideReplica::of(self.0.reading()?.clone())))
    }

    /// What `key`, writing as `actor`, is to this chain under the root the box serves, as
    /// `ChainStanding`.
    pub fn key_standing(&self, actor: &str, key: &str) -> Result<String, JsError> {
        json(&self.standing_of(actor, key)?)
    }

    /// The tab's writes the box has not taken, as `UnsentWrites`.
    pub fn unsent_reading(&self) -> Result<String, JsError> {
        let replica = self.0.replica();
        let untaken: Vec<&Object> = replica
            .untaken()
            .into_iter()
            .map(|own| &own.node)
            .filter(|o| !o.is_signature())
            .collect();
        let held_back: BTreeSet<&Hash> =
            replica.refusals().iter().map(|(o, ..)| o.name()).collect();
        let trusting = resting_on(
            &untaken,
            replica
                .untaken()
                .into_iter()
                .filter_map(|own| match own.answer {
                    Answer::Refused {
                        kind: Refusal::Trust,
                        ..
                    } => Some(own.node.name()),
                    Answer::Unsent
                    | Answer::Refused { .. }
                    | Answer::Taken { .. }
                    | Answer::LetGo => None,
                }),
        );
        let schema = suzatary_record::record::chain_vocabulary();
        let mut todos: BTreeMap<String, Unsent> = BTreeMap::new();
        let mut acts = Vec::new();
        for o in &untaken {
            let Some((todo, at)) =
                parse_envelope::<Event>(&schema, o.literal())
                    .ok()
                    .and_then(|e| {
                        todo_event(&e)
                            .map(|event| (event.todo().as_str().to_owned(), instant_of(event.at())))
                    })
            else {
                continue;
            };
            if held_back.contains(o.name()) {
                continue;
            }
            acts.push(UnsentAct {
                todo: todo.clone(),
                name: o.name().to_hex(),
                at: at.format("%Y-%m-%dT%H:%M:%S%.6f").to_string(),
            });
            let now = if trusting.contains(o.name()) {
                Unsent::AwaitingTrust
            } else {
                Unsent::Sending
            };
            let was = todos.entry(todo).or_insert(now);
            *was = (*was).max(now);
        }
        let refused = replica
            .untaken()
            .into_iter()
            .filter(|own| !own.node.is_signature())
            .filter_map(|own| {
                let why = own.answer.refusal()?;
                let (todo, words) = parse_envelope::<Event>(&schema, own.node.literal())
                    .ok()
                    .and_then(|e| {
                        todo_event(&e)
                            .map(|event| (event.todo().as_str().to_owned(), act_words(event)))
                    })?;
                Some(RefusedAct {
                    name: own.node.name().to_hex(),
                    turn: own.turn,
                    words,
                    todo,
                    why: why.to_owned(),
                })
            })
            .collect();
        json(&UnsentWrites {
            todos,
            acts,
            refused,
            stranded: replica
                .stranded()
                .into_iter()
                .filter(|o| !o.is_signature())
                .count(),
            losses: untaken.iter().map(|o| o.name().to_hex()).collect(),
            waiting: untaken
                .iter()
                .filter(|o| trusting.contains(o.name()))
                .count(),
        })
    }
}

/// What an act did, as a person says it, with the todo it was about.
fn act_words(event: &suzatary_record::record::TodoEvent) -> String {
    use suzatary_record::record::TodoEvent as E;
    let todo = event.todo().as_str();
    match event {
        E::Created(_) => format!("Add “{todo}”"),
        E::Completed(_) => format!("Done on “{todo}”"),
        E::Cancelled(_) => format!("Cancel on “{todo}”"),
        E::Reopened(_) => format!("Reopen on “{todo}”"),
        E::Tended(_) => format!("A pass on “{todo}”"),
        E::SpecRevised(_) | E::EffectsRevised(_) | E::EntryRevised(_) | E::Authored(_) => {
            format!("Edit on “{todo}”")
        }
    }
}

#[wasm_bindgen]
impl Chain {
    /// The names `made` with those of the unsent signatures that sign one of them (JSON arrays of
    /// names): a signature is this tab's when the change it signs is.
    pub fn made_through(&self, made: &str) -> Result<String, JsError> {
        let made = hashes(made, "made")?;
        let replica = self.0.replica();
        let signatures = replica
            .untaken()
            .into_iter()
            .map(|own| &own.node)
            .filter(|o| o.is_signature() && o.rests_on().iter().any(|n| made.contains(n)))
            .map(suzatary_store::replica::held::Node::name);
        let through: BTreeSet<String> = made
            .iter()
            .chain(signatures)
            .map(|name| name.to_hex())
            .collect();
        json(&through)
    }

    /// Of the heads `now` the box names after `was`, those not in `made` (JSON arrays of names),
    /// in the order of `now`.
    pub fn elsewhere(&self, was: &str, now: &str, made: &str) -> Result<String, JsError> {
        let (was, made) = (hashes(was, "was")?, hashes(made, "made")?);
        let now = hash_list(now, "now")?;
        let news: Vec<String> = now
            .iter()
            .filter(|h| !was.contains(*h) && !made.contains(*h))
            .map(|name| name.to_hex())
            .collect();
        json(&news)
    }
}

#[wasm_bindgen]
impl Chain {
    /// `"Same"`, `"Below"`, `"Above"`, `"Apart"` or `"Unknown"`: how the heads `a` stand to `b`
    /// (JSON arrays of names), read off what stands; a set naming an object not held is unknown
    /// to every set but itself.
    pub fn order(&self, a: &str, b: &str) -> Result<String, JsError> {
        let (a, b) = (hashes(a, "a")?, hashes(b, "b")?);
        let replica = self.0.replica();
        let landed = replica.rows().landed().replica().read();
        // What the box refused, and what rests on it, is no object of the reading, so a set naming one
        // is unknown to every other: a fold that rolls a refused act back is not an older fold.
        let refused: BTreeSet<&Hash> = replica.refusals().iter().map(|(o, ..)| o.name()).collect();
        let by: BTreeMap<&Hash, &[Hash]> = landed
            .nodes()
            .map(|n| (n.name(), n.rests_on()))
            .chain(
                replica
                    .standing_own()
                    .into_iter()
                    .filter(|o| !refused.contains(o.node.name()))
                    .map(|o| (o.node.name(), o.node.rests_on())),
            )
            .collect();
        let under = |names: &BTreeSet<Hash>| -> Option<BTreeSet<Hash>> {
            let mut seen = BTreeSet::new();
            let mut left: Vec<Hash> = names.iter().copied().collect();
            while let Some(name) = left.pop() {
                if seen.contains(&name) {
                    continue;
                }
                left.extend(by.get(&name)?.iter().copied());
                seen.insert(name);
            }
            Some(seen)
        };
        let order = if a == b {
            Order::Same
        } else {
            match (under(&a), under(&b)) {
                (Some(_), Some(y)) if a.iter().all(|n| y.contains(n)) => Order::Below,
                (Some(x), Some(_)) if b.iter().all(|n| x.contains(n)) => Order::Above,
                (Some(_), Some(_)) => Order::Apart,
                (None, _) | (_, None) => Order::Unknown,
            }
        };
        json(&order)
    }
}

impl Chain {
    fn standing_of(&self, actor: &str, key: &str) -> Result<ChainStanding, JsError> {
        // A piece of the first pull says the root before any row lands, and no key is
        // registered among no rows.
        let root = self.0.replica().policy().and_then(|p| p.root.clone());
        let (Some(root), true) = (root, self.0.heard()) else {
            return Ok(ChainStanding::Unheard);
        };
        let replica = match self.0.kept() {
            Ok(replica) => replica,
            Err(Unread::Waiting(_)) => return Ok(ChainStanding::Unheard),
            Err(damaged @ Unread::Damaged(_)) => return Err(refused(damaged.to_string())),
        };
        let dag = replica.read().map_err(refused)?.dag;
        let actor = Actor::new(actor).map_err(|e| refused(format!("actor: {e}")))?;
        let standing = Trust::of(dag, &root_of(Some(root))?).everywhere(dag, &actor, &key_of(key)?);
        Ok(ChainStanding::Heard { standing })
    }
}

/// The names of `writes` that are `from` or rest on one, read in one pass after another until
/// none is added.
fn resting_on<'o>(
    writes: &[&'o Object],
    from: impl Iterator<Item = &'o Hash>,
) -> BTreeSet<&'o Hash> {
    let mut found: BTreeSet<&Hash> = from.collect();
    loop {
        let more: Vec<&Hash> = writes
            .iter()
            .filter(|o| !found.contains(o.name()) && o.rests_on().iter().any(|p| found.contains(p)))
            .map(|o| o.name())
            .collect();
        if more.is_empty() {
            return found;
        }
        found.extend(more);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use prodrome_data::event::{Envelope, Hash, canonical, parse_envelope};
    use prodrome_todo::event::mk_completed;
    use suzatary_record::record::Record;
    use suzatary_signatures::chain_skeleton::chain_node;

    use super::{Chain, ChainStanding, KeyStanding};
    use crate::Event;
    use crate::instant;
    use suzatary_store::replica::held::Node as _;
    use suzatary_store::replica::objects::Object;

    fn genesis() -> String {
        format!("Genesis(label='life', nonce='{}')", "0".repeat(32))
    }

    /// The chain's genesis landed, as a pull of it leaves it.
    fn begun() -> Chain {
        let mut chain = Chain::new();
        lands(&mut chain, &[genesis()], 1);
        chain
    }

    /// The box's whole store `prints`, a genesis and then what rests on it, pulled at `epoch` as
    /// the page pulls it: a later epoch starts the device over.
    fn lands(chain: &mut Chain, prints: &[String], epoch: u64) {
        let held = skeleton(chain, prints, epoch, &[]);
        chain.hold(&held, "[]").expect("held");
    }

    /// The box's answer holding the whole skeleton of `prints`, believing all but `untrusted`
    /// under `root`, and the literals of those objects.
    fn box_answer(
        prints: &[String],
        epoch: u64,
        untrusted: &[&str],
        root: Option<&str>,
    ) -> (String, String) {
        let schema = suzatary_record::record::chain_vocabulary();
        let read: Vec<(Hash, Envelope<Event>)> = prints
            .iter()
            .map(|print| {
                let name = *Object::read::<Event>(&schema, print.clone()).name();
                (name, parse_envelope(&schema, print).expect("an envelope"))
            })
            .collect();
        let nodes: Vec<_> = read
            .iter()
            .zip(prints)
            .map(|((name, envelope), print)| chain_node(name, envelope, print.len()))
            .collect();
        let rested: BTreeSet<&String> = nodes.iter().flat_map(|n| &n.parents).collect();
        let heads: Vec<&String> = nodes
            .iter()
            .map(|n| &n.hash)
            .filter(|n| !rested.contains(n))
            .collect();
        let answer = serde_json::json!({
            "nodes": nodes, "heads": { "are": "these", "heads": heads },
            "untrusted": untrusted, "root": root, "geneses": [nodes[0].hash], "epoch": epoch, "since": "Known",
            "frontier": { "digest": format!("{epoch:064x}"), "count": nodes.len() },
            "rest": 0, "size": 0, "weight": 0,
        });
        let held: Vec<_> = nodes
            .iter()
            .zip(prints)
            .map(|(n, print)| serde_json::json!({ "hash": n.hash, "text": print }))
            .collect();
        (answer.to_string(), serde_json::json!(held).to_string())
    }

    /// The skeleton of [`lands`], believing all but `untrusted`; answers the literals it lacks.
    fn skeleton(chain: &mut Chain, prints: &[String], epoch: u64, untrusted: &[&str]) -> String {
        let (answer, held) = box_answer(prints, epoch, untrusted, None);
        if chain.0.replica().rows().overtaken(epoch) {
            chain.start_over().expect("started over");
        }
        chain.piece(&answer, 1.0).expect("a piece");
        chain.land().expect("landed");
        held
    }

    /// A pull says whom the box trusts with its first piece, before any row lands and before the
    /// literals are here. Until the chain is whole a key has no standing, not an untrusted one.
    #[test]
    fn a_key_has_no_standing_until_the_chain_is_whole() {
        let key = "1".repeat(64);
        let standing = |chain: &Chain| chain.standing_of("ada", &key).expect("read");
        let (answer, held) = box_answer(&[genesis()], 1, &[], Some(&key));
        let mut chain = Chain::new();
        assert_eq!(standing(&chain), ChainStanding::Unheard);
        chain.piece(&answer, 1.0).expect("a piece");
        assert_eq!(standing(&chain), ChainStanding::Unheard);
        chain.land().expect("landed");
        assert_eq!(standing(&chain), ChainStanding::Unheard);
        chain.hold(&held, "[]").expect("held");
        assert_eq!(
            standing(&chain),
            ChainStanding::Heard {
                standing: KeyStanding::Untrusted
            }
        );
    }

    /// A chain still waiting for objects gives no note; a damaged one gives it.
    #[test]
    fn a_waiting_chain_is_no_failure_and_a_damaged_one_is() {
        let answered = |chain: &Chain| {
            crate::chains::Chains::new()
                .hold_chain("life", chain)
                .expect("answered")
        };
        let mut waiting = Chain::new();
        skeleton(&mut waiting, &[genesis()], 1, &[]);
        assert_eq!(answered(&waiting), r#"{"type":"Unheld"}"#);

        let mut damaged = Chain::new();
        let held = skeleton(&mut damaged, &[genesis()], 1, &[""]);
        damaged.hold(&held, "[]").expect("held");
        assert!(answered(&damaged).starts_with(r#"{"type":"Failed","why":"untrusted: "#));
    }

    fn act(chain: &mut Chain, todo: &str, note: &str) {
        let at = instant("2026-11-20T09:00:00").expect("an instant");
        let event = mk_completed::<Record>(todo, at, "owner", note).expect("an event");
        let event = canonical(&event);
        let appended: serde_json::Value = serde_json::from_str(
            &chain
                .append(&serde_json::json!([event]).to_string())
                .expect("sealed"),
        )
        .expect("json");
        let made = appended["made"].as_array().expect("made");
        assert_eq!(made.len(), 1, "no twin");
        let literals = serde_json::json!([made[0]["literal"]]).to_string();
        chain
            .apply(&chain.writing(&literals).expect("a frame"))
            .expect("kept");
    }

    #[test]
    fn a_refused_act_done_again_is_handed_to_the_box_again() {
        let mut chain = begun();
        act(&mut chain, "alpha", "first");
        let first = named(&chain, "alpha");
        chain.refuse(&posted(&first), "no").expect("refused");
        act(&mut chain, "alpha", "first");
        let read = reading(&chain);
        assert_eq!(read["todos"], serde_json::json!({ "alpha": "Sending" }));
        let rows: Vec<Vec<serde_json::Value>> =
            serde_json::from_str(&chain.0.unsent().expect("unsent")).expect("json");
        let sent: Vec<_> = rows
            .iter()
            .flatten()
            .map(|r| (&r["hash"], &r["turn"]))
            .collect();
        assert_eq!(serde_json::json!(sent), serde_json::json!([[first[0], 1]]));
    }

    /// The post of `names`, each in its first turn.
    fn posted(names: &[String]) -> String {
        let turns: Vec<_> = names.iter().map(|name| (name, 0)).collect();
        serde_json::json!(turns).to_string()
    }

    /// The box's `receipt` for a post of what `chain` has to send.
    fn answered(chain: &mut Chain, receipt: &serde_json::Value) {
        let rows: Vec<Vec<serde_json::Value>> =
            serde_json::from_str(&chain.0.unsent().expect("unsent")).expect("json");
        let sent: Vec<_> = rows
            .iter()
            .flatten()
            .map(|r| (&r["hash"], &r["turn"]))
            .collect();
        chain
            .answered(&receipt.to_string(), &serde_json::json!(sent).to_string())
            .expect("answered");
    }

    fn reading(chain: &Chain) -> serde_json::Value {
        serde_json::from_str(&chain.unsent_reading().expect("read")).expect("json")
    }

    /// The name of the unsent act on `todo` sealed with `note`, read off the reading's acts.
    fn named(chain: &Chain, todo: &str) -> Vec<String> {
        reading(chain)["acts"]
            .as_array()
            .expect("acts")
            .iter()
            .filter(|a| a["todo"] == todo)
            .map(|a| a["name"].as_str().expect("a name").to_owned())
            .collect()
    }

    /// Each todo says where its acts stand, the worst of them: one on its way, one waiting for
    /// this device's key; the acts the box refused for good stand in no todo, and a reset still
    /// loses them; a write let go is no loss and names no todo; every other act is listed with
    /// its instant.
    #[test]
    fn the_unsent_reading_says_where_each_act_stands() {
        let mut chain = begun();
        act(&mut chain, "alpha", "a");
        act(&mut chain, "beta", "b");
        act(&mut chain, "gamma", "c1");
        let first = named(&chain, "gamma");
        act(&mut chain, "gamma", "c2");
        act(&mut chain, "delta", "d");
        let beta = named(&chain, "beta");
        let receipt = serde_json::json!({
            "heads": [], "adopted": [], "already": [],
            "refused": [{ "hash": beta[0], "reason": "a key", "kind": "trust" }],
            "since": "Known", "frontier": { "digest": "9".repeat(64), "count": 1 },
            "epoch": 1,
        });
        answered(&mut chain, &receipt);
        let frame = chain
            .let_go(&serde_json::json!(named(&chain, "delta")).to_string())
            .expect("planned");
        chain.apply(&frame).expect("kept");
        let gamma = named(&chain, "gamma");
        chain.refuse(&posted(&first), "no").expect("refused");
        let read = reading(&chain);
        assert_eq!(
            read["todos"],
            serde_json::json!({ "alpha": "Sending", "beta": "AwaitingTrust" }),
            "gamma names no todo: the reading leaves its refused acts out"
        );
        assert_eq!(read["waiting"], 1);
        assert_eq!(read["stranded"], 0);
        let losses: std::collections::BTreeSet<String> = read["losses"]
            .as_array()
            .expect("losses")
            .iter()
            .map(|l| l.as_str().expect("a name").to_owned())
            .collect();
        let expected: std::collections::BTreeSet<String> = ["alpha", "beta"]
            .iter()
            .flat_map(|t| named(&chain, t))
            .chain(gamma)
            .collect();
        assert_eq!(losses.len(), 4);
        assert_eq!(losses, expected, "a write let go is no loss");
        assert!(
            read["acts"]
                .as_array()
                .expect("acts")
                .iter()
                .all(|a| { a["at"] == "2026-11-20T09:00:00.000000" && a["todo"] != "delta" })
        );
    }

    /// The journey of a write the box refuses: the act stands in the rows with the box's words, the
    /// reading leaves it out and names it once, and the todo reads as before the tap.
    #[test]
    fn an_act_the_box_refuses_comes_back_and_is_named_once() {
        let mut chain = begun();
        act(&mut chain, "alpha", "a");
        let sent = named(&chain, "alpha");
        let read = |chain: &Chain| -> serde_json::Value {
            serde_json::from_str(&chain.0.tips().expect("tips")).expect("json")
        };
        assert_eq!(read(&chain)["excluded"], serde_json::json!([]));
        chain.refuse(&posted(&sent), "no").expect("refused");
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&chain.0.standing().expect("rows")).expect("json");
        let marked: Vec<&serde_json::Value> =
            rows.iter().filter(|r| r["refused"].is_string()).collect();
        assert_eq!(marked.len(), 1, "the act stands, marked");
        assert_eq!(marked[0]["hash"], sent[0].as_str());
        assert_eq!(marked[0]["refused"], "no");
        let excluded = read(&chain)["excluded"].clone();
        assert_eq!(excluded.as_array().map(Vec::len), Some(1), "named once");
        assert_eq!(excluded[0]["name"], sent[0].as_str());
        assert_eq!(excluded[0]["why"], "no", "in the box's words");
        assert_eq!(excluded[0]["cure"], "Reset", "a reset lets go of it");
        let refused = reading(&chain)["refused"].clone();
        assert_eq!(refused[0]["todo"], "alpha");
        assert_eq!(
            refused[0]["why"], "no",
            "the page draws the box's reason under the todo"
        );
    }

    /// The phone's red box. An act the box took is rewritten there by a migration, under a new name
    /// and resting on a new object: the device starts over, reloads, and then leaves nothing out and
    /// stands on what the box holds, while an act the box never took is still handed over.
    #[test]
    fn after_a_migration_a_device_shows_what_the_box_shows() {
        let mut chain = begun();
        act(&mut chain, "alpha", "a");
        let taken = named(&chain, "alpha");
        let receipt = serde_json::json!({
            "heads": [], "adopted": taken, "already": [], "refused": [], "since": "Known",
            "frontier": { "digest": "9".repeat(64), "count": 2 }, "epoch": 1,
        });
        answered(&mut chain, &receipt);

        let mut box_after = begun();
        act(&mut box_after, "alpha", "a, as the release writes it");
        let mut store = vec![genesis()];
        store.extend(prints(&box_after));
        lands(&mut chain, &store, 2);

        let mut opened = Chain::new();
        opened
            .load(Some(chain.snapshot().expect("printed")), &[])
            .expect("read");
        lands(&mut opened, &store, 2);
        for device in [&mut chain, &mut opened] {
            let tips: serde_json::Value =
                serde_json::from_str(&device.0.tips().expect("tips")).expect("json");
            assert_eq!(tips["excluded"], serde_json::json!([]));
            let shown: BTreeSet<String> = device
                .0
                .standing_rows()
                .expect("rows")
                .iter()
                .map(|(_, text, _)| (*text).to_owned())
                .collect();
            assert_eq!(shown, store.iter().cloned().collect());
            act(device, "beta", "b");
            lands(device, &store, 3);
            assert_eq!(named(device, "beta").len(), 1, "never taken, never dropped");
        }
    }

    /// An act never sent, made on an act the box took and a migration then rewrote. The box can never
    /// take it, so the page is told of it once the new rows land, and not while the device waits for
    /// them; it stays on the device.
    #[test]
    fn an_unsent_act_made_on_a_rewritten_one_is_told_and_kept() {
        let mut chain = begun();
        act(&mut chain, "alpha", "a");
        let taken = named(&chain, "alpha");
        let receipt = serde_json::json!({
            "heads": [], "adopted": taken, "already": [], "refused": [], "since": "Known",
            "frontier": { "digest": "9".repeat(64), "count": 2 }, "epoch": 1,
        });
        answered(&mut chain, &receipt);
        act(&mut chain, "alpha", "b, made with no network");
        assert_eq!(
            reading(&chain)["stranded"],
            0,
            "the write it rests on stands"
        );

        let mut waiting = Chain::new();
        waiting
            .load(Some(chain.snapshot().expect("printed")), &[])
            .expect("read");
        waiting.0.start_over().expect("over");
        assert_eq!(reading(&waiting)["stranded"], 0, "the rows have not landed");

        let mut box_after = begun();
        act(&mut box_after, "alpha", "a, as the release writes it");
        let mut store = vec![genesis()];
        store.extend(prints(&box_after));
        lands(&mut chain, &store, 2);
        let read = reading(&chain);
        assert_eq!(read["stranded"], 1);
        assert_eq!(read["losses"].as_array().map(Vec::len), Some(1));
    }

    fn prints(chain: &Chain) -> Vec<String> {
        let own = chain.0.replica().own();
        own.map(|o| o.node.literal().to_owned()).collect()
    }

    /// A signature is this tab's when the change it signs is, and only then.
    #[test]
    fn a_signature_is_made_here_when_the_change_it_signs_is() {
        let mut chain = begun();
        act(&mut chain, "alpha", "a");
        act(&mut chain, "beta", "b");
        let (alpha, beta) = (named(&chain, "alpha"), named(&chain, "beta"));
        let secret = prodrome_dag::sign::Secret::new(&"7".repeat(64)).expect("a seed");
        let signature = |name: &str| {
            let signed = secret.sign(&prodrome_data::event::Hash::new(name).expect("a name"));
            super::super::signatures::signed(
                name,
                secret.public().as_str(),
                signed.signature.as_str(),
            )
            .map(|s| serde_json::from_str::<serde_json::Value>(&s).expect("json"))
            .expect("a signature")
        };
        let (of_alpha, of_beta) = (signature(&alpha[0]), signature(&beta[0]));
        let literals = serde_json::json!([of_alpha["text"], of_beta["text"]]).to_string();
        chain
            .apply(&chain.writing(&literals).expect("a frame"))
            .expect("kept");
        let signing = |made: &[String]| -> Vec<String> {
            serde_json::from_str(
                &chain
                    .made_through(&serde_json::json!(made).to_string())
                    .expect("read"),
            )
            .expect("json")
        };
        let sorted = |mut names: Vec<String>| {
            names.sort();
            names
        };
        assert_eq!(
            signing(&alpha),
            sorted(vec![
                alpha[0].clone(),
                of_alpha["hash"].as_str().expect("a name").to_owned()
            ])
        );
        assert_eq!(signing(&[]), Vec::<String>::new());
    }

    proptest::proptest! {
        /// `elsewhere` is the old `now.filter(h => !was.includes(h) && !made.has(h))` over names
        /// drawn from six, so a head is often in `was`, in `made`, in both and repeated in `now`.
        #[test]
        fn elsewhere_keeps_the_heads_after_was_that_this_tab_did_not_make(
            was in proptest::collection::vec(0usize..6, 0..6),
            now in proptest::collection::vec(0usize..6, 0..8),
            made in proptest::collection::vec(0usize..6, 0..6),
        ) {
            let name = |i: usize| format!("{i:x}").repeat(64);
            let names = |ix: &[usize]| ix.iter().map(|&i| name(i)).collect::<Vec<_>>();
            let expected: Vec<String> = names(&now)
                .into_iter()
                .filter(|h| !names(&was).contains(h) && !names(&made).contains(h))
                .collect();
            let got = begun()
                .elsewhere(
                    &serde_json::json!(names(&was)).to_string(),
                    &serde_json::json!(names(&now)).to_string(),
                    &serde_json::json!(names(&made)).to_string(),
                )
                .expect("read");
            proptest::prop_assert_eq!(serde_json::from_str::<Vec<String>>(&got).expect("json"), expected);
        }
    }
}
