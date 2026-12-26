//! The device's row of own lines, `{records: [{literal, keys, answer}]}`, which every tab of the
//! device keeps until the box serves its lines back. The row is a join of what each
//! tab kept: per print, the record of the furthest answer by `writes::Turned`'s order, so two tabs
//! keeping their moves in any order keep the same row.

use std::collections::{BTreeMap, BTreeSet};

use suzatary_lines::secretary::own_line::OwnLine;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_store::replica::held::Node as _;
use suzatary_store::replica::writes::Turned;
use wasm_bindgen::prelude::*;

use crate::{json, parsed};

/// What a page asked the tab to seal (its JSON, as the worker reads it), with the instant and the
/// actor it was sealed under. The row keeps it beside the record of the first line the ask sealed,
/// so a reload can seal the ask again over a store the box rewrote.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct Asked {
    pub(crate) line: String,
    pub(crate) at: String,
    pub(crate) actor: String,
}

/// One own line or signature as the row spells it: its print, its slots' keys in hex by name, the
/// box's answer, and the ask that sealed it where it is the first line of one (a signature is
/// none).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Record {
    pub(crate) literal: String,
    pub(crate) keys: BTreeMap<KeyName, String>,
    pub(crate) answer: Turned,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) asked: Option<Asked>,
}

/// A record's part below its print. The join takes the answer, and between two equal answers the
/// keys; the ask is joined apart from them, as the furthest of the two, so an answer that raises
/// a record never drops the ask beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Kept {
    answer: Turned,
    keys: BTreeMap<KeyName, String>,
    asked: Option<Asked>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "Spelled", into = "Spelled")]
pub(crate) struct Row(BTreeMap<String, Kept>);

#[derive(serde::Serialize, serde::Deserialize)]
struct Spelled {
    records: Vec<Record>,
}

impl From<Spelled> for Row {
    fn from(spelled: Spelled) -> Self {
        let mut row = Row::default();
        row.join(spelled.records);
        row
    }
}

impl From<Row> for Spelled {
    fn from(row: Row) -> Self {
        let records = row
            .0
            .into_iter()
            .map(|(literal, kept)| Record {
                literal,
                keys: kept.keys,
                answer: kept.answer,
                asked: kept.asked,
            })
            .collect();
        Spelled { records }
    }
}

impl Row {
    fn join(&mut self, records: impl IntoIterator<Item = Record>) {
        for record in records {
            let kept = Kept {
                answer: record.answer,
                keys: record.keys,
                asked: record.asked,
            };
            match self.0.get_mut(&record.literal) {
                Some(held) => {
                    let asked = std::cmp::max(held.asked.take(), kept.asked.clone());
                    if (&kept.answer, &kept.keys) > (&held.answer, &held.keys) {
                        *held = kept;
                    }
                    held.asked = asked;
                }
                None => {
                    self.0.insert(record.literal, kept);
                }
            }
        }
    }

    fn records(self) -> Vec<Record> {
        Spelled::from(self).records
    }

    pub(crate) fn holds(&self, literal: &str) -> bool {
        self.0.contains_key(literal)
    }

    pub(crate) fn read(text: &str) -> Result<Row, JsError> {
        parsed("the device's own lines", text)
    }
}

/// The rows `a` and `b` (each `{records: [{literal, keys, answer}]}`) joined, in the same spelling,
/// its records by print; refused where either does not read.
#[wasm_bindgen]
pub fn own_lines_join(a: &str, b: &str) -> Result<String, JsError> {
    let mut joined = Row::read(a)?;
    joined.join(Row::read(b)?.records());
    json(&joined)
}

/// The row `lines` without the records of the prints `free` (`[<print>, …]`), in the same
/// spelling; refused where either does not read.
#[wasm_bindgen]
pub fn own_lines_let_go(lines: &str, free: &str) -> Result<String, JsError> {
    let mut row = Row::read(lines)?;
    let free: BTreeSet<String> = parsed("the prints let go", free)?;
    row.0.retain(|literal, _| !free.contains(literal));
    json(&row)
}

/// `[{name, line, at, actor}]`: the asks `row` keeps beside the lines `names` (`[<name>, …]`), in
/// the order of `names`.
#[wasm_bindgen]
pub fn own_lines_asked(row: &str, names: &str) -> Result<String, JsError> {
    let row = Row::read(row)?;
    let names: Vec<String> = parsed("the names of the lines", names)?;
    let kept: BTreeMap<String, Asked> = row
        .0
        .into_iter()
        .filter_map(|(literal, kept)| {
            let name = OwnLine::read(literal, &kept.keys).ok()?.name().to_hex();
            Some((name, kept.asked?))
        })
        .collect();
    let asked: Vec<serde_json::Value> = names
        .iter()
        .filter_map(|name| {
            let Asked { line, at, actor } = kept.get(name)?;
            Some(serde_json::json!({ "name": name, "line": line, "at": at, "actor": actor }))
        })
        .collect();
    json(&asked)
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;
    use suzatary_store::replica::writes::{Answer, Refusal};

    fn answer() -> impl Strategy<Value = Answer> {
        let kind = prop_oneof![
            Just(Refusal::Trust),
            Just(Refusal::Later),
            Just(Refusal::Final),
            Just(Refusal::Outdated),
        ];
        prop_oneof![
            Just(Answer::Unsent),
            (kind, prop_oneof![Just("a key"), Just("a rule")]).prop_map(|(kind, reason)| {
                Answer::Refused {
                    kind,
                    reason: reason.to_owned(),
                }
            }),
            (0..3u64).prop_map(|epoch| Answer::Taken { epoch }),
            Just(Answer::LetGo),
        ]
    }

    fn key_name(digit: char) -> KeyName {
        KeyName::new(digit.to_string().repeat(64)).expect("64 hex digits name a key")
    }

    /// Few prints and few keys, so two rows often hold two records of one print.
    fn record() -> impl Strategy<Value = Record> {
        (
            0..3u8,
            prop::option::of(0..2u8),
            (0..3u32, answer()),
            prop::option::of(0..2u8),
        )
            .prop_map(|(print, key, (turn, answer), asked)| Record {
                literal: format!("Titled(… {print})"),
                keys: key
                    .into_iter()
                    .map(|k| (key_name(char::from(b'1' + k)), "7".repeat(64)))
                    .collect(),
                answer: Turned { turn, answer },
                asked: asked.map(|n| Asked {
                    line: format!(r#"{{"type":"Stop","conversation":"c{n}"}}"#),
                    at: "2026-01-01T00:00:00Z".to_owned(),
                    actor: "phone".to_owned(),
                }),
            })
    }

    fn row() -> impl Strategy<Value = Row> {
        prop::collection::vec(record(), 0..6).prop_map(|records| {
            let mut row = Row::default();
            row.join(records);
            row
        })
    }

    fn joined(a: &Row, b: &Row) -> Row {
        let mut row = a.clone();
        row.join(b.clone().records());
        row
    }

    proptest! {
        /// Two tabs that keep the same moves in another order hold the same row, and a row kept
        /// again moves nothing: a join of states, as `writes::Writes::apply` is of answers.
        #[test]
        fn the_join_is_commutative_associative_and_idempotent(a in row(), b in row(), c in row()) {
            prop_assert_eq!(joined(&a, &b), joined(&b, &a));
            prop_assert_eq!(joined(&joined(&a, &b), &c), joined(&a, &joined(&b, &c)));
            prop_assert_eq!(joined(&a, &a), a);
        }

        /// The join keeps, per print, the answer `Answer`'s order puts highest of the two rows'.
        #[test]
        fn the_join_keeps_the_furthest_answer(a in row(), b in row()) {
            let row = joined(&a, &b);
            for (literal, kept) in &row.0 {
                let furthest = [a.0.get(literal), b.0.get(literal)]
                    .into_iter()
                    .flatten()
                    .map(|k| &k.answer)
                    .max();
                prop_assert_eq!(Some(&kept.answer), furthest);
            }
            prop_assert!(a.0.keys().chain(b.0.keys()).all(|l| row.0.contains_key(l)));
        }

        /// A record raised by a later answer keeps the ask a row held beside it.
        #[test]
        fn the_join_keeps_an_ask(a in row(), b in row()) {
            let row = joined(&a, &b);
            for (literal, kept) in &row.0 {
                let held = [a.0.get(literal), b.0.get(literal)].into_iter().flatten().any(|k| k.asked.is_some());
                prop_assert_eq!(kept.asked.is_some(), held);
            }
        }
    }

    /// A row as today's build writes it reads and prints back byte for byte: every spelling of an
    /// answer, keys by name, records by print.
    #[test]
    fn a_kept_row_prints_back_as_it_was_read() {
        let key = "1".repeat(64);
        let value = "7".repeat(64);
        let stored = format!(
            concat!(
                r#"{{"records":["#,
                r#"{{"literal":"Opened(… 0)","keys":{{"{k}":"{v}"}},"answer":"Unsent"}},"#,
                r#"{{"literal":"Opened(… 1)","keys":{{}},"answer":{{"Refused":{{"kind":"Trust","reason":"a key"}}}}}},"#,
                r#"{{"literal":"Opened(… 2)","keys":{{}},"answer":{{"Refused":{{"kind":"Later","reason":"a rule"}}}}}},"#,
                r#"{{"literal":"Opened(… 3)","keys":{{}},"answer":{{"Refused":{{"kind":"Final","reason":"never"}}}}}},"#,
                r#"{{"literal":"Opened(… 4)","keys":{{}},"answer":{{"Refused":{{"kind":"Outdated","reason":"reload"}}}}}},"#,
                r#"{{"literal":"Opened(… 5)","keys":{{}},"answer":{{"TakenAt":{{"epoch":7}}}}}},"#,
                r#"{{"literal":"Opened(… 6)","keys":{{}},"answer":"LetGo"}},"#,
                r#"{{"literal":"Opened(… 7)","keys":{{}},"answer":"Unsent","asked":{{"line":"{{}}","at":"2026-01-01T00:00:00Z","actor":"phone"}}}}"#,
                r#",{{"literal":"Opened(… 8)","keys":{{}},"answer":{{"Again":{{"turn":1,"answer":"Unsent"}}}}}}"#,
                r#"]}}"#,
            ),
            k = key,
            v = value,
        );
        let nothing = r#"{"records":[]}"#;
        assert_eq!(own_lines_join(&stored, nothing).ok(), Some(stored.clone()));
        assert_eq!(own_lines_join(nothing, &stored).ok(), Some(stored));
        let answered = |answer: &str| {
            format!(r#"{{"records":[{{"literal":"Opened(… 5)","keys":{{}},"answer":{answer}}}]}}"#)
        };
        assert_eq!(
            own_lines_join(&answered(r#""Taken""#), nothing).ok(),
            Some(answered(r#"{"TakenAt":{"epoch":0}}"#)),
            "a write taken in an epoch no print named was taken before every epoch"
        );
    }
}
