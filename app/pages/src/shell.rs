//! The shell's questions to the views module (`ask`) and their answers.

use serde::{Deserialize, Serialize};
use suzatary_base::reference::Reference;
use ts_rs::TS;

use crate::destination::Bar;
use crate::keys::{self, Action, Press, Shortcut};
use crate::login::{self, Login};
use crate::nav::{Nav, Standing};
use crate::outbox::{self, Stepped};
use crate::route::Route;
use crate::subject;

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "ShellAsk")]
pub enum Ask {
    Key {
        press: Press,
    },
    Shortcuts,
    Nav {
        bar: Bar,
        standing: Standing,
    },
    Outbox(outbox::Asked),
    Login(login::Asked),
    /// What the secretary beside `route` is about.
    Subject {
        route: Route,
        chain: String,
        /// The reference that page names itself by.
        named: Option<String>,
    },
}

/// Printed as its case's value alone.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(untagged)]
#[ts(rename = "ShellAnswer")]
pub enum Answered {
    Nav(Nav),
    Outbox(Stepped),
    Login(Login),
    Key(Option<Action>),
    Shortcuts(Vec<Shortcut>),
    Subject(#[ts(type = "string | null")] Option<Reference>),
}

#[must_use]
pub fn answer(a: Ask) -> Answered {
    match a {
        Ask::Key { press } => Answered::Key(keys::action(&press)),
        Ask::Shortcuts => Answered::Shortcuts(keys::shortcuts()),
        Ask::Nav { bar, standing } => Answered::Nav(Nav::of(&bar, standing)),
        Ask::Outbox(asked) => Answered::Outbox(outbox::step(asked)),
        Ask::Login(asked) => Answered::Login(login::of(asked)),
        Ask::Subject {
            route,
            chain,
            named,
        } => Answered::Subject(subject::of(&route, &chain, named.as_deref())),
    }
}
