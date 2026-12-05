//! The tab's memoised blocks by the core's rules: a node's content name, the Prodrome's
//! `memo::name`, so a tree named in the tab is named as the core names it; and the worker's
//! account of the rendered blocks a device keeps, [`Blocks`]. The host reads and writes the
//! device's rows and answers the box; every decision on what they say is made here.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use prodrome_data::event::Hash;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use crate::{json, refused};

/// `memo::name` of the node's own bytes and its children's names in order; a child that is not
/// 64 lowercase hex is refused.
#[wasm_bindgen]
pub fn memo_name(own: &str, children: Vec<String>) -> Result<String, JsError> {
    let children = children
        .into_iter()
        .map(Hash::new)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| refused(e.to_string()))?;
    Ok(prodrome_memo::name(own.as_bytes(), &children)
        .as_str()
        .to_owned())
}

/// The keys the worker's table holds before the least recently used go.
const KEPT: usize = 2048;

/// What the table says of one key. A key the box answered with two different words is disputed
/// for good, whether the table still holds its neighbours' words or not: neither answer is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Standing {
    Words(String),
    Disputed,
}

impl Standing {
    /// The union of two caches' words at one key: commutative, associative and idempotent.
    fn join(self, other: Standing) -> Standing {
        match (self, other) {
            (Standing::Words(a), Standing::Words(b)) if a == b => Standing::Words(a),
            (Standing::Words(_) | Standing::Disputed, Standing::Words(_) | Standing::Disputed) => {
                Standing::Disputed
            }
        }
    }
}

/// What a join left at its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Joined {
    Words,
    /// The key was disputed before.
    Disputed,
    /// This join disputed it: the box is told once.
    Found,
}

/// Keys with their [`Standing`]. The words of the least recently used keys go past `capacity`; a
/// disputed key holds no words, so it is kept whatever the capacity, and stays disputed.
struct Table {
    capacity: usize,
    words: HashMap<String, (u64, String)>,
    recent: BTreeMap<u64, String>,
    disputed: BTreeSet<String>,
    clock: u64,
}

impl Table {
    fn new(capacity: usize) -> Table {
        Table {
            capacity,
            words: HashMap::new(),
            recent: BTreeMap::new(),
            disputed: BTreeSet::new(),
            clock: 0,
        }
    }

    fn take(&mut self, key: &str) -> Option<Standing> {
        if self.disputed.contains(key) {
            return Some(Standing::Disputed);
        }
        let (at, html) = self.words.remove(key)?;
        self.recent.remove(&at);
        Some(Standing::Words(html))
    }

    fn touch(&mut self, key: &str, standing: Standing) {
        match standing {
            Standing::Words(html) => {
                self.clock += 1;
                self.recent.insert(self.clock, key.to_owned());
                self.words.insert(key.to_owned(), (self.clock, html));
            }
            Standing::Disputed => {
                self.disputed.insert(key.to_owned());
            }
        }
    }

    fn get(&mut self, key: &str) -> Option<Standing> {
        let standing = self.take(key)?;
        self.touch(key, standing.clone());
        Some(standing)
    }

    /// Forgets the words of `key`, not a dispute.
    fn remove(&mut self, key: &str) {
        if !self.disputed.contains(key) {
            self.take(key);
        }
    }

    fn join(&mut self, key: &str, with: Standing) -> Joined {
        let before = self.take(key);
        let was = before == Some(Standing::Disputed);
        let after = match before {
            Some(b) => b.join(with),
            None => with,
        };
        let told = match (&after, was) {
            (Standing::Words(_), _) => Joined::Words,
            (Standing::Disputed, true) => Joined::Disputed,
            (Standing::Disputed, false) => Joined::Found,
        };
        self.touch(key, after);
        told
    }

    /// Lets the least recently used words go past the capacity: after a whole batch is joined, so
    /// a key of the batch is not dropped before the batch's other words reach it.
    fn shrink(&mut self) {
        let excess = self.words.len().saturating_sub(self.capacity);
        let oldest: Vec<String> = self.recent.values().take(excess).cloned().collect();
        for key in oldest {
            self.take(&key);
        }
    }
}

/// A device's row without its words.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Meta {
    key: String,
    bytes: u64,
    used: u64,
    seals: Vec<String>,
}

/// The keys of `kept` to let go so the rest fit `budget` bytes: newest use first, then key, kept
/// until the first that does not fit, and every one after it let go. A function of the set, so
/// two tabs holding the same rows let go the same keys.
fn evicted(mut kept: Vec<Meta>, budget: u64) -> Vec<String> {
    kept.sort_by(|a, b| b.used.cmp(&a.used).then_with(|| a.key.cmp(&b.key)));
    let mut total: u64 = 0;
    let mut spent = false;
    kept.into_iter()
        .filter_map(|k| {
            spent = spent || total.saturating_add(k.bytes) > budget;
            if spent {
                Some(k.key)
            } else {
                total += k.bytes;
                None
            }
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Words {
    key: String,
    html: String,
}

/// A block's record: the keys whose words it copies (`Lines::copies`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recorded {
    key: String,
    seals: Vec<String>,
}

/// What a join of the box's answers into the device's rows reads.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answered {
    answers: Vec<Words>,
    recorded: Vec<Recorded>,
    rows: Vec<Meta>,
    /// The words of the rows the answers name.
    stored: Vec<Words>,
    now: u64,
    budget: u64,
}

/// What the host does to a row.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
enum Do {
    Put {
        key: String,
        html: String,
        bytes: u64,
        used: u64,
        seals: Vec<String>,
    },
    Delete {
        key: String,
    },
}

/// The keys to tell the box of, and the rows to write and delete, in order.
#[derive(Debug, Serialize)]
struct Plan {
    found: Vec<String>,
    does: Vec<Do>,
}

/// UTF-16 code units, twice over: what a string costs in memory, near enough to what the store
/// charges.
fn bytes_of(html: &str) -> u64 {
    html.encode_utf16().count() as u64 * 2
}

fn sorted(seals: impl IntoIterator<Item = String>) -> Vec<String> {
    seals
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The worker's table of the blocks it holds and the rules over the device's rows.
#[wasm_bindgen]
pub struct Blocks {
    own: BTreeSet<String>,
    table: Table,
}

impl Blocks {
    fn with_capacity(capacity: usize) -> Blocks {
        Blocks {
            own: suzatary_todo::rendering::kept()
                .iter()
                .map(|name| name.as_str().to_owned())
                .collect(),
            table: Table::new(capacity),
        }
    }

    /// A block of a function this build keeps blocks of; any other was named by another build.
    fn ours(&self, key: &str) -> bool {
        self.own
            .contains(key.split_once(' ').map_or("", |(function, _)| function))
    }

    /// The words of this build's functions joined into the table, each key's words first joined
    /// with each other, the keys in the order of their last words.
    fn join_all<'a>(&mut self, words: impl Iterator<Item = &'a Words>) -> Vec<(&'a str, Joined)> {
        let mut batch: HashMap<&str, (usize, Standing)> = HashMap::new();
        for (at, w) in words.filter(|w| self.ours(&w.key)).enumerate() {
            let words = Standing::Words(w.html.clone());
            let joined = match batch.remove(w.key.as_str()) {
                Some((_, was)) => was.join(words),
                None => words,
            };
            batch.insert(&w.key, (at, joined));
        }
        let mut last: Vec<(&str, (usize, Standing))> = batch.into_iter().collect();
        last.sort_by_key(|(_, (at, _))| *at);
        let told = last
            .into_iter()
            .map(|(key, (_, standing))| (key, self.table.join(key, standing)))
            .collect();
        self.table.shrink();
        told
    }

    fn answered_by(&mut self, a: Answered) -> Plan {
        let seals: HashMap<&str, &[String]> = a
            .recorded
            .iter()
            .map(|r| (r.key.as_str(), r.seals.as_slice()))
            .collect();
        let live: Vec<&Words> = a
            .answers
            .iter()
            .filter(|w| seals.contains_key(w.key.as_str()))
            .collect();
        let stored: HashMap<&str, &str> = a
            .stored
            .iter()
            .map(|w| (w.key.as_str(), w.html.as_str()))
            .collect();
        let mut rows: BTreeMap<String, Meta> =
            a.rows.into_iter().map(|m| (m.key.clone(), m)).collect();
        let joined = self.join_all(
            live.iter().copied().chain(
                a.stored
                    .iter()
                    .filter(|w| seals.contains_key(w.key.as_str())),
            ),
        );
        let (mut found, mut puts, mut deletes) = (Vec::new(), Vec::new(), Vec::new());
        for (key, told) in joined {
            match told {
                Joined::Found | Joined::Disputed => {
                    if told == Joined::Found {
                        found.push(key.to_owned());
                    }
                    if rows.remove(key).is_some() {
                        deletes.push(key.to_owned());
                    }
                }
                Joined::Words => {
                    let Some(words) = live.iter().find(|w| w.key == key) else {
                        continue;
                    };
                    let was = rows.get(key);
                    let record = sorted(
                        was.map_or(&[][..], |m| m.seals.as_slice())
                            .iter()
                            .chain(seals[key])
                            .cloned(),
                    );
                    let same = stored.get(key) == Some(&words.html.as_str())
                        && was.is_some_and(|m| sorted(m.seals.iter().cloned()) == record);
                    if !same {
                        let (bytes, used) = (bytes_of(&words.html), a.now);
                        rows.insert(
                            key.to_owned(),
                            Meta {
                                key: key.to_owned(),
                                bytes,
                                used,
                                seals: record.clone(),
                            },
                        );
                        puts.push(Do::Put {
                            key: key.to_owned(),
                            html: words.html.clone(),
                            bytes,
                            used,
                            seals: record,
                        });
                    }
                }
            }
        }
        let gone = evicted(rows.into_values().collect(), a.budget);
        puts.extend(
            deletes
                .into_iter()
                .chain(gone)
                .map(|key| Do::Delete { key }),
        );
        Plan { found, does: puts }
    }
}

/// What the table answers a key.
#[derive(Serialize)]
#[serde(tag = "type")]
enum Asked<'a> {
    Held {
        html: &'a str,
    },
    /// The box answered it twice, differently: no answer.
    Disputed,
    /// The table does not hold it: the device's row may.
    Gap {
        key: &'a str,
    },
}

#[wasm_bindgen]
impl Blocks {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Blocks {
        Blocks::with_capacity(KEPT)
    }

    /// What the table answers each of `keys` (`[<key>, …]`), as `[{type: "Held", html} |
    /// {type: "Disputed"} | {type: "Gap", key}]` in order.
    pub fn ask(&mut self, keys: &str) -> Result<String, JsError> {
        let keys: Vec<String> =
            serde_json::from_str(keys).map_err(|e| refused(format!("the keys: {e}")))?;
        let standings: Vec<Option<Standing>> = keys.iter().map(|k| self.table.get(k)).collect();
        let asked: Vec<Asked<'_>> = keys
            .iter()
            .zip(&standings)
            .map(|(key, s)| match s {
                Some(Standing::Words(html)) => Asked::Held { html },
                Some(Standing::Disputed) => Asked::Disputed,
                None => Asked::Gap { key },
            })
            .collect();
        json(&asked)
    }

    /// The device's rows the table lacked, read: `[{key, html}]`. They join the table without
    /// telling the box: a row that differs from an answer joined since was found by that join.
    pub fn loaded(&mut self, rows: &str) -> Result<(), JsError> {
        let rows: Vec<Words> =
            serde_json::from_str(rows).map_err(|e| refused(format!("the rows: {e}")))?;
        for w in rows {
            self.table.join(&w.key, Standing::Words(w.html));
        }
        self.table.shrink();
        Ok(())
    }

    /// `answers` (`[{key, html}]`) joined where the device keeps no rows: the keys to tell the
    /// box of, as `[<key>, …]`.
    pub fn held(&mut self, answers: &str) -> Result<String, JsError> {
        let answers: Vec<Words> =
            serde_json::from_str(answers).map_err(|e| refused(format!("the answers: {e}")))?;
        let found: Vec<&str> = self
            .join_all(answers.iter())
            .into_iter()
            .filter_map(|(key, told)| (told == Joined::Found).then_some(key))
            .collect();
        json(&found)
    }

    /// What a join of the box's answers into the device's rows does, as `{found: [<key>, …],
    /// does: [{type: "Put", key, html, bytes, used, seals} | {type: "Delete", key}]}`. `asked` is
    /// `{answers, recorded, rows, stored, now, budget}`: the answers `[{key, html}]`; the records
    /// `[{key, seals}]` that [`Lines::copies`](crate::secretary::Lines) answers; every row
    /// `[{key, bytes, used, seals}]`; the words of the rows an answer names `[{key, html}]`.
    pub fn answered(&mut self, asked: &str) -> Result<String, JsError> {
        let asked: Answered =
            serde_json::from_str(asked).map_err(|e| refused(format!("the answers: {e}")))?;
        json(&self.answered_by(asked))
    }

    /// Of the rows' keys `held` (`[<key>, …]`) and those `kept` (`Lines::kept`'s answer), the
    /// keys a compaction lets go: a block of another build's function, and any `kept` does not
    /// name. The table forgets them too. As `[<key>, …]`.
    pub fn swept(&mut self, held: &str, kept: &str) -> Result<String, JsError> {
        let held: Vec<String> =
            serde_json::from_str(held).map_err(|e| refused(format!("the rows: {e}")))?;
        let kept: BTreeSet<String> =
            serde_json::from_str(kept).map_err(|e| refused(format!("the kept keys: {e}")))?;
        let gone: Vec<String> = held
            .into_iter()
            .filter(|key| !(self.ours(key) && kept.contains(key)))
            .collect();
        for key in &gone {
            self.table.remove(key);
        }
        json(&gone)
    }
}

impl Default for Blocks {
    fn default() -> Blocks {
        Blocks::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;

    fn key() -> impl Strategy<Value = String> {
        let function = |i: usize| suzatary_todo::rendering::kept()[i].as_str().to_owned();
        prop_oneof![
            (0..2usize, 0..2u8).prop_map(move |(f, n)| format!("{} k{n}", function(f))),
            Just("0000 stranger".to_owned()),
        ]
    }

    fn words(n: u8) -> String {
        format!("<p>{n}</p>")
    }

    fn standing() -> impl Strategy<Value = Standing> {
        prop_oneof![
            Just(Standing::Disputed),
            (0..3u8).prop_map(|n| Standing::Words(words(n)))
        ]
    }

    proptest! {
        /// The union of two caches at a key does not depend on the order or the grouping of the
        /// joins, and again changes nothing.
        #[test]
        fn a_standing_joins_as_a_semilattice(a in standing(), b in standing(), c in standing()) {
            prop_assert_eq!(a.clone().join(b.clone()), b.clone().join(a.clone()));
            prop_assert_eq!(a.clone().join(b.clone()).join(c.clone()), a.clone().join(b.join(c)));
            prop_assert_eq!(a.clone().join(a.clone()), a);
        }
    }

    /// The table as it was before standings: each key's distinct words in order of arrival, the
    /// keys by last use.
    struct Model(Vec<(String, Vec<String>)>);

    impl Model {
        fn touch(&mut self, key: &str) -> Vec<String> {
            let at = self.0.iter().position(|(k, _)| k == key);
            let (k, vs) = at.map_or((key.to_owned(), Vec::new()), |i| self.0.remove(i));
            self.0.push((k, vs.clone()));
            vs
        }

        fn ask(&mut self, key: &str) -> String {
            if !self.0.iter().any(|(k, _)| k == key) {
                return "Gap".to_owned();
            }
            match self.touch(key).as_slice() {
                [only] => format!("Held {only}"),
                _ => "Disputed".to_owned(),
            }
        }

        /// The keys a batch made a finding of, the table shrunk to `capacity` after it.
        fn join(&mut self, batch: &[(String, String)], capacity: usize) -> Vec<String> {
            let mut last: Vec<(&str, usize)> = Vec::new();
            for (at, (k, _)) in batch.iter().enumerate() {
                last.retain(|(l, _)| l != k);
                last.push((k, at));
            }
            let mut found = Vec::new();
            for (key, _) in last {
                let mut vs = self.touch(key);
                let before = vs.len();
                for (_, html) in batch.iter().filter(|(k, _)| k == key) {
                    if !vs.contains(html) {
                        vs.push(html.clone());
                    }
                }
                if before < 2 && vs.len() > 1 {
                    found.push(key.to_owned());
                }
                self.0.last_mut().expect("touched").1 = vs;
            }
            let mut excess = self
                .0
                .iter()
                .filter(|(_, vs)| vs.len() < 2)
                .count()
                .saturating_sub(capacity);
            self.0.retain(|(_, vs)| {
                let drop = vs.len() < 2 && excess > 0;
                excess -= usize::from(drop);
                !drop
            });
            found
        }
    }

    #[derive(Debug, Clone)]
    enum Act {
        Ask(Vec<String>),
        /// Rows read from the device, which tell the box nothing; or answers where it keeps none.
        Join(Vec<(String, u8)>, bool),
        Sweep(Vec<String>),
    }

    fn act() -> impl Strategy<Value = Act> {
        prop_oneof![
            proptest::collection::vec(key(), 0..4).prop_map(Act::Ask),
            (
                proptest::collection::vec((key(), 0..3u8), 0..5),
                any::<bool>()
            )
                .prop_map(|(b, loaded)| Act::Join(b, loaded)),
            proptest::collection::vec(key(), 0..3).prop_map(Act::Sweep),
        ]
    }

    fn printed(batch: &[(String, u8)]) -> String {
        let words: Vec<_> = batch
            .iter()
            .map(|(key, n)| serde_json::json!({ "key": key, "html": words(*n) }))
            .collect();
        serde_json::to_string(&words).expect("words print")
    }

    proptest! {
        /// Over any run of reads, loads, joins and sweeps, the table answers as the one it
        /// replaces, tells the same findings and lets the same keys go past its capacity.
        #[test]
        fn the_table_answers_as_the_one_it_replaces(acts in proptest::collection::vec(act(), 0..40)) {
            let mut blocks = Blocks::with_capacity(4);
            let mut model = Model(Vec::new());
            for act in acts {
                match act {
                    Act::Ask(keys) => {
                        let said: Vec<serde_json::Value> = serde_json::from_str(
                            &blocks.ask(&serde_json::to_string(&keys).expect("keys print")).expect("asked"),
                        ).expect("an answer parses");
                        let said: Vec<String> = said.iter().map(|v| match v["type"].as_str().expect("type") {
                            "Held" => format!("Held {}", v["html"].as_str().expect("html")),
                            other => other.to_owned(),
                        }).collect();
                        prop_assert_eq!(said, keys.iter().map(|k| model.ask(k)).collect::<Vec<_>>());
                    }
                    Act::Join(batch, loaded) => {
                        let mine: Vec<_> = batch.iter().filter(|(k, _)| blocks.ours(k) || loaded).map(|(k, n)| (k.clone(), words(*n))).collect();
                        let mut want = model.join(&mine, 4);
                        let mut found: Vec<String> = if loaded {
                            blocks.loaded(&printed(&batch)).expect("rows load");
                            want.clear();
                            Vec::new()
                        } else {
                            serde_json::from_str(&blocks.held(&printed(&batch)).expect("joined")).expect("keys")
                        };
                        found.sort();
                        want.sort();
                        prop_assert_eq!(found, want);
                    }
                    Act::Sweep(keys) => {
                        let gone: Vec<String> = serde_json::from_str(
                            &blocks.swept(&serde_json::to_string(&keys).expect("keys print"), "[]").expect("swept"),
                        ).expect("keys");
                        prop_assert_eq!(&gone, &keys);
                        model.0.retain(|(k, vs)| vs.len() > 1 || !keys.contains(k));
                    }
                }
            }
        }
    }

    #[derive(Debug, Clone)]
    struct Step {
        answers: Vec<(String, u8)>,
        recorded: Vec<(String, Vec<u8>)>,
        budget: u64,
    }

    fn step() -> impl Strategy<Value = Step> {
        (
            proptest::collection::vec((key(), 0..3u8), 0..5),
            proptest::collection::vec((key(), proptest::collection::vec(0..3u8, 1..3)), 0..4),
            0..120u64,
        )
            .prop_map(|(answers, recorded, budget)| Step {
                answers,
                recorded,
                budget,
            })
    }

    proptest! {
        /// Over any run of joins longer than the table's capacity, the device holds no more than
        /// its budget; a row's words are an answer's; a key once disputed is never answered and
        /// never written; the box is told of a key once, and whenever one join brings two words
        /// for it (a dispute across joins is found only while one of the words is still held);
        /// and a row written by a join records every key that join recorded.
        #[test]
        fn a_run_of_joins_keeps_the_device_to_its_rules(steps in proptest::collection::vec(step(), 0..30)) {
            let mut blocks = Blocks::with_capacity(2);
            let mut device: BTreeMap<String, (String, u64, Vec<String>)> = BTreeMap::new();
            let mut seen: BTreeMap<String, BTreeSet<u8>> = BTreeMap::new();
            let mut told: BTreeSet<String> = BTreeSet::new();
            for (now, step) in (1u64..).zip(steps) {
                let recorded: BTreeMap<&str, Vec<String>> =
                    step.recorded.iter().map(|(k, ns)| (k.as_str(), ns.iter().map(|n| format!("seal{n}")).collect())).collect();
                for (k, n) in &step.answers {
                    if recorded.contains_key(k.as_str()) && blocks.ours(k) {
                        seen.entry(k.clone()).or_default().insert(*n);
                    }
                }
                let asked = serde_json::json!({
                    "answers": serde_json::from_str::<serde_json::Value>(&printed(&step.answers)).expect("answers"),
                    "recorded": recorded.iter().map(|(k, seals)| serde_json::json!({ "key": k, "seals": seals })).collect::<Vec<_>>(),
                    "rows": device.iter().map(|(k, (html, used, seals))| serde_json::json!({ "key": k, "bytes": bytes_of(html), "used": used, "seals": seals })).collect::<Vec<_>>(),
                    "stored": device.iter().map(|(k, (html, ..))| serde_json::json!({ "key": k, "html": html })).collect::<Vec<_>>(),
                    "now": now,
                    "budget": step.budget,
                });
                let plan = blocks.answered_by(serde_json::from_value(asked).expect("a step parses"));
                for key in &plan.found {
                    prop_assert!(told.insert(key.clone()) && seen[key].len() > 1, "{} told wrongly", key);
                }
                for (key, _) in recorded.iter().filter(|(k, _)| blocks.ours(k)) {
                    let now: BTreeSet<u8> = step.answers.iter().filter(|(k, _)| k == key).map(|(_, n)| *n).collect();
                    prop_assert!(now.len() < 2 || told.contains(*key), "{} answered twice in one join, differently, and not told", key);
                }
                for d in plan.does {
                    match d {
                        Do::Put { key, html, bytes, used, seals } => {
                            prop_assert_eq!(bytes, bytes_of(&html));
                            device.insert(key, (html, used, seals));
                        }
                        Do::Delete { key } => {
                            device.remove(&key);
                        }
                    }
                }
                prop_assert!(device.values().map(|(html, ..)| bytes_of(html)).sum::<u64>() <= step.budget);
                for key in &told {
                    let said = blocks.ask(&serde_json::json!([key]).to_string()).expect("asked");
                    prop_assert!(said.contains("Disputed"), "{} answered after its dispute: {}", key, said);
                }
                for (key, (html, used, seals)) in &device {
                    prop_assert!(blocks.ours(key) && !told.contains(key), "{} kept though not ours or disputed", key);
                    prop_assert!(seen[key].iter().any(|n| words(*n) == *html));
                    prop_assert_eq!(seals, &sorted(seals.clone()));
                    if let Some(record) = recorded.get(key.as_str()) && *used == now {
                        prop_assert!(record.iter().all(|s| seals.contains(s)), "{} lost a key", key);
                    }
                }
            }
        }
    }
    #[test]
    fn a_sweep_lets_go_a_key_of_another_build_though_the_lines_keep_it() {
        let mut blocks = Blocks::new();
        let own = format!("{} a", suzatary_todo::rendering::kept()[1].as_str());
        let held = serde_json::json!([own, "0000 b", format!("{own}2")]).to_string();
        let kept = serde_json::json!([own, "0000 b"]).to_string();
        let gone = blocks.swept(&held, &kept).expect("swept");
        assert_eq!(
            gone,
            serde_json::json!(["0000 b", format!("{own}2")]).to_string()
        );
    }
}
