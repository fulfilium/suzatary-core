use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use suzatary_todo::wire::todo::Neighbour;

/// `GET /api/about`.
#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
pub struct AboutPayload {
    /// `dev` when unstamped.
    pub version: String,
    /// Short git revision, or `dev` outside the flake.
    pub build: String,
    /// From `app/release.toml`, first named first.
    pub completes: Vec<Shipped>,
}

#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
pub struct Shipped {
    pub todo: String,
    /// `null` where the chain is not served or does not hold the todo.
    pub held: Option<HeldTodo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct HeldTodo {
    pub row: Neighbour,
    /// Plain text.
    pub title: String,
}

/// `GET /api/overview`: never a secret's name or value.
#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
pub struct Overview {
    /// In `Group::ALL`'s order; one nothing is connected to holds no line.
    pub groups: Vec<OverviewGroup>,
    pub ask: String,
    /// From the catalog, in the order Settings offers it.
    pub offers: Vec<Offer>,
    pub push: Push,
}

/// How far the box's half of a push reaches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub enum Push {
    NoPlugin,
    NoSender,
    /// The `fcm` plugin's credential does not resolve.
    NoKey,
    Sends {
        phones: Vec<Phone>,
    },
}

/// A token the box holds: the device key it was registered under, and the SHA-256 of the token in
/// hex, so the token itself reaches no page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct Phone {
    pub key: String,
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct Offer {
    /// The template's name, which a `SetUp` line names.
    pub template: String,
    pub group: suzatary_connect::connect::Group,
    /// As a sentence ends with it: `a Google account (its mail and calendars)`.
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct OverviewGroup {
    pub group: suzatary_connect::connect::Group,
    pub lines: Vec<OverviewLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct OverviewLine {
    /// Its identity within its group, never a secret's name.
    pub key: String,
    pub label: String,
    pub detail: Option<String>,
    pub standing: suzatary_connect::connect::Standing,
    /// Each a `proposal:<conversation>/<n>`; every need's on one line only.
    pub cards: Vec<String>,
    /// Each stored secret it reads that a Secret card can replace.
    pub replaces: Vec<Replace>,
}

impl OverviewLine {
    /// Begins the key of a line that shows one credential of a plugin.
    pub const CREDENTIAL: &str = "credential:";

    /// Whether its secret is a plugin's, whose address a Grant card may have to allow before the
    /// box takes it. No other line ever holds a Grant card.
    #[must_use]
    pub fn is_credential(&self) -> bool {
        self.key.starts_with(Self::CREDENTIAL)
    }
}

/// A stored secret a line offers to replace, by an ask naming its handle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct Replace {
    pub label: String,
    /// How a page names it: never the secret's name.
    pub handle: String,
}
