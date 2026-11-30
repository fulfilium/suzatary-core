//! §7, the evaluator a page prices and draws with.

use prodrome_data::instant::iso;
use prodrome_fpl::breaks::linked_series_knots as knots;
use prodrome_fpl::fpl;
use prodrome_reading::view::Unlinked;
use prodrome_wasm_exports::json;
use prodrome_wasm_exports::linked::linked_json;
use prodrome_wasm_exports::wire::{
    History, object, parse_env, parse_instant, parse_linked, parse_specs, parse_term,
};
use serde_json::Value;
use wasm_bindgen::prelude::*;

use crate::{printed, refused};

/// What a closed term or the JSON of a link is worth at `now` under `env`; `undefined` is `∅`,
/// a loop included, and a number, not a print, since a caller does arithmetic on it. Where the
/// link does not link at `now`, the refusal is the Prodrome's sentence.
#[wasm_bindgen]
pub fn fulfillment(term: &str, now: &str, env: &str) -> Result<Option<f64>, JsError> {
    let linked = parse_linked("term", term).map_err(refused)?;
    let now = parse_instant("now", now).map_err(refused)?;
    let env = parse_env(env).map_err(refused)?;
    match linked.fulfillment(now, &env) {
        fpl::Standing::Term(value) => Ok(value),
        fpl::Standing::OnLoop => Ok(None),
        fpl::Standing::Unknown(nodes) => Err(refused(format!(
            "link: {}",
            Unlinked {
                nodes: &nodes,
                home: &None
            }
        ))),
    }
}

/// A stored term's canonical print, read with §2's own parser.
#[wasm_bindgen]
pub fn term_json(literal: &str) -> Result<String, JsError> {
    let term = fpl::parse_term(literal).map_err(|e| refused(format!("term: {}", e.0)))?;
    printed(&json::to_json(&term))
}

/// `term` linked as no todo's function in the chain whose functions are `specs` (`{todo: term}`):
/// the JSON of a link, which is a closed term where it is one at every instant.
#[wasm_bindgen]
pub fn link(term: &str, specs: &str) -> Result<String, JsError> {
    let term = parse_term("term", term).map_err(refused)?;
    let specs = parse_specs(specs).map_err(refused)?;
    let home = fpl::Prodrome::Legacy;
    let stores = fpl::Stores::new().with(
        home.clone(),
        fpl::Member {
            specs,
            env: fpl::Env::new(),
        },
    );
    printed(&linked_json(&fpl::link_term(&term, &home, &stores)))
}

/// The knots of a closed term or the JSON of a link over `[from, to]`, each priced against
/// `history` as of its own instant, and whether the knots are the curve.
#[wasm_bindgen]
pub fn series_knots(term: &str, from: &str, to: &str, history: &str) -> Result<String, JsError> {
    let term = parse_linked("term", term).map_err(refused)?;
    let from = parse_instant("from", from).map_err(refused)?;
    let to = parse_instant("to", to).map_err(refused)?;
    let past = History::parse(history).map_err(refused)?;
    let series = knots(&term, from, to, |at| past.at(at));
    printed(&object(vec![
        (
            "knots",
            Value::Array(
                series
                    .knots
                    .iter()
                    .map(|knot| {
                        Value::Array(vec![Value::String(iso(knot.at)), Value::from(knot.value)])
                    })
                    .collect(),
            ),
        ),
        ("exact", Value::Bool(series.exact)),
    ]))
}
