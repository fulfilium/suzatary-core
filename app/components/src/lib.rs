//! Parts of a page that name no application. See the README.
#![forbid(unsafe_code)]

pub mod choice;
pub mod component;
pub mod label;
pub mod laws;
pub mod settle;
pub mod share;
pub mod toggle;

pub use choice::{Choice, Chosen, Out, Pick, PlacedChoice};
pub use component::Component;
pub use label::{Count, Label};
pub use settle::Settle;
pub use share::Share;
pub use toggle::{Became, PlacedToggle, Press, Switch, Toggle};
