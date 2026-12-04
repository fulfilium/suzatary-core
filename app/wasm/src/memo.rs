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

/// How many keys the worker's table holds before it lets the least recently used go.
const KEPT: usize = 2048;

/// What the table says of one key. A key the box answered with two different words is
/// [`Standing::Disputed`] for good: neither answer is kept, and nothing joins it back.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Standing {
    Words(String),
    Disputed,
}

impl Standing {
    /// The union of two caches' words at one key: the same words stay, different words dispute.
    /// Commutative, associative and idempotent.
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

/// Keys with their [`Standing`], the least recently used dropped first past `capacity`.
struct Table {
    capacity: usize,
    held: HashMap<String, (u64, Standing)>,
    recent: BTreeMap<u64, String>,
    clock: u64,
}

impl Table {
    fn new(capacity: usize) -> Table {
        Table {
            capacity,
            held: HashMap::new(),
            recent: BTreeMap::new(),
            clock: 0,
        }
    }

    fn touch(&mut self, key: &str, standing: Standing) {
        self.clock += 1;
        self.recent.insert(self.clock, key.to_owned());
        self.held.insert(key.to_owned(), (self.clock, standing));
    }

    fn take(&mut self, key: &str) -> Option<Standing> {
        let (at, standing) = self.held.remove(key)?;
        self.recent.remove(&at);
        Some(standing)
    }

    fn get(&mut self, key: &str) -> Option<&Standing> {
        let standing = self.take(key)?;
        self.touch(key, standing);
        self.held.get(key).map(|(_, s)| s)
    }

    fn remove(&mut self, key: &str) {
        self.take(key);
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

    /// Lets the least recently used keys go past the capacity: after a whole batch is joined, so
    /// a key of the batch is not dropped before the batch's other words reach it.
    fn shrink(&mut self) {
        while self.held.len() > self.capacity {
            let Some((_, oldest)) = self.recent.pop_first() else {
                break;
            };
            self.held.remove(&oldest);
        }
    }
}

/// A rendered block a device keeps, its words aside: its key, what it costs, when it was last
/// used and the keys whose words it copies.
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

/// A block's HTML under its key.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Words {
    key: String,
    html: String,
}

/// The keys of the blocks a device keeps beside the keys whose words each copies, as
/// `Lines::copies` records them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recorded {
    key: String,
    seals: Vec<String>,
}

/// What one join of the box's answers into the device's rows knows.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answered {
    answers: Vec<Words>,
    recorded: Vec<Recorded>,
    /// Every row the device holds.
    rows: Vec<Meta>,
    /// The words of the rows that answers name.
    stored: Vec<Words>,
    now: u64,
    budget: u64,
}

/// What the host does to a row.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
enum Do {
    /// Write the answer's words under the key, with these fields.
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

/// What the host does after a join: the keys to tell the box of, and the rows to write and
/// delete in order.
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
        let standings: Vec<Option<Standing>> =
            keys.iter().map(|k| self.table.get(k).cloned()).collect();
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

    fn function(i: usize) -> String {
        suzatary_todo::rendering::kept()[i].as_str().to_owned()
    }

    /// Two keys of each function this build keeps, and one of a function it does not.
    fn key() -> impl Strategy<Value = String> {
        prop_oneof![
            (0..2usize, 0..2u8).prop_map(|(f, n)| format!("{} k{n}", function(f))),
            Just("0000 stranger".to_owned()),
        ]
    }

    fn standing() -> impl Strategy<Value = Standing> {
        prop_oneof![
            Just(Standing::Disputed),
            (0..3u8).prop_map(|n| Standing::Words(format!("<p>{n}</p>"))),
        ]
    }

    proptest! {
        /// The union of two caches at a key is one cache's answer whichever joins first, however
        /// the joins group, and again changes nothing.
        #[test]
        fn a_standing_joins_as_a_semilattice(a in standing(), b in standing(), c in standing()) {
            prop_assert_eq!(a.clone().join(b.clone()), b.clone().join(a.clone()));
            prop_assert_eq!(
                a.clone().join(b.clone()).join(c.clone()),
                a.clone().join(b.join(c))
            );
            prop_assert_eq!(a.clone().join(a.clone()), a);
        }
    }

    /// What the table was before it held its standings apart: each key's distinct words in the
    /// order they came, the keys by last use, the least recent let go past `capacity`.
    struct Model {
        capacity: usize,
        keys: Vec<(String, Vec<String>)>,
    }

    impl Model {
        fn touch(&mut self, key: &str) -> Vec<String> {
            let at = self.keys.iter().position(|(k, _)| k == key);
            let (k, vs) = at.map_or((key.to_owned(), Vec::new()), |i| self.keys.remove(i));
            self.keys.push((k, vs.clone()));
            vs
        }

        fn ask(&mut self, key: &str) -> String {
            if !self.keys.iter().any(|(k, _)| k == key) {
                return "Gap".to_owned();
            }
            match self.touch(key).as_slice() {
                [only] => format!("Held {only}"),
                _ => "Disputed".to_owned(),
            }
        }

        /// The keys a batch made a finding of.
        fn join(&mut self, batch: &[(String, String)]) -> Vec<String> {
            let mut found = Vec::new();
            let mut last: Vec<(&str, usize)> = Vec::new();
            for (at, (k, _)) in batch.iter().enumerate() {
                last.retain(|(l, _)| l != k);
                last.push((k, at));
            }
            last.sort_by_key(|(_, at)| *at);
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
                self.keys.last_mut().expect("touched").1 = vs;
            }
            while self.keys.len() > self.capacity {
                self.keys.remove(0);
            }
            found
        }
    }

    #[derive(Debug, Clone)]
    enum Act {
        Ask(Vec<String>),
        Load(String, u8),
        Join(Vec<(String, u8)>),
        Sweep(Vec<String>),
    }

    fn act() -> impl Strategy<Value = Act> {
        prop_oneof![
            proptest::collection::vec(key(), 0..4).prop_map(Act::Ask),
            (key(), 0..3u8).prop_map(|(k, n)| Act::Load(k, n)),
            proptest::collection::vec((key(), 0..3u8), 0..5).prop_map(Act::Join),
            proptest::collection::vec(key(), 0..3).prop_map(Act::Sweep),
        ]
    }

    fn words(n: u8) -> String {
        format!("<p>{n}</p>")
    }

    fn asked(blocks: &mut Blocks, keys: &[String]) -> Vec<String> {
        let said = blocks
            .ask(&serde_json::to_string(keys).expect("keys print"))
            .expect("the keys are asked");
        let said: Vec<serde_json::Value> = serde_json::from_str(&said).expect("an answer parses");
        said.iter()
            .map(|v| match v["type"].as_str().expect("a type") {
                "Held" => format!("Held {}", v["html"].as_str().expect("html")),
                other => other.to_owned(),
            })
            .collect()
    }

    proptest! {
        /// Over any order of reads, loads, joins and sweeps, the table answers what the table it
        /// replaces answered, tells the same keys as findings, and lets the same keys go past
        /// its capacity. A key of a function this build does not keep joins nowhere.
        #[test]
        fn the_table_answers_as_the_one_it_replaces(acts in proptest::collection::vec(act(), 0..40)) {
            let mut blocks = Blocks::with_capacity(4);
            let mut model = Model { capacity: 4, keys: Vec::new() };
            for act in acts {
                match act {
                    Act::Ask(keys) => {
                        let want: Vec<String> = keys.iter().map(|k| model.ask(k)).collect();
                        prop_assert_eq!(asked(&mut blocks, &keys), want);
                    }
                    Act::Load(key, n) => {
                        let rows = serde_json::json!([{ "key": key, "html": words(n) }]);
                        blocks.loaded(&rows.to_string()).expect("a row loads");
                        model.join(&[(key, words(n))]);
                    }
                    Act::Join(batch) => {
                        let theirs = |k: &String| blocks.ours(k);
                        let mine: Vec<(String, String)> = batch
                            .iter()
                            .filter(|(k, _)| theirs(k))
                            .map(|(k, n)| (k.clone(), words(*n)))
                            .collect();
                        let said = serde_json::to_string(
                            &batch.iter().map(|(k, n)| serde_json::json!({ "key": k, "html": words(*n) })).collect::<Vec<_>>(),
                        ).expect("answers print");
                        let found: Vec<String> =
                            serde_json::from_str(&blocks.held(&said).expect("answers join")).expect("keys parse");
                        let mut want = model.join(&mine);
                        want.sort();
                        let mut found = found;
                        found.sort();
                        prop_assert_eq!(found, want);
                    }
                    Act::Sweep(keys) => {
                        let said = serde_json::to_string(&keys).expect("keys print");
                        let gone: Vec<String> =
                            serde_json::from_str(&blocks.swept(&said, "[]").expect("a sweep")).expect("keys parse");
                        prop_assert_eq!(&gone, &keys);
                        model.keys.retain(|(k, _)| !keys.contains(k));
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

    /// What a device holds of a block.
    struct Row {
        html: String,
        used: u64,
        seals: Vec<String>,
    }

    fn seal(n: u8) -> String {
        format!("seal{n}")
    }

    proptest! {
        /// Over any run of joins, the device holds no more than its budget, holds each key's words
        /// once and only a key never answered with two different words, tells the box of a key
        /// the first time two come and never again, and a row records every key its latest join
        /// recorded.
        #[test]
        fn a_run_of_joins_keeps_the_device_to_its_rules(steps in proptest::collection::vec(step(), 0..30)) {
            let mut blocks = Blocks::new();
            let mut device: BTreeMap<String, Row> = BTreeMap::new();
            let mut seen: BTreeMap<String, BTreeSet<u8>> = BTreeMap::new();
            let mut told: BTreeSet<String> = BTreeSet::new();
            for (now, step) in steps.into_iter().enumerate() {
                let now = now as u64 + 1;
                let recorded: BTreeMap<&str, BTreeSet<u8>> = step
                    .recorded
                    .iter()
                    .map(|(k, ns)| (k.as_str(), ns.iter().copied().collect()))
                    .collect();
                for (k, n) in &step.answers {
                    if recorded.contains_key(k.as_str()) && blocks.ours(k) {
                        seen.entry(k.clone()).or_default().insert(*n);
                    }
                }
                let asked = serde_json::json!({
                    "answers": step.answers.iter().map(|(k, n)| serde_json::json!({ "key": k, "html": words(*n) })).collect::<Vec<_>>(),
                    "recorded": recorded.iter().map(|(k, ns)| serde_json::json!({ "key": k, "seals": ns.iter().map(|n| seal(*n)).collect::<Vec<_>>() })).collect::<Vec<_>>(),
                    "rows": device.iter().map(|(k, r)| serde_json::json!({ "key": k, "bytes": bytes_of(&r.html), "used": r.used, "seals": r.seals })).collect::<Vec<_>>(),
                    "stored": device.iter().map(|(k, r)| serde_json::json!({ "key": k, "html": r.html })).collect::<Vec<_>>(),
                    "now": now,
                    "budget": step.budget,
                });
                let plan = blocks.answered_by(serde_json::from_value(asked).expect("a step parses"));
                for key in &plan.found {
                    prop_assert!(told.insert(key.clone()), "{} told twice", key);
                    prop_assert!(seen[key].len() > 1, "{} told with one answer", key);
                }
                for (key, ns) in &seen {
                    prop_assert!(ns.len() < 2 || told.contains(key), "{} answered twice, differently, and not told", key);
                }
                for d in plan.does {
                    match d {
                        Do::Put { key, html, bytes, used, seals } => {
                            prop_assert!(step.answers.iter().any(|(k, n)| *k == key && words(*n) == html), "{} put with words nobody answered", key);
                            prop_assert_eq!(bytes, bytes_of(&html));
                            device.insert(key, Row { html, used, seals });
                        }
                        Do::Delete { key } => {
                            device.remove(&key);
                        }
                    }
                }
                prop_assert!(device.values().map(|r| bytes_of(&r.html)).sum::<u64>() <= step.budget);
                for (key, row) in &device {
                    prop_assert!(blocks.ours(key) && !told.contains(key), "{} kept though not ours or disputed", key);
                    prop_assert!(seen[key].iter().any(|n| words(*n) == row.html));
                    prop_assert_eq!(row.seals.clone(), sorted(row.seals.clone()));
                    if let Some(record) = recorded.get(key.as_str())
                        && row.used == now
                    {
                        prop_assert!(record.iter().all(|n| row.seals.contains(&seal(*n))), "{} lost a key", key);
                    }
                }
            }
        }
    }
}
