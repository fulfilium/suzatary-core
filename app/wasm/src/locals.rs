//! What two of the page's `Local` readings answer: the box's fold of a chain with its decisions
//! alone (`Local::Decisions`), and the tab's asks that a page draws (`Local::Intents`).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use suzatary_api::wire::FoldPayload;
use suzatary_todo::wire::todo::Block;
use wasm_bindgen::prelude::*;

use crate::refused;

/// The box's `GET …/fold` as it printed it, with the entries whose authored block is a decision.
#[wasm_bindgen]
pub fn local_decisions(fold: &str) -> Result<String, JsError> {
    decisions(fold).map_err(|e| refused(format!("a fold: {e}")))
}

fn decisions(fold: &str) -> Result<String, serde_json::Error> {
    let mut fold: FoldPayload = serde_json::from_str(fold)?;
    fold.entries.retain(|e| {
        e.authored
            .as_ref()
            .is_some_and(|a| a.block == Block::Decision)
    });
    serde_json::to_string(&fold)
}

/// An ask as the tab's set holds it (`web/src/stores/asks.ts`). A seal and a summary's retraction
/// are no page's, and a topic is named without its instant.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type")]
enum Ask {
    Seal {},
    Retract {},
    Topic {
        write: Value,
    },
    Answer {
        at: Value,
        answer: Value,
    },
    Rename {
        conversation: String,
        title: String,
    },
    Forget {
        fact: Value,
    },
    Erase {
        conversation: String,
        lines: Vec<String>,
    },
}

impl Ask {
    fn drawn(self) -> Option<Ask> {
        match self {
            Ask::Seal {} | Ask::Retract {} => None,
            Ask::Topic { .. }
            | Ask::Answer { .. }
            | Ask::Rename { .. }
            | Ask::Forget { .. }
            | Ask::Erase { .. } => Some(self),
        }
    }
}

#[derive(Deserialize)]
struct Held {
    act: Ask,
    answer: Option<Value>,
    retracted: bool,
}

#[derive(Serialize)]
struct Drawn {
    act: Ask,
    answer: Option<Value>,
    retracted: bool,
}

#[derive(Serialize)]
struct Intents {
    /// In the order first asked.
    asked: Vec<Drawn>,
}

/// The `Intents` of the pages: each ask the tab's set holds, in the order first asked, as a JSON
/// array of `{act, answer, retracted}`.
#[wasm_bindgen]
pub fn local_intents(held: &str) -> Result<String, JsError> {
    intents(held).map_err(|e| refused(format!("the asks: {e}")))
}

fn intents(held: &str) -> Result<String, serde_json::Error> {
    let held: Vec<Held> = serde_json::from_str(held)?;
    serde_json::to_string(&Intents {
        asked: held
            .into_iter()
            .filter_map(|h| {
                h.act.drawn().map(|act| Drawn {
                    act,
                    answer: h.answer,
                    retracted: h.retracted,
                })
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;

    /// A fold whose entries carry the given blocks, `None` for a todo never authored.
    fn fold(blocks: &[Option<&str>]) -> Value {
        let entries: Vec<Value> = blocks
            .iter()
            .enumerate()
            .map(|(n, block)| entry(&format!("t{n}"), *block))
            .collect();
        json!({"at": "2026-12-01T00:00:00Z", "heads": [], "entries": entries, "failed": [], "next": null})
    }

    fn entry(todo: &str, block: Option<&str>) -> Value {
        let authored = block.map(|b| {
            json!({
                "rich": {"body": null, "detail": null, "rationale": null, "waiting_on": null, "keys": {"body": null, "detail": null, "rationale": null, "waiting_on": null}},
                "block": if b == "decision" { json!({"kind": "decision"}) } else { json!({"kind": "todo", "name": b}) },
                "created": "2026-12-01", "body": "", "text": "", "detail": "", "category": "",
                "waiting_on": "", "rationale": [], "spec": null, "actor": "assistant",
                "at": "2026-12-01T00:00:00Z", "source": null, "subtodos": [],
            })
        });
        json!({
            "todo": todo, "state": "open", "states": ["open"], "at": "", "claimed": "", "value": null,
            "loop": null, "unlinked": "", "recurring": false, "unconfirmed": false, "conflicts": {},
            "authored": authored, "candidates": [], "stream": [],
        })
    }

    fn block() -> impl Strategy<Value = Option<&'static str>> {
        prop_oneof![
            Just(None),
            Just(Some("decision")),
            Just(Some("todo")),
            Just(Some("ekaTodo"))
        ]
    }

    proptest! {
        /// The Inbox draws every decision of a chain and no todo: the entries kept are the
        /// decisions of the fold, in its order, and nothing else of the fold moves.
        #[test]
        fn the_decisions_are_the_fold_s_decisions_in_order(blocks in prop::collection::vec(block(), 0..24)) {
            let whole = fold(&blocks);
            let answer: Value = serde_json::from_str(&decisions(&whole.to_string()).expect("a fold")).expect("prints");
            let kept: Vec<Value> = whole["entries"]
                .as_array()
                .expect("entries")
                .iter()
                .zip(&blocks)
                .filter(|(_, b)| **b == Some("decision"))
                .map(|(e, _)| e.clone())
                .collect();
            prop_assert_eq!(&answer["entries"], &Value::Array(kept));
            for field in ["at", "heads", "failed", "next"] {
                prop_assert_eq!(&answer[field], &whole[field]);
            }
        }
    }

    fn ask(kind: u8, n: usize) -> Value {
        match kind % 7 {
            0 => json!({"type": "Seal", "chain": "life", "event": format!("e{n}")}),
            1 => json!({"type": "Retract", "node": format!("n{n}")}),
            2 => json!({"type": "Topic", "write": {"n": n}, "at": "2026-12-01T00:00:00Z"}),
            3 => {
                json!({"type": "Answer", "at": {"conversation": "c", "index": n, "from": "x"}, "answer": {"type": "Fix"}})
            }
            4 => json!({"type": "Rename", "conversation": "c", "title": format!("t{n}")}),
            5 => json!({"type": "Forget", "fact": {"n": n}}),
            _ => json!({"type": "Erase", "conversation": "c", "lines": [format!("l{n}")]}),
        }
    }

    proptest! {
        /// A page is shown every ask but a seal and a retraction, in the order asked, each with
        /// its answer and whether a reading holds it, and a topic without its instant.
        #[test]
        fn a_page_draws_every_ask_but_a_seal_and_a_retraction(rows in prop::collection::vec((any::<u8>(), any::<bool>(), prop::option::of(any::<bool>())), 0..24)) {
            let held: Vec<Value> = rows
                .iter()
                .enumerate()
                .map(|(n, (kind, retracted, answer))| {
                    json!({"act": ask(*kind, n), "retracted": retracted, "answer": answer.map(|a| if a { json!({"type": "Taken"}) } else { json!({"type": "Lost", "e": "x"}) })})
                })
                .collect();
            let answer: Value = serde_json::from_str(&intents(&Value::Array(held.clone()).to_string()).expect("asks")).expect("prints");
            let expected: Vec<Value> = held
                .into_iter()
                .filter(|h| !matches!(h["act"]["type"].as_str(), Some("Seal" | "Retract")))
                .map(|mut h| {
                    if h["act"]["type"] == "Topic" {
                        h["act"].as_object_mut().expect("an act").remove("at");
                    }
                    h
                })
                .collect();
            prop_assert_eq!(&answer["asked"], &Value::Array(expected));
        }
    }
}
