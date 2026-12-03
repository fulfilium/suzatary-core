//! The device's row of own lines, `{records: [{literal, keys, answer}]}`, which every tab of the
//! device keeps until the box serves its lines back. The row is a join of what each
//! tab kept: per print, the record of the furthest answer by `writes::Answer`'s order, so two tabs
//! keeping their moves in any order keep the same row.

use std::collections::{BTreeMap, BTreeSet};

use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_store::replica::writes::Answer;
use wasm_bindgen::prelude::*;

use crate::{json, refused};

/// One own line or signature as the row spells it: its print, its slots' keys in hex by name, and
/// the box's answer.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Record {
    pub(crate) literal: String,
    pub(crate) keys: BTreeMap<KeyName, String>,
    pub(crate) answer: Answer,
}

/// A record's part below its print. The field order is the join's: the answer decides, and the
/// keys decide only between two equal answers to one print.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Kept {
    answer: Answer,
    keys: BTreeMap<KeyName, String>,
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
            };
            match self.0.get_mut(&record.literal) {
                Some(held) => {
                    if kept > *held {
                        *held = kept;
                    }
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
        serde_json::from_str(text).map_err(|e| refused(format!("the device's own lines: {e}")))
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
    let free: BTreeSet<String> =
        serde_json::from_str(free).map_err(|e| refused(format!("the prints let go: {e}")))?;
    row.0.retain(|literal, _| !free.contains(literal));
    json(&row)
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;
    use suzatary_store::replica::writes::Refusal;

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
            Just(Answer::Taken),
            Just(Answer::LetGo),
        ]
    }

    fn key_name(digit: char) -> KeyName {
        KeyName::new(digit.to_string().repeat(64)).expect("64 hex digits name a key")
    }

    /// Few prints and few keys, so two rows often hold two records of one print.
    fn record() -> impl Strategy<Value = Record> {
        (0..3u8, prop::option::of(0..2u8), answer()).prop_map(|(print, key, answer)| Record {
            literal: format!("Titled(… {print})"),
            keys: key
                .into_iter()
                .map(|k| (key_name(char::from(b'1' + k)), "7".repeat(64)))
                .collect(),
            answer,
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
                r#"{{"literal":"Opened(… 5)","keys":{{}},"answer":"Taken"}},"#,
                r#"{{"literal":"Opened(… 6)","keys":{{}},"answer":"LetGo"}}"#,
                r#"]}}"#,
            ),
            k = key,
            v = value,
        );
        let nothing = r#"{"records":[]}"#;
        assert_eq!(own_lines_join(&stored, nothing).ok(), Some(stored.clone()));
        assert_eq!(own_lines_join(nothing, &stored).ok(), Some(stored));
    }
}
