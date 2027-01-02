//! One todo as the folds read it: authoring, views, decisions, renders and the templates that
//! draw them.

#![forbid(unsafe_code)]

pub mod authoring;
pub mod calibration;
pub mod decisions;
pub mod held;
pub mod members;
pub mod one_store;
pub mod pages;
pub mod printing;
pub mod reading;
pub mod render;
pub mod rendering;
pub mod rule;
pub mod shown;
pub mod template;
pub mod todos;
pub mod undo;
pub mod view;
pub mod waits;
pub mod work;
pub mod wire {
    //! The web's payloads of a todo.
    pub mod todo;
}

// The inert renderer: test support.
#[cfg(any(test, feature = "nothing"))]
#[path = "../tests/support/nothing.rs"]
mod nothing;
