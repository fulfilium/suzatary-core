//! What the shell asks the views module beside its programs (`ask`), and what it is answered.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::chrome;
use crate::dock::{self, Presses, Say};
use crate::keys::{self, Action, Press, Shortcut};
use crate::route::Route;

pub use crate::dock::Press as Pressed;

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "ShellAsk")]
pub enum Ask {
    Href {
        route: Route,
    },
    Key {
        press: Press,
    },
    Shortcuts,
    /// The heads of the box's stream, as the live line names them.
    Heads {
        heads: Vec<String>,
    },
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
    Href(String),
    Key(Option<Action>),
    Shortcuts(Vec<Shortcut>),
    Said(String),
    Dock(dock::Said),
    Presses(#[ts(type = "Record<string, DockPress>")] Presses),
}

#[must_use]
pub fn answer(a: Ask) -> Answered {
    match a {
        Ask::Href { route } => Answered::Href(route.href()),
        Ask::Key { press } => Answered::Key(keys::action(&press)),
        Ask::Shortcuts => Answered::Shortcuts(keys::shortcuts()),
        Ask::Heads { heads } => Answered::Said(chrome::heads_shown(&heads)),
        Ask::Dock { route, say } => Answered::Dock(dock::of(&route, &say)),
        Ask::Hidden { about, under, say } => Answered::Presses(dock::hidden(&about, &under, &say)),
        Ask::Went { about, presses } => Answered::Presses(dock::went(&about, &presses)),
    }
}
