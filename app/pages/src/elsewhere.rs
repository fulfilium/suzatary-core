//! What runs or failed outside the page in view, as one value, and what the strip reads from it: its
//! mark, its words, its rows and its sentence.

use std::collections::BTreeSet;

use components::topline::Matter;
use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use viewtree::replica::Network;

/// What a thing is about. The order of the cases is the order of urgency, and nothing else holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson, TS)]
#[ts(rename = "StripKind")]
pub(crate) enum Kind {
    Refused,
    Unsaved,
    LeftOut,
    CannotSign,
    Asks,
    NotSent,
    Offline,
    Answering,
    Connecting,
    Syncing,
    NewVersion,
}

/// What a press on a row does. Each is an act or a move the app has outside the strip too.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson, TS)]
#[serde(tag = "type")]
#[ts(rename = "StripWay")]
pub(crate) enum Way {
    Open {
        href: String,
    },
    /// The card stays in the Inbox, and is not said here again.
    Later {
        card: String,
    },
    LetGo {
        held: String,
    },
    /// The box refused a change, and only a reset of its copy lets go of it. `drops` is how many
    /// unsent changes the copy holds, the refused one among them, where that is known.
    LetGoWith {
        copy: String,
        #[ts(type = "number | null")]
        drops: Option<usize>,
    },
    Reset {
        copy: String,
        #[ts(type = "number | null")]
        drops: Option<usize>,
    },
    Reload,
    Dismiss,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson, TS)]
#[ts(rename = "StripThing")]
pub(crate) struct Thing {
    pub(crate) kind: Kind,
    /// Names it, and no other thing, for as long as it lasts.
    pub(crate) key: String,
    pub(crate) words: String,
    /// What its row says once it is over, where its words tell of a moment that has passed.
    pub(crate) about: Option<String>,
    /// What the person typed, where no other place shows it.
    pub(crate) typed: Vec<String>,
    pub(crate) ways: Vec<Way>,
}

/// Every thing that runs or failed elsewhere, most urgent first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Elsewhere(BTreeSet<Thing>);

/// What the middle of the strip says, longest form first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Words {
    pub(crate) longest: String,
    pub(crate) shorter: Vec<String>,
}

impl Kind {
    /// What it asks of the person. `Offline` is no matter of its own: the mark draws it as the
    /// reach of the box.
    fn matter(self) -> Matter {
        match self {
            Kind::Refused | Kind::Unsaved | Kind::LeftOut | Kind::CannotSign => Matter::Failed,
            Kind::Asks => Matter::NeedsYou,
            Kind::NotSent | Kind::Answering | Kind::Connecting | Kind::Syncing => Matter::UnderWay,
            Kind::Offline | Kind::NewVersion => Matter::Nothing,
        }
    }

    /// It did not happen, and it does not mend itself.
    pub(crate) fn failed(self) -> bool {
        self.matter() == Matter::Failed
    }

    /// What is so of one that is over, whoever ended it.
    pub(crate) fn ended(self) -> &'static str {
        match self {
            Kind::Refused | Kind::Unsaved => "Not kept here any more.",
            Kind::LeftOut => "Nothing is left out here now.",
            Kind::CannotSign => "This device can sign.",
            Kind::Asks => "Does not ask here any more.",
            Kind::NotSent => "Does not wait any more.",
            Kind::Offline | Kind::Connecting => "Connected.",
            Kind::Answering => "Not writing any more.",
            Kind::Syncing => "Synced.",
            Kind::NewVersion => "Not offered any more.",
        }
    }

    fn words(self, n: usize) -> Words {
        let changes = if n == 1 { "change" } else { "changes" };
        let forms = |longest: String, shorter: &[String]| Words {
            longest,
            shorter: shorter.to_vec(),
        };
        match self {
            Kind::Refused => forms(format!("{n} {changes} refused"), &[format!("{n} refused")]),
            Kind::Unsaved => forms(format!("{n} not saved"), &[]),
            Kind::LeftOut => forms(
                format!("{n} {changes} left out"),
                &[format!("{n} left out")],
            ),
            Kind::CannotSign => forms("Cannot sign".to_owned(), &["Can't sign".to_owned()]),
            Kind::Asks => {
                let asks = if n == 1 { "asks" } else { "ask" };
                forms(format!("{n} {asks} for you"), &[format!("{n} {asks}")])
            }
            Kind::NotSent => forms(format!("{n} not sent"), &[]),
            Kind::Offline => forms("Offline".to_owned(), &[]),
            Kind::Answering => forms("Writing an answer".to_owned(), &["Answering".to_owned()]),
            Kind::Connecting => forms("Connecting…".to_owned(), &["Connecting".to_owned()]),
            Kind::Syncing => forms("Syncing".to_owned(), &[]),
            Kind::NewVersion => forms("New version".to_owned(), &["Update".to_owned()]),
        }
    }
}

impl Way {
    pub(crate) fn label(&self) -> String {
        match self {
            Way::Open { .. } => "Open".to_owned(),
            Way::Later { .. } => "Later".to_owned(),
            Way::LetGo { .. }
            | Way::LetGoWith {
                drops: Some(0 | 1), ..
            } => "Let it go".to_owned(),
            Way::LetGoWith { drops: Some(2), .. } => {
                "Let it go, and 1 other unsent change".to_owned()
            }
            Way::LetGoWith { drops: Some(n), .. } => {
                format!("Let it go, and {} other unsent changes", n - 1)
            }
            Way::LetGoWith { drops: None, .. } => {
                "Let it go, and every other change not yet at the box".to_owned()
            }
            Way::Reset { .. } => "Reset this copy from the box".to_owned(),
            Way::Reload => "Reload".to_owned(),
            Way::Dismiss => "Dismiss".to_owned(),
        }
    }
}

impl FromIterator<Thing> for Elsewhere {
    fn from_iter<I: IntoIterator<Item = Thing>>(things: I) -> Self {
        Elsewhere(things.into_iter().collect())
    }
}

impl Elsewhere {
    pub(crate) fn rows(&self) -> impl Iterator<Item = &Thing> {
        self.0.iter()
    }

    /// What the most urgent thing asks, and whether the box is in reach, whatever is most urgent.
    pub(crate) fn mark(&self) -> (Matter, Network) {
        let matter = self.0.first().map_or(Matter::Nothing, |t| t.kind.matter());
        let network = if self.offline() {
            Network::Offline
        } else {
            Network::Online
        };
        (matter, network)
    }

    /// None when nothing runs and nothing failed. The longest form says all that the mark draws.
    pub(crate) fn words(&self) -> Option<Words> {
        let kind = self.0.first()?.kind;
        let words = kind.words(self.0.iter().filter(|t| t.kind == kind).count());
        Some(if self.offline() && kind != Kind::Offline {
            Words {
                longest: format!("{}, offline", words.longest),
                shorter: std::iter::once(words.longest)
                    .chain(words.shorter)
                    .collect(),
            }
        } else {
            words
        })
    }

    /// The newest failure the person has not opened.
    pub(crate) fn sentence(&self, heard: &Heard) -> Option<&Thing> {
        heard
            .0
            .iter()
            .rev()
            .filter(|told| told.reading == Reading::Unread)
            .find_map(|told| self.failures().find(|t| t.key == told.key))
    }

    fn failures(&self) -> impl Iterator<Item = &Thing> {
        self.0.iter().filter(|t| t.kind.failed())
    }

    fn offline(&self) -> bool {
        self.0.iter().any(|t| t.kind == Kind::Offline)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson)]
enum Reading {
    Unread,
    Read,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
struct Told {
    key: String,
    reading: Reading,
}

/// The failures this device told the person of, oldest first, and which of them the person opened.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, FromJson)]
#[serde(transparent)]
pub(crate) struct Heard(Vec<Told>);

impl Heard {
    /// A failure that ended is forgotten, and a new one is the newest.
    #[must_use]
    pub(crate) fn meet(&self, elsewhere: &Elsewhere) -> Heard {
        let kept = self
            .0
            .iter()
            .filter(|told| elsewhere.failures().any(|t| t.key == told.key))
            .cloned();
        let new = elsewhere
            .failures()
            .filter(|t| !self.0.iter().any(|told| told.key == t.key))
            .map(|t| Told {
                key: t.key.clone(),
                reading: Reading::Unread,
            });
        Heard(kept.chain(new).collect())
    }

    #[must_use]
    pub(crate) fn opened(&self) -> Heard {
        Heard(
            self.0
                .iter()
                .map(|told| Told {
                    key: told.key.clone(),
                    reading: Reading::Read,
                })
                .collect(),
        )
    }
}

#[cfg(test)]
pub(crate) mod laws {
    use super::*;
    use proptest::prelude::*;

    const KINDS: [Kind; 11] = [
        Kind::Refused,
        Kind::Unsaved,
        Kind::LeftOut,
        Kind::CannotSign,
        Kind::Asks,
        Kind::NotSent,
        Kind::Offline,
        Kind::Answering,
        Kind::Connecting,
        Kind::Syncing,
        Kind::NewVersion,
    ];

    fn thing() -> impl Strategy<Value = Thing> {
        (proptest::sample::select(&KINDS[..]), 0..6_u8).prop_map(|(kind, n)| Thing {
            kind,
            key: format!("{kind:?}{n}"),
            words: format!("{kind:?} {n}"),
            about: None,
            typed: Vec::new(),
            ways: Vec::new(),
        })
    }

    pub(crate) fn elsewhere() -> impl Strategy<Value = Elsewhere> {
        proptest::collection::vec(thing(), 0..8).prop_map(|ts| ts.into_iter().collect())
    }

    /// What a person was told after a sequence of moments, some of them with the panel opened.
    fn heard() -> impl Strategy<Value = Heard> {
        proptest::collection::vec((elsewhere(), any::<bool>()), 0..5).prop_map(|moments| {
            moments.iter().fold(Heard::default(), |h, (e, open)| {
                let met = h.meet(e);
                if *open { met.opened() } else { met }
            })
        })
    }

    proptest! {
        /// A middle that says nothing always means "up to date".
        #[test]
        fn the_words_and_the_rows_are_quiet_together(e in elsewhere()) {
            let empty = e.rows().next().is_none();
            prop_assert_eq!(e.words().is_none(), empty);
        }

        /// A press shows first what the words spoke of.
        #[test]
        fn the_words_speak_of_the_first_row(e in elsewhere()) {
            if let Some(first) = e.rows().next() {
                let same: Elsewhere = e.rows().filter(|t| t.kind == first.kind).cloned().collect();
                let spoken = same.words().map(|w| w.longest);
                let words = e.words().into_iter().flat_map(|w| std::iter::once(w.longest).chain(w.shorter));
                prop_assert!(words.into_iter().any(|w| Some(w) == spoken));
                prop_assert!(e.rows().all(|t| first.kind <= t.kind));
            }
        }

        /// The sentence is a row, a failure, and never less urgent than what the words speak of.
        #[test]
        fn a_sentence_is_one_of_the_rows_and_the_first_row_failed_too(e in elsewhere(), h in heard()) {
            if let Some(said) = e.sentence(&h.meet(&e)) {
                prop_assert!(said.kind.failed());
                prop_assert!(e.rows().any(|t| t == said));
                prop_assert!(e.rows().next().is_some_and(|t| t.kind.failed()));
            }
        }

        /// A failure is said until the panel was opened on it, and never again after that.
        #[test]
        fn a_failure_is_said_until_it_was_opened(e in elsewhere(), next in elsewhere(), h in heard()) {
            let opened = h.meet(&e).opened();
            prop_assert_eq!(e.sentence(&opened), None);
            let met = opened.meet(&next);
            let new = next.failures().any(|t| !e.failures().any(|old| old.key == t.key));
            prop_assert_eq!(next.sentence(&met).is_some(), new);
        }

        #[test]
        fn being_told_twice_of_the_same_changes_nothing(e in elsewhere(), h in heard()) {
            prop_assert_eq!(h.meet(&e).meet(&e), h.meet(&e));
        }

        /// The mark stands beside every form of the words, and the longest form is what is read aloud.
        #[test]
        fn offline_is_drawn_at_every_width_and_read_aloud(e in elsewhere()) {
            let off = e.rows().any(|t| t.kind == Kind::Offline);
            prop_assert_eq!(e.mark().1 == Network::Offline, off);
            prop_assert_eq!(e.words().is_some_and(|w| w.longest.to_lowercase().contains("offline")), off);
        }

        /// The mark shows a failure exactly when a row is one, so never less than the sentence says.
        #[test]
        fn the_mark_shows_a_failure_when_a_row_is_one(e in elsewhere()) {
            prop_assert_eq!(e.mark().0 == Matter::Failed, e.rows().any(|t| t.kind.failed()));
        }

        /// Nothing but a new version is said beside the mark of a quiet day.
        #[test]
        fn the_mark_is_quiet_when_nothing_runs_or_failed(e in elsewhere()) {
            let quiet = e.mark() == (Matter::Nothing, Network::Online);
            prop_assert_eq!(quiet, e.rows().all(|t| t.kind == Kind::NewVersion));
        }
    }
}
