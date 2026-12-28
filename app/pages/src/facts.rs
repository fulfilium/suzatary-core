// What the shell tells of this device and its line to the box, and the things elsewhere it means.

use prodrome_json::FromJson;
use ts_rs::TS;

use crate::desk::Back;
use crate::elsewhere::{Kind, Thing, Way};
use crate::link::Link;
use crate::places::Place;
use crate::settings::Section;

/// Read as one value, so no reader sees half of a change.
#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "StripFacts")]
pub struct Facts {
    /// The address on the screen: a move is a change of it.
    pub(crate) place: String,
    pub(crate) back: Option<Back>,
    pub(crate) door: Door,
    pub(crate) link: Link,
    pub(crate) held: Vec<Thing>,
    /// What a sync under way says of each store.
    pub(crate) syncing: Vec<String>,
    pub(crate) left: Vec<Left>,
    /// Why this device cannot sign.
    pub(crate) unsigning: Option<String>,
    pub(crate) build: Build,
}

/// Whether the strip's far end offers the secretary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "StripDoor")]
pub(crate) enum Door {
    Secretary,
    /// Its talk is on the screen already.
    Empty,
}

/// What a copy on this device leaves out. `drops` is how many unsent changes go with the copy when
/// it is taken anew, where that is known.
#[derive(Debug, Clone, FromJson, TS)]
#[serde(tag = "type")]
#[ts(rename = "StripLeft")]
pub(crate) enum Left {
    Refused {
        name: String,
        /// The change in the person's words, where the device can read it.
        words: Option<String>,
        of: String,
        why: String,
        #[ts(type = "number")]
        resting: usize,
        copy: String,
        #[ts(type = "number | null")]
        drops: Option<usize>,
    },
    Unread {
        copy: String,
        words: String,
        #[ts(type = "number | null")]
        drops: Option<usize>,
        reset: Reset,
    },
    Told {
        words: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "StripReset")]
pub(crate) enum Reset {
    Offered,
    Running,
}

/// The app's build, as its worker says.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
#[ts(rename = "StripBuild")]
pub(crate) enum Build {
    None,
    Updated { version: String, revision: String },
    Ready { version: String },
    Leaving { version: String },
}

impl Facts {
    pub(crate) fn things(&self) -> impl Iterator<Item = Thing> + '_ {
        self.held
            .iter()
            .cloned()
            .chain(self.left.iter().map(Left::thing))
            .chain(self.unsigning.as_deref().map(unsigning))
            .chain(self.link.thing())
            .chain((!self.syncing.is_empty()).then(|| Thing {
                kind: Kind::Syncing,
                key: "sync".to_owned(),
                words: self.syncing.join(" "),
                typed: Vec::new(),
                ways: Vec::new(),
            }))
            .chain(self.build.thing())
    }
}

fn unsigning(why: &str) -> Thing {
    Thing {
        kind: Kind::CannotSign,
        key: "signing".to_owned(),
        words: why.to_owned(),
        typed: Vec::new(),
        ways: vec![Way::Open {
            href: Place::Settings(Section::Device).href(),
        }],
    }
}

impl Left {
    fn thing(&self) -> Thing {
        let thing = |kind, key: String, words: String, ways| Thing {
            kind,
            key,
            words,
            typed: Vec::new(),
            ways,
        };
        match self {
            Left::Refused {
                name,
                words,
                of,
                why,
                resting,
                copy,
                drops,
            } => {
                let change = words.clone().unwrap_or_else(|| format!("A change to {of}"));
                let waits = match resting {
                    0 => String::new(),
                    1 => " 1 later change waits on it.".to_owned(),
                    n => format!(" {n} later changes wait on it."),
                };
                let why = why.trim_end_matches('.');
                thing(
                    Kind::Refused,
                    name.clone(),
                    format!("{change}: the box refused it: {why}.{waits}"),
                    vec![Way::LetGoWith {
                        copy: copy.clone(),
                        drops: *drops,
                    }],
                )
            }
            Left::Unread {
                copy,
                words,
                drops,
                reset,
            } => {
                let (words, ways) = match reset {
                    Reset::Offered => (
                        words.clone(),
                        vec![Way::Reset {
                            copy: copy.clone(),
                            drops: *drops,
                        }],
                    ),
                    Reset::Running => (format!("{words} Resetting this copy…"), Vec::new()),
                };
                thing(Kind::LeftOut, format!("copy/{copy}"), words, ways)
            }
            Left::Told { words } => thing(Kind::LeftOut, words.clone(), words.clone(), Vec::new()),
        }
    }
}

impl Build {
    fn thing(&self) -> Option<Thing> {
        let (words, ways) = match self {
            Build::None => return None,
            Build::Updated { version, revision } => (
                format!("Updated to Suzatary {version} ({revision})"),
                vec![Way::Dismiss],
            ),
            Build::Ready { version } => (
                format!("Suzatary {version} is ready"),
                vec![Way::Reload, Way::Dismiss],
            ),
            Build::Leaving { version } => (format!("Opening Suzatary {version}…"), Vec::new()),
        };
        Some(Thing {
            kind: Kind::NewVersion,
            key: "build".to_owned(),
            words,
            typed: Vec::new(),
            ways,
        })
    }
}

impl Link {
    fn thing(&self) -> Option<Thing> {
        let (kind, words) = match self {
            Link::Connected | Link::Named { .. } => return None,
            Link::Quiet => (Kind::Connecting, "Connecting to the box…"),
            Link::Off => (
                Kind::Offline,
                "This device does not reach the box. What you change is kept here and goes by itself.",
            ),
        };
        Some(Thing {
            kind,
            key: "link".to_owned(),
            words: words.to_owned(),
            typed: Vec::new(),
            ways: Vec::new(),
        })
    }
}
