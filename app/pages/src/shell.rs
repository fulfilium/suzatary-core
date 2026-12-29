//! The shell's questions to the views module (`ask`) and their answers.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::destination::Bar;
use crate::dock::{self, Presses, Say};
use crate::keys::{self, Action, Press, Shortcut};
use crate::login::{self, Login};
use crate::nav::{Nav, Standing};
use crate::outbox::{self, Stepped};
use crate::route::Route;

pub use crate::dock::Press as Pressed;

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
    Dock {
        route: Route,
        say: Say,
    },
    Hidden {
        about: String,
        under: Route,
        say: Say,
    },
    Went {
        about: String,
        #[ts(type = "Record<string, DockPress>")]
        presses: Presses,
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
    Dock(dock::Said),
    Presses(#[ts(type = "Record<string, DockPress>")] Presses),
}

#[must_use]
pub fn answer(a: Ask) -> Answered {
    match a {
        Ask::Key { press } => Answered::Key(keys::action(&press)),
        Ask::Shortcuts => Answered::Shortcuts(keys::shortcuts()),
        Ask::Nav { bar, standing } => Answered::Nav(Nav::of(&bar, standing)),
        Ask::Outbox(asked) => Answered::Outbox(outbox::step(asked)),
        Ask::Login(asked) => Answered::Login(login::of(asked)),
        Ask::Dock { route, say } => Answered::Dock(dock::of(&route, &say)),
        Ask::Hidden { about, under, say } => Answered::Presses(dock::hidden(&about, &under, &say)),
        Ask::Went { about, presses } => Answered::Presses(dock::went(&about, &presses)),
    }
}
