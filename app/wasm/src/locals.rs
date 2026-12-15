//! What a page's `Local::Decisions` reading answers: the box's fold of a chain with its decisions
//! alone.

use suzatary_api::wire::FoldPayload;
use suzatary_todo::wire::todo::Block;
use wasm_bindgen::prelude::*;

use crate::refused;

/// The box's `GET …/fold` as it printed it, with the entries whose authored block is a decision.
#[wasm_bindgen]
pub fn local_decisions(fold: &str) -> Result<String, JsError> {
    decisions(fold).map_err(|e| refused(format!("a fold: {e}")))
}

/// A fold of one decision, one todo never authored and one authored todo, which the verb drops, with the fulfillment
/// `"absent"`: an untagged
/// enum reads it by failing its number first. Each is code a real fold reaches.
const REHEARSAL: &str = r#"{"at":"2026-12-01T00:00:00Z","heads":["h"],"read":{"c":["h"]},"failed":[{"chain":"c","why":"w"}],"next":{"at":"2026-12-02T00:00:00Z","exact":true},"entries":[
{"todo":"d","state":"open","states":["open","completed"],"at":"","claimed":"completed","value":0.25,"loop":{"from":"d","steps":[{"to":"t","read":"same-instant"},{"to":"d","read":"moved"}],"text":"a loop"},"unlinked":"","moves":[],"recurring":false,"noted":[],"unconfirmed":true,"conflicts":{"k":["h"]},"candidates":[],"stream":["h"],
 "authored":{"rich":{"body":null,"detail":null,"rationale":null,"waiting_on":null,"keys":{"body":null,"detail":null,"rationale":null,"waiting_on":null}},"block":{"kind":"decision"},"created":"2026-12-01","body":"","text":"","detail":"","waiting_on":"","rationale":["why"],"spec":null,"actor":"assistant","at":"2026-12-01T00:00:00Z","source":{"sender":"a","subject":"s","date":"2026-12-01","hash":"h","thread_id":"i","message_id":"m"},"subtodos":[]}},
{"todo":"n","state":"open","states":["open"],"at":"","claimed":"","value":null,"loop":null,"unlinked":"","moves":[],"recurring":false,"noted":[],"unconfirmed":false,"conflicts":{},"candidates":[],"stream":[],"authored":null},
{"todo":"a","state":"open","states":["open","completed"],"at":"","claimed":"completed","value":"absent","loop":{"from":"d","steps":[{"to":"t","read":"same-instant"},{"to":"d","read":"moved"}],"text":"a loop"},"unlinked":"","moves":[],"recurring":false,"noted":[],"unconfirmed":true,"conflicts":{"k":["h"]},"candidates":[],"stream":["h"],
 "authored":{"rich":{"body":null,"detail":null,"rationale":null,"waiting_on":null,"keys":{"body":null,"detail":null,"rationale":null,"waiting_on":null}},"block":{"kind":"todo","name":"todo"},"created":"2026-12-01","body":"","text":"","detail":"","waiting_on":"","rationale":["why"],"spec":null,"actor":"assistant","at":"2026-12-01T00:00:00Z","source":{"sender":"a","subject":"s","date":"2026-12-01","hash":"h","thread_id":"i","message_id":"m"},"subtodos":[]}}]}"#;

/// [`REHEARSAL`], for the worker that compiled the module to pass to `local_decisions` before it hands the module to
/// the page. V8 compiles a wasm function at its first call, into the module the tab's threads share, and a call
/// through the export compiles its shim too: the page's own first `local_decisions`, which waits on the box's fold
/// and on that hand-over, compiles nothing as a page draws.
#[wasm_bindgen]
pub fn locals_rehearsal() -> String {
    REHEARSAL.to_owned()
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

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::{Value, json};

    use super::*;

    /// A fold whose entries carry the given blocks, `None` for a todo never authored.
    fn fold(blocks: &[Option<&str>]) -> Value {
        let entries: Vec<Value> = blocks
            .iter()
            .enumerate()
            .map(|(n, block)| entry(&format!("t{n}"), *block))
            .collect();
        json!({"at": "2026-12-01T00:00:00Z", "heads": [], "read": {}, "entries": entries, "failed": [], "next": null})
    }

    fn entry(todo: &str, block: Option<&str>) -> Value {
        let authored = block.map(|b| {
            json!({
                "rich": {"body": null, "detail": null, "rationale": null, "waiting_on": null, "keys": {"body": null, "detail": null, "rationale": null, "waiting_on": null}},
                "block": if b == "decision" { json!({"kind": "decision"}) } else { json!({"kind": "todo", "name": b}) },
                "created": "2026-12-01", "body": "", "text": "", "detail": "",
                "waiting_on": "", "rationale": [], "spec": null, "actor": "assistant",
                "at": "2026-12-01T00:00:00Z", "source": null, "subtodos": [],
            })
        });
        json!({
            "todo": todo, "state": "open", "states": ["open"], "at": "", "claimed": "", "value": null,
            "loop": null, "unlinked": "", "moves": [], "recurring": false, "noted": [], "unconfirmed": false, "conflicts": {},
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

    /// The rehearsal reaches the code a real fold does: it parses, and keeps its decision alone.
    #[test]
    fn the_rehearsal_is_a_fold_whose_decision_is_kept() {
        let answer: Value =
            serde_json::from_str(&decisions(REHEARSAL).expect("a fold")).expect("prints");
        let kept: Vec<&str> = answer["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .map(|e| e["todo"].as_str().expect("a todo"))
            .collect();
        assert_eq!(kept, ["d"]);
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
            for field in ["at", "heads", "read", "failed", "next"] {
                prop_assert_eq!(&answer[field], &whole[field]);
            }
        }
    }
}
