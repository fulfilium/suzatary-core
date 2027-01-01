//! What the shell tells of this device and its line to the box, and the things elsewhere it means.

use prodrome_json::FromJson;
use ts_rs::TS;

use crate::elsewhere::{Kind, Thing, Way};
use crate::link::Link;
use crate::places::Place;
use crate::settings::{Section, Theme};

/// Read as one value, so no reader sees half of a change.
#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "StripFacts")]
pub(crate) struct Facts {
    /// The address of the page in focus: a move is a change of it.
    pub(crate) place: String,
    /// The reference the page in focus is about, none for a page of many things.
    pub(crate) about: Option<String>,
    /// The open chain.
    pub(crate) chain: String,
    /// Every chain the box serves.
    pub(crate) served: Vec<String>,
    pub(crate) theme: Theme,
    /// The reference each talk on the screen is about.
    pub(crate) talks: Vec<String>,
    pub(crate) link: Link,
    pub(crate) held: Vec<Thing>,
    pub(crate) syncing: Vec<Sync>,
    pub(crate) left: Vec<Left>,
    /// Why this device cannot sign.
    pub(crate) unsigning: Option<String>,
    pub(crate) build: Build,
}

/// A store whose copy is on its way, and how far it has come.
#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "StripSync")]
pub(crate) struct Sync {
    /// The store's name in a sentence.
    of: String,
    words: String,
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
        key: String,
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
    /// One write refused is one thing: where the outbox names it, its copy does not name it again.
    pub(crate) fn things(&self) -> impl Iterator<Item = Thing> + '_ {
        self.held
            .iter()
            .cloned()
            .chain(
                self.left
                    .iter()
                    .map(Left::thing)
                    .filter(|left| self.held.iter().all(|h| h.key != left.key)),
            )
            .chain(self.unsigning.as_deref().map(unsigning))
            .chain(self.link.thing())
            .chain(self.syncing.iter().map(Sync::thing))
            .chain(self.build.thing())
    }
}

impl Sync {
    fn thing(&self) -> Thing {
        let mut of = self.of.chars();
        let about = of
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .chain(of)
            .collect();
        Thing {
            kind: Kind::Syncing,
            key: format!("sync/{}", self.of),
            words: self.words.clone(),
            about: Some(about),
            typed: Vec::new(),
            ways: Vec::new(),
        }
    }
}

fn unsigning(why: &str) -> Thing {
    Thing {
        kind: Kind::CannotSign,
        key: "signing".to_owned(),
        words: why.to_owned(),
        about: None,
        typed: Vec::new(),
        ways: vec![Way::Open {
            href: Place::Settings(Section::Device).href(),
        }],
    }
}

impl Left {
    fn thing(&self) -> Thing {
        let thing = |kind, key: String, words: String, about, ways| Thing {
            kind,
            key,
            words,
            about,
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
                    Some(change),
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
                thing(Kind::LeftOut, format!("copy/{copy}"), words, None, ways)
            }
            Left::Told { key, words } => {
                thing(Kind::LeftOut, key.clone(), words.clone(), None, Vec::new())
            }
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
            about: None,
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
            about: Some("The box".to_owned()),
            typed: Vec::new(),
            ways: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use proptest::prelude::*;

    use super::*;

    fn held() -> impl Strategy<Value = Thing> {
        let kind = proptest::sample::select(vec![Kind::Refused, Kind::Unsaved, Kind::NotSent]);
        (kind, 0..6_u8).prop_map(|(kind, n)| Thing {
            kind,
            key: n.to_string(),
            words: format!("held {n}"),
            about: None,
            typed: Vec::new(),
            ways: Vec::new(),
        })
    }

    fn refused() -> impl Strategy<Value = Left> {
        (0..6_u8).prop_map(|n| Left::Refused {
            name: n.to_string(),
            words: None,
            of: "the inbox".to_owned(),
            why: "no".to_owned(),
            resting: 0,
            copy: "store/inbox".to_owned(),
            drops: None,
        })
    }

    fn by_key<T>(ts: Vec<T>, key: impl Fn(&T) -> String) -> Vec<T> {
        let mut seen = BTreeSet::new();
        ts.into_iter().filter(|t| seen.insert(key(t))).collect()
    }

    proptest! {
        /// The outbox and a copy may both name one write. It is one row, and the outbox's words are kept.
        #[test]
        fn a_write_is_one_thing(
            held in proptest::collection::vec(held(), 0..6),
            left in proptest::collection::vec(refused(), 0..6),
        ) {
            let facts = Facts {
                place: "#/".to_owned(),
                about: None,
                chain: "life".to_owned(),
                served: Vec::new(),
                theme: Theme::Auto,
                talks: Vec::new(),
                link: Link::Connected,
                held: by_key(held, |t| t.key.clone()),
                syncing: Vec::new(),
                left: by_key(left, |l| l.thing().key),
                unsigning: None,
                build: Build::None,
            };
            let named: BTreeSet<String> = facts
                .held
                .iter()
                .map(|t| t.key.clone())
                .chain(facts.left.iter().map(|l| l.thing().key))
                .collect();
            let things: Vec<Thing> = facts.things().collect();
            prop_assert_eq!(things.len(), named.len());
            prop_assert!(facts.held.iter().all(|t| things.contains(t)));
        }
    }
}
