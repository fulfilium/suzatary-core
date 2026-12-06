//! A todo chain as the tab's worker holds it: a store of objects at the todo schema, under the
//! policy the box serves it with, and the readings of it a page asks for.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::{Hash, parse_envelope};
use prodrome_data::instant::instant_of;
use suzatary_api::wire::Order;
use suzatary_record::record::todo_event;
use suzatary_signatures::chain_skeleton::ChainHeader;
use suzatary_skeleton::replica::Skeletal;
use suzatary_store::replica::held::Node as _;
use suzatary_store::replica::objects::{Move, Object};
use suzatary_store::replica::writes::{Answer, Refusal};
use wasm_bindgen::prelude::*;

use suzatary_signatures::signatures::KeyStanding;

use crate::line_rows::{hash_list, hashes};
use crate::{Event, Todos, json, refused};

crate::object_rows::objects_store!(Chain = Event, chain);

/// Where a todo's act the box has not taken stands. Of two acts on one todo the one further from
/// going through is what the todo says, so the order is the join's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
enum Unsent {
    Sending,
    AwaitingTrust,
    Refused,
}

#[wasm_bindgen]
impl Chain {
    /// The reading of what stands, the read objects of the landed row and the tab's writes.
    pub fn todos(&self) -> Result<Todos, JsError> {
        Todos::new(&self.0.standing().map_err(refused)?)
    }

    /// `{todos, acts, refused, blocked, stranded, losses, waiting}`: per todo where its unsent
    /// acts stand; each unsent act's todo, object name and instant (naive UTC to the microsecond); the box's sentences for what it refused for good; how many writes those refusals
    /// hold back; how many rest in a prodrome the box no longer serves; every write a reset would
    /// lose, by name; and how many wait for this device to be trusted. A signature is counted
    /// with what it signs, never beside it.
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
                    Answer::Unsent | Answer::Refused { .. } | Answer::Taken | Answer::LetGo => None,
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
            acts.push(serde_json::json!({
                "todo": todo,
                "name": o.name().as_str(),
                "at": at.format("%Y-%m-%dT%H:%M:%S%.6f").to_string(),
            }));
            let now = if held_back.contains(o.name()) {
                Unsent::Refused
            } else if trusting.contains(o.name()) {
                Unsent::AwaitingTrust
            } else {
                Unsent::Sending
            };
            let was = todos.entry(todo).or_insert(now);
            *was = (*was).max(now);
        }
        // Each refusal for good and each write it or a let-go holds back, derived as they stand now, one sentence per
        // write and none for a signature.
        let refusals: Vec<String> = replica
            .refusals()
            .into_iter()
            .filter(|(o, ..)| !o.is_signature())
            .map(|(_, _, reason)| reason)
            .collect();
        json(&serde_json::json!({
            "todos": todos,
            "acts": acts,
            "refused": refusals,
            "blocked": untaken.iter().filter(|o| held_back.contains(o.name())).count(),
            "stranded": replica.stranded().into_iter().filter(|o| !o.is_signature()).count(),
            "losses": untaken.iter().map(|o| o.name().as_str()).collect::<Vec<_>>(),
            "waiting": untaken.iter().filter(|o| trusting.contains(o.name())).count(),
        }))
    }
}

#[wasm_bindgen]
impl Chain {
    /// The frame of `own`, [`EarlierChain::own_writes`]'s answer, made and not taken: the replica
    /// takes it through [`Chain::apply`] once kept. A write already held keeps its furthest answer.
    pub fn carry(&self, own: &str) -> Result<Vec<u8>, JsError> {
        #[derive(serde::Deserialize)]
        struct Carried {
            literal: String,
            answer: suzatary_store::replica::writes::Answer,
        }
        let carried: Vec<Carried> = crate::parsed("own", own)?;
        let schema = suzatary_record::record::chain_vocabulary();
        let owned = carried
            .into_iter()
            .map(|c| suzatary_store::replica::writes::Own {
                node: Object::read::<Event>(&schema, c.literal),
                answer: c.answer,
            })
            .collect();
        crate::object_rows::framed(&Move::<Skeletal<ChainHeader>>::Own(owned))
    }
}

/// A chain as an earlier build kept it, as whole objects: read only for the writes it carries.
#[wasm_bindgen]
#[derive(Default)]
pub struct EarlierChain(crate::object_rows::Store<Event, Object, true>);

#[wasm_bindgen]
impl EarlierChain {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> EarlierChain {
        EarlierChain::default()
    }

    /// The snapshot `bytes` (none for the empty one) and then `frames`, refused where they do not read.
    pub fn load(&mut self, bytes: Option<Vec<u8>>, frames: &[u8]) -> Result<(), JsError> {
        self.0.load(bytes, frames).map(|_| ())
    }

    /// `[{hash, literal, answer}]`: every write this tab made, with the box's answer to it.
    pub fn own_writes(&self) -> Result<String, JsError> {
        json(
            &self
                .0
                .replica()
                .own()
                .map(|own| serde_json::json!({ "hash": own.node.name().as_str(), "literal": own.node.literal(), "answer": own.answer }))
                .collect::<Vec<_>>(),
        )
    }
}

/// Whether an act may be sealed onto a chain, as the box would decide its signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sealing {
    /// The box names no root, so the chain's writes go unsigned.
    Unsigned,
    /// A root is named and this device keeps no key.
    Keyless,
    Trusted,
    Untrusted,
    Revoked,
}

/// What the page does with a `Sealing`: seal the act, refuse it, or refuse it unless an exchange
/// with the box first makes the key trusted.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "type")]
enum Admission {
    Admitted,
    Pending { why: &'static str },
    Refused { why: &'static str },
}

impl From<Sealing> for Admission {
    fn from(sealing: Sealing) -> Admission {
        match sealing {
            Sealing::Unsigned | Sealing::Trusted => Admission::Admitted,
            Sealing::Keyless => Admission::Refused {
                why: "this browser cannot sign what it writes (it holds no key yet), so the box would refuse it",
            },
            Sealing::Revoked => Admission::Pending {
                why: "this device's key was revoked, so nothing it writes is taken",
            },
            Sealing::Untrusted => Admission::Pending {
                why: "this device is not trusted to write yet: trust it from Settings → This device with the code from the box, or ask there, then tap its card on a trusted device",
            },
        }
    }
}

#[wasm_bindgen]
impl Chain {
    /// `{type: "Admitted"}`, or `{type: "Pending" | "Refused", why}`: whether an act written as
    /// `actor` and signed by `key` (`undefined`: none kept) would be taken, read off what stands
    /// under the root the box names, as the box reads the key of a vouching device. A pending
    /// answer reads admitted after an exchange if the box has since trusted the key.
    pub fn admission(&self, actor: &str, key: Option<String>) -> Result<String, JsError> {
        json(&Admission::from(self.sealing(actor, key)?))
    }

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
        let through: BTreeSet<&str> = made.iter().chain(signatures).map(Hash::as_str).collect();
        json(&through)
    }

    /// Of the heads `now` the box names after `was`, those not in `made` (JSON arrays of names),
    /// in the order of `now`.
    pub fn elsewhere(&self, was: &str, now: &str, made: &str) -> Result<String, JsError> {
        let (was, made) = (hashes(was, "was")?, hashes(made, "made")?);
        let now = hash_list(now, "now")?;
        let news: Vec<&str> = now
            .iter()
            .filter(|h| !was.contains(*h) && !made.contains(*h))
            .map(Hash::as_str)
            .collect();
        json(&news)
    }
}

impl Chain {
    fn sealing(&self, actor: &str, key: Option<String>) -> Result<Sealing, JsError> {
        let Some(root) = self.0.replica().policy().and_then(|p| p.root.clone()) else {
            return Ok(Sealing::Unsigned);
        };
        let Some(key) = key else {
            return Ok(Sealing::Keyless);
        };
        Ok(match self.todos()?.standing_of(Some(root), actor, &key)? {
            KeyStanding::Trusted => Sealing::Trusted,
            KeyStanding::Untrusted => Sealing::Untrusted,
            KeyStanding::Revoked => Sealing::Revoked,
        })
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
        let by: BTreeMap<&Hash, &[Hash]> = landed
            .nodes()
            .map(|n| (n.name(), n.rests_on()))
            .chain(
                replica
                    .standing_own()
                    .into_iter()
                    .map(|o| (o.name(), o.rests_on())),
            )
            .collect();
        let under = |names: &BTreeSet<Hash>| -> Option<BTreeSet<Hash>> {
            let mut seen = BTreeSet::new();
            let mut left: Vec<Hash> = names.iter().cloned().collect();
            while let Some(name) = left.pop() {
                if seen.contains(&name) {
                    continue;
                }
                left.extend(by.get(&name)?.iter().cloned());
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
    use super::Chain;
    use crate::Event;
    use crate::lifecycle::lifecycle;
    use suzatary_store::replica::held::Node as _;
    use suzatary_store::replica::objects::Object;

    /// The chain's genesis landed, as a pull of it leaves it.
    fn begun() -> Chain {
        let genesis = format!("Genesis(label='life', nonce='{}')", "0".repeat(32));
        let schema = suzatary_record::record::chain_vocabulary();
        let hash = Object::read::<Event>(&schema, genesis.clone())
            .name()
            .as_str()
            .to_owned();
        let answer = serde_json::json!({
            "nodes": [{ "hash": hash, "parents": [], "size": genesis.len(), "header": { "node": "structure", "kind": "Genesis" } }],
            "heads": { "are": "these", "heads": [hash] }, "untrusted": [], "root": null,
            "geneses": [hash], "epoch": 1, "since": "Known",
            "frontier": { "digest": "9".repeat(64), "count": 1 },
            "rest": 0, "size": 0, "weight": 0,
        });
        let mut chain = Chain::new();
        chain.piece(&answer.to_string(), 1.0).expect("a piece");
        chain.land().expect("landed");
        let held = serde_json::json!([{ "hash": hash, "text": genesis }]);
        chain.hold(&held.to_string(), "[]").expect("held");
        chain
    }

    fn act(chain: &mut Chain, todo: &str, note: &str) {
        let event =
            lifecycle("Completed", todo, "2026-11-20T09:00:00", "owner", note).expect("an event");
        let changes: Vec<serde_json::Value> = serde_json::from_str(
            &chain
                .append(&serde_json::json!([event]).to_string())
                .expect("sealed"),
        )
        .expect("json");
        assert_eq!(changes.len(), 1, "no twin");
        let literals = serde_json::json!([changes[0]["literal"]]).to_string();
        chain
            .apply(&chain.writing(&literals).expect("a frame"))
            .expect("kept");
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
    /// this device's key, one refused for good with the act resting on it held back and named; a
    /// write let go is no loss and names no todo; every act is listed with its instant.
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
        });
        chain.answered(&receipt.to_string()).expect("answered");
        let frame = chain
            .let_go(&serde_json::json!(named(&chain, "delta")).to_string())
            .expect("planned");
        chain.apply(&frame).expect("kept");
        chain
            .refuse(&serde_json::json!(first).to_string(), "no")
            .expect("refused");
        let read = reading(&chain);
        assert_eq!(
            read["todos"],
            serde_json::json!({ "alpha": "Sending", "beta": "AwaitingTrust", "gamma": "Refused" })
        );
        let refused: Vec<&str> = read["refused"]
            .as_array()
            .expect("refused")
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        assert_eq!(
            refused.len(),
            2,
            "the refused act and the one resting on it, each named"
        );
        assert!(refused.contains(&"no"));
        assert!(
            refused
                .iter()
                .any(|r| r.starts_with("it rests on ") && r.ends_with("which the box refused: no"))
        );
        assert_eq!(
            read["blocked"], 2,
            "the second of gamma's acts rests on the first"
        );
        assert_eq!(read["waiting"], 1);
        assert_eq!(read["stranded"], 0);
        let losses: std::collections::BTreeSet<String> = read["losses"]
            .as_array()
            .expect("losses")
            .iter()
            .map(|l| l.as_str().expect("a name").to_owned())
            .collect();
        let expected: std::collections::BTreeSet<String> = ["alpha", "beta", "gamma"]
            .iter()
            .flat_map(|t| named(&chain, t))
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

    /// Under no root an act goes unsigned; a signature is this tab's when the change it signs
    /// is, and only then.
    #[test]
    fn a_signature_is_made_here_when_the_change_it_signs_is() {
        let mut chain = begun();
        assert_eq!(
            chain.admission("owner", None).ok().as_deref(),
            Some(r#"{"type":"Admitted"}"#)
        );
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

    /// A snapshot of a chain in the form before the skeleton, as a build kept it: its genesis landed,
    /// two writes the box has not taken, `act 1` and `act 2`, the second refused for good as "no".
    /// That form is fixed, so these bytes are too (`web/test/earlierchain.ts` holds the same).
    const EARLIER: &[u8] = &[
        2, 0, 0, 0, 0, 1, 208, 111, 42, 77, 108, 249, 174, 172, 191, 144, 241, 143, 176, 46, 43,
        247, 113, 96, 90, 167, 172, 60, 95, 204, 56, 190, 161, 243, 186, 60, 38, 0, 0, 1, 208, 111,
        42, 77, 108, 249, 174, 172, 191, 144, 241, 143, 176, 46, 43, 247, 113, 96, 90, 167, 172,
        60, 95, 204, 56, 190, 161, 243, 186, 60, 38, 0, 63, 71, 101, 110, 101, 115, 105, 115, 40,
        108, 97, 98, 101, 108, 61, 39, 108, 105, 102, 101, 39, 44, 32, 110, 111, 110, 99, 101, 61,
        39, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48,
        48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 39, 41, 1, 1, 1, 208, 111, 42, 77, 108, 249, 174,
        172, 191, 144, 241, 143, 176, 46, 43, 247, 113, 96, 90, 167, 172, 60, 95, 204, 56, 190,
        161, 243, 186, 60, 38, 0, 1, 208, 111, 42, 77, 108, 249, 174, 172, 191, 144, 241, 143, 176,
        46, 43, 247, 113, 96, 90, 167, 172, 60, 95, 204, 56, 190, 161, 243, 186, 60, 38, 0, 1, 1,
        0, 1, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153,
        153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 1, 0, 0, 0, 0,
        2, 12, 237, 126, 87, 13, 30, 34, 127, 180, 12, 164, 90, 51, 188, 65, 119, 55, 101, 167, 42,
        139, 161, 126, 213, 119, 230, 254, 128, 211, 116, 164, 177, 1, 208, 111, 42, 77, 108, 249,
        174, 172, 191, 144, 241, 143, 176, 46, 43, 247, 113, 96, 90, 167, 172, 60, 95, 204, 56,
        190, 161, 243, 186, 60, 38, 0, 1, 208, 111, 42, 77, 108, 249, 174, 172, 191, 144, 241, 143,
        176, 46, 43, 247, 113, 96, 90, 167, 172, 60, 95, 204, 56, 190, 161, 243, 186, 60, 38, 0,
        186, 1, 67, 104, 97, 110, 103, 101, 40, 103, 101, 110, 101, 115, 105, 115, 61, 39, 100, 48,
        54, 102, 50, 97, 52, 100, 54, 99, 102, 57, 97, 101, 97, 99, 98, 102, 57, 48, 102, 49, 56,
        102, 98, 48, 50, 101, 50, 98, 102, 55, 55, 49, 54, 48, 53, 97, 97, 55, 97, 99, 51, 99, 53,
        102, 99, 99, 51, 56, 98, 101, 97, 49, 102, 51, 98, 97, 51, 99, 50, 54, 48, 48, 39, 44, 32,
        100, 101, 112, 115, 61, 40, 41, 44, 32, 101, 118, 101, 110, 116, 61, 67, 111, 109, 112,
        108, 101, 116, 101, 100, 40, 116, 111, 100, 111, 61, 39, 98, 101, 116, 97, 39, 44, 32, 97,
        116, 61, 100, 97, 116, 101, 116, 105, 109, 101, 40, 50, 48, 50, 54, 44, 32, 49, 49, 44, 32,
        50, 48, 44, 32, 57, 44, 32, 48, 44, 32, 48, 41, 44, 32, 97, 99, 116, 111, 114, 61, 39, 111,
        119, 110, 101, 114, 39, 44, 32, 110, 111, 116, 101, 61, 39, 97, 99, 116, 32, 50, 39, 41,
        41, 1, 2, 2, 110, 111, 243, 252, 35, 28, 176, 106, 77, 139, 52, 179, 60, 140, 63, 8, 181,
        62, 180, 245, 205, 23, 144, 202, 77, 171, 211, 145, 7, 87, 190, 72, 222, 12, 1, 208, 111,
        42, 77, 108, 249, 174, 172, 191, 144, 241, 143, 176, 46, 43, 247, 113, 96, 90, 167, 172,
        60, 95, 204, 56, 190, 161, 243, 186, 60, 38, 0, 1, 208, 111, 42, 77, 108, 249, 174, 172,
        191, 144, 241, 143, 176, 46, 43, 247, 113, 96, 90, 167, 172, 60, 95, 204, 56, 190, 161,
        243, 186, 60, 38, 0, 187, 1, 67, 104, 97, 110, 103, 101, 40, 103, 101, 110, 101, 115, 105,
        115, 61, 39, 100, 48, 54, 102, 50, 97, 52, 100, 54, 99, 102, 57, 97, 101, 97, 99, 98, 102,
        57, 48, 102, 49, 56, 102, 98, 48, 50, 101, 50, 98, 102, 55, 55, 49, 54, 48, 53, 97, 97, 55,
        97, 99, 51, 99, 53, 102, 99, 99, 51, 56, 98, 101, 97, 49, 102, 51, 98, 97, 51, 99, 50, 54,
        48, 48, 39, 44, 32, 100, 101, 112, 115, 61, 40, 41, 44, 32, 101, 118, 101, 110, 116, 61,
        67, 111, 109, 112, 108, 101, 116, 101, 100, 40, 116, 111, 100, 111, 61, 39, 97, 108, 112,
        104, 97, 39, 44, 32, 97, 116, 61, 100, 97, 116, 101, 116, 105, 109, 101, 40, 50, 48, 50,
        54, 44, 32, 49, 49, 44, 32, 50, 48, 44, 32, 57, 44, 32, 48, 44, 32, 48, 41, 44, 32, 97, 99,
        116, 111, 114, 61, 39, 111, 119, 110, 101, 114, 39, 44, 32, 110, 111, 116, 101, 61, 39, 97,
        99, 116, 32, 49, 39, 41, 41, 0, 1, 0, 0, 1, 153, 153, 153, 153, 153, 153, 153, 153, 153,
        153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153, 153,
        153, 153, 153, 153, 153, 0, 0,
    ];

    /// A copy of the form before the skeleton holds writes the box has not taken, one refused for
    /// good in the box's words. Carried into a chain of this form, each is held again with its
    /// answer: nothing a device had not sent is lost, and the refusal is still named.
    #[test]
    fn an_earlier_copy_is_carried_with_every_answer() {
        let bytes = EARLIER.to_vec();
        let mut read = super::EarlierChain::new();
        read.load(Some(bytes), &[]).expect("the earlier form reads");
        let own = read.own_writes().expect("own writes");
        let mut chain = begun();
        let frame = chain.carry(&own).expect("a frame");
        chain.apply(&frame).expect("kept");
        let read = reading(&chain);
        assert_eq!(
            read["todos"],
            serde_json::json!({ "alpha": "Sending", "beta": "Refused" })
        );
        assert_eq!(read["refused"], serde_json::json!(["no"]));
        assert_eq!(read["losses"].as_array().expect("losses").len(), 2);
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
