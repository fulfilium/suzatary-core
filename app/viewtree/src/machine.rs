//! A state a host holds in the module and steps with its events, as one class per machine
//! (`export_machine!`, `export_stepper!`): JSON in, JSON out.

use serde::Serialize;
use serde::de::DeserializeOwned;
use ts_rs::{TS, TypeVisitor};

/// A state stepped by the host's events, which the host may also question.
pub trait Machine: Default + Serialize + Sized {
    type Event: DeserializeOwned;
    type Question: DeserializeOwned;
    type Answer: Serialize;

    /// `None` when the event changes nothing, so the host keeps what it holds and wakes nobody.
    fn step(&self, event: Self::Event) -> Option<Self>;

    fn ask(&self, question: &Self::Question) -> Self::Answer;
}

/// The machine's types, for the host's generated declarations.
pub fn declare<M>(visit: &mut impl TypeVisitor)
where
    M: Machine + TS + 'static,
    M::Event: TS + 'static,
    M::Question: TS + 'static,
    M::Answer: TS + 'static,
{
    visit.visit::<M>();
    visit.visit::<M::Event>();
    visit.visit::<M::Question>();
    visit.visit::<M::Answer>();
}

/// A wasm-bindgen class `$class` over a [`Machine`]: `new()`, `step(event)`, which answers the
/// JSON of the new state or `undefined` when nothing moved, and `ask(question)`. Needs
/// `wasm-bindgen` and `serde_json`.
#[macro_export]
macro_rules! export_machine {
    ($class:ident = $machine:ty) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        #[derive(Default)]
        pub struct $class($machine);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $class {
            #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
            #[must_use]
            pub fn new() -> $class {
                $class::default()
            }

            pub fn step(&mut self, event: &str) -> Result<Option<String>, wasm_bindgen::JsError> {
                let failed =
                    |e: serde_json::Error| wasm_bindgen::JsError::new(&format!("step: {e}"));
                let event = serde_json::from_str(event).map_err(failed)?;
                match $crate::machine::Machine::step(&self.0, event) {
                    None => Ok(None),
                    Some(next) => {
                        let printed = serde_json::to_string(&next).map_err(failed)?;
                        self.0 = next;
                        Ok(Some(printed))
                    }
                }
            }

            pub fn ask(&self, question: &str) -> Result<String, wasm_bindgen::JsError> {
                serde_json::from_str(question)
                    .and_then(|q| {
                        serde_json::to_string(&$crate::machine::Machine::ask(&self.0, &q))
                    })
                    .map_err(|e| wasm_bindgen::JsError::new(&format!("ask: {e}")))
            }
        }
    };
}

/// A state stepped by the host's events, each step answering what the host draws and does next;
/// the host holds nothing of the state.
pub trait Stepper: Default {
    type Event: DeserializeOwned;
    type Step: Serialize;
    type Reading: Serialize;

    fn step(&mut self, event: Self::Event) -> Self::Step;

    /// What the host draws before any event.
    fn reading(&self) -> Self::Reading;
}

/// The stepper's types, for the host's generated declarations.
pub fn declare_stepper<S>(visit: &mut impl TypeVisitor)
where
    S: Stepper,
    S::Event: TS + 'static,
    S::Step: TS + 'static,
{
    visit.visit::<S::Event>();
    visit.visit::<S::Step>();
}

/// A wasm-bindgen class `$class` over a [`Stepper`]: `new()`, `reading()` and `step(event)`, each
/// printing JSON. Needs `wasm-bindgen` and `serde_json`.
#[macro_export]
macro_rules! export_stepper {
    ($class:ident = $stepper:ty) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        #[derive(Default)]
        pub struct $class($stepper);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $class {
            #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
            #[must_use]
            pub fn new() -> $class {
                $class::default()
            }

            pub fn reading(&self) -> Result<String, wasm_bindgen::JsError> {
                serde_json::to_string(&$crate::machine::Stepper::reading(&self.0))
                    .map_err(|e| wasm_bindgen::JsError::new(&format!("reading: {e}")))
            }

            pub fn step(&mut self, event: &str) -> Result<String, wasm_bindgen::JsError> {
                serde_json::from_str(event)
                    .and_then(|e| {
                        serde_json::to_string(&$crate::machine::Stepper::step(&mut self.0, e))
                    })
                    .map_err(|e| wasm_bindgen::JsError::new(&format!("step: {e}")))
            }
        }
    };
}
