//! The shell's questions to the views module (`ask`) and their answers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::chrome;
use crate::dock::{self, Presses, Say};
use crate::header::{self, Header};
use crate::held::Unsent;
use crate::keys::{self, Action, Press, Shortcut};
use crate::login::Login;
use crate::outbox::{Outbox, Stepped};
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
    Heads {
        heads: Vec<String>,
    },
    Header(header::Asked),
    Outbox {
        outbox: Outbox,
        unsent: BTreeMap<String, Unsent>,
        #[ts(type = "number")]
        now: i64,
    },
    Login {
        login: String,
        actor: Option<String>,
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
    Text(String),
    Header(Header),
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
        Ask::Href { route } => Answered::Text(route.href()),
        Ask::Key { press } => Answered::Key(keys::action(&press)),
        Ask::Shortcuts => Answered::Shortcuts(keys::shortcuts()),
        Ask::Heads { heads } => Answered::Text(chrome::heads_shown(&heads)),
        Ask::Header(asked) => Answered::Header(header::of(asked)),
        Ask::Outbox {
            outbox,
            unsent,
            now,
        } => Answered::Outbox(outbox.step(&unsent, now)),
        Ask::Login { login, actor } => Answered::Login(Login::of(login, actor)),
        Ask::Dock { route, say } => Answered::Dock(dock::of(&route, &say)),
        Ask::Hidden { about, under, say } => Answered::Presses(dock::hidden(&about, &under, &say)),
        Ask::Went { about, presses } => Answered::Presses(dock::went(&about, &presses)),
    }
}
