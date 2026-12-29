//! Suzatary's browser module: the Prodrome's exports at this application's schemas; every method
//! calls the core once, so the tab and the box are one reading. A print that does not parse at the
//! schema is left out with what rests on it (SPEC law 44).
#![forbid(unsafe_code)]

mod asks;
mod bars;
mod chain;
mod chains;
mod counts;
mod decision;
mod evaluator;
mod fetches;
mod inbox_moves;
mod inbox_rows;
mod inbox_thread;
mod left_out;
mod line_rows;
mod literals;
mod locals;
mod memo;
mod object_rows;
mod own_row;
mod progress;
mod prose;
mod pulls;
mod receipt;
mod relist;
mod rendering;
mod rows;
mod seal;
mod secretary;
mod seek;
mod session;
mod signatures;
mod spelled;
#[cfg(test)]
mod surface;
mod telling;
mod todos;
mod told;
mod topics;
mod tripwire;
mod unrendered;

use prodrome_data::instant::datetime_of;
use prodrome_data::literal::Datetime;
use wasm_bindgen::JsError;

pub use bars::Bars;
pub use chain::Chain;
pub use chains::{Chains, Linker};
pub use fetches::Fetches;
pub use inbox_moves::InboxBefore;
pub use inbox_rows::Proposals;
pub use inbox_thread::InboxThread;
pub use left_out::LeftOut;
pub use relist::Relist;
pub use session::Session;

type Event = suzatary_record::record::ChainEvent;

prodrome_wasm_exports::schema!(Todos = suzatary_record::record::Record, composed);

fn refused(reason: impl AsRef<str>) -> JsError {
    JsError::new(reason.as_ref())
}

/// The instant a page names in ISO form. It is the caller's claim and nothing clamps it: a wrong
/// clock is `verify`'s to report, never this crate's to rewrite.
fn instant(at: &str) -> Result<Datetime, JsError> {
    let at = prodrome_wasm_exports::wire::parse_instant("at", at).map_err(refused)?;
    datetime_of(at).map_err(|e| refused(format!("at: {e}")))
}

/// An export's JSON argument, read as `A`; `what` names it in the refusal.
fn parsed<A: serde::de::DeserializeOwned>(what: &str, text: &str) -> Result<A, JsError> {
    serde_json::from_str(text).map_err(|e| refused(format!("{what}: {e}")))
}

/// The box's wire type, printed as its route prints it.
fn json(value: &impl serde::Serialize) -> Result<String, JsError> {
    serde_json::to_string(value).map_err(|e| refused(format!("could not print the answer: {e}")))
}

/// A reading printed whole in UTF-8, which the page parses once (`web/src/wire/text.ts`), and
/// beside it, as JSON, the little of it the worker reads itself.
#[wasm_bindgen::prelude::wasm_bindgen(getter_with_clone)]
pub struct Read {
    pub text: Vec<u8>,
    pub said: String,
}

fn read(value: &impl serde::Serialize, said: &impl serde::Serialize) -> Result<Read, JsError> {
    Ok(Read {
        text: json(value)?.into_bytes(),
        said: json(said)?,
    })
}

fn printed(value: &serde_json::Value) -> Result<String, JsError> {
    prodrome_wasm_exports::printed(value).map_err(refused)
}
