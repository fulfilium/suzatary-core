//! The shell's questions to the views module (`ask`) and their answers.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::login::{self, Login};
use crate::outbox::{self, Stepped};

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "ShellAsk")]
pub enum Ask {
    Outbox(outbox::Asked),
    Login(login::Asked),
}

/// Printed as its case's value alone.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(untagged)]
#[ts(rename = "ShellAnswer")]
pub enum Answered {
    Outbox(Stepped),
    Login(Login),
}

#[must_use]
pub fn answer(a: Ask) -> Answered {
    match a {
        Ask::Outbox(asked) => Answered::Outbox(outbox::step(asked)),
        Ask::Login(asked) => Answered::Login(login::of(asked)),
    }
}
