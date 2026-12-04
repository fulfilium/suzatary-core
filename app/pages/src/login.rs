use serde::{Deserialize, Serialize};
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

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(rename = "LoginAsk")]
pub(crate) struct Asked {
    login: String,
    actor: Option<String>,
}

pub(crate) fn of(Asked { login, actor }: Asked) -> Login {
    match (login.as_str(), actor) {
        ("", _) => Login::Box,
        (_, None) => Login::Reads { login },
        (_, Some(actor)) => Login::Writes { login, actor },
    }
}
