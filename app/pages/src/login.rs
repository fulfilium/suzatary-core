//! Who `/api/me` says this tab is, parsed once where it arrives.

use serde::Serialize;
use ts_rs::TS;

/// A login that writes, a login that only reads, or this box's own node, which the gate names
/// with no login and never lets write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Login {
    Box,
    Reads { login: String },
    Writes { login: String, actor: String },
}

impl Login {
    pub(crate) fn of(login: String, actor: Option<String>) -> Login {
        match (login.as_str(), actor) {
            ("", _) => Login::Box,
            (_, None) => Login::Reads { login },
            (_, Some(actor)) => Login::Writes { login, actor },
        }
    }
}
