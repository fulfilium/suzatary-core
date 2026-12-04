//! The keys the box keeps rendered blocks under, named by the same core the box runs.

use suzatary_base::answer::Renderable;
use suzatary_todo::rendering::ANSWER;
use wasm_bindgen::prelude::*;

/// The answer template's key at `source`, as the box prints it beside the block's HTML.
#[wasm_bindgen]
pub fn answer_key(source: &str) -> Result<String, JsError> {
    ANSWER
        .key(&Renderable::of(source))
        .map_err(|e| JsError::new(&e.to_string()))
}
