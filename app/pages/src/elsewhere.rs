//! What runs or failed outside the page in view, as one value, and the four things the strip reads
//! from it: its words, its circle, its rows and its sentence.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// What a thing is about. The order of the cases is the order of urgency, and nothing else holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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

/// How the small circle is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    Quiet,
    Failed,
    Asks,
    Waits,
    Offline,
    Runs,
    New,
}

/// What a press on a row does. Each is an act or a move the app has outside the strip too.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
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
    /// unsent changes go with it, where that is known.
    LetGoWith {
        copy: String,
        drops: Option<usize>,
    },
    Reset {
        copy: String,
        drops: Option<usize>,
    },
    Reload,
    Dismiss,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Thing {
    pub(crate) kind: Kind,
    /// Names it, and no other thing, for as long as it lasts.
    pub(crate) key: String,
    pub(crate) words: String,
    /// What the person typed, where no other place shows it.
    pub(crate) typed: Vec<String>,
    pub(crate) ways: Vec<Way>,
}

/// Every thing that runs or failed elsewhere, most urgent first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Elsewhere(BTreeSet<Thing>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Circle {
    pub(crate) look: Look,
    /// Drawn as a stroke, so that a thing said before "Offline" does not hide it.
    pub(crate) offline: bool,
}

/// What the middle of the strip says, longest form first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Words {
    pub(crate) longest: String,
    pub(crate) shorter: Vec<String>,
}

impl Kind {
    /// It did not happen, and it does not mend itself.
    pub(crate) fn failed(self) -> bool {
        match self {
            Kind::Refused | Kind::Unsaved | Kind::LeftOut | Kind::CannotSign => true,
            Kind::Asks
            | Kind::NotSent
            | Kind::Offline
            | Kind::Answering
            | Kind::Connecting
            | Kind::Syncing
            | Kind::NewVersion => false,
        }
    }

    fn look(self) -> Look {
        match self {
            Kind::Refused | Kind::Unsaved | Kind::LeftOut | Kind::CannotSign => Look::Failed,
            Kind::Asks => Look::Asks,
            Kind::NotSent => Look::Waits,
            Kind::Offline => Look::Offline,
            Kind::Answering | Kind::Connecting | Kind::Syncing => Look::Runs,
            Kind::NewVersion => Look::New,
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
        let unsent = |drops: &Option<usize>| match drops {
            None => "every change not yet at the box".to_owned(),
            Some(1) => "1 unsent change".to_owned(),
            Some(n) => format!("{n} unsent changes"),
        };
        match self {
            Way::Open { .. } => "Open".to_owned(),
            Way::Later { .. } => "Later".to_owned(),
            Way::LetGo { .. } => "Let it go".to_owned(),
            Way::LetGoWith { drops, .. } => format!("Let go of it (drops {})", unsent(drops)),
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

    /// None when nothing runs and nothing failed.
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

    pub(crate) fn circle(&self) -> Circle {
        Circle {
            look: self.0.first().map_or(Look::Quiet, |t| t.kind.look()),
            offline: self.offline(),
        }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Reading {
    Unread,
    Read,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Told {
    key: String,
    reading: Reading,
}

/// The failures this device told the person of, oldest first, and which of them the person opened.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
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
        /// Words, circle and rows are quiet together, so a circle alone always means "up to date".
        #[test]
        fn the_words_the_circle_and_the_rows_are_quiet_together(e in elsewhere()) {
            let empty = e.rows().next().is_none();
            prop_assert_eq!(e.words().is_none(), empty);
            prop_assert_eq!(e.circle().look == Look::Quiet, empty);
        }

        /// A press shows first what the words and the circle spoke of.
        #[test]
        fn the_words_and_the_circle_speak_of_the_first_row(e in elsewhere()) {
            if let Some(first) = e.rows().next() {
                let same: Elsewhere = e.rows().filter(|t| t.kind == first.kind).cloned().collect();
                let spoken = same.words().map(|w| w.longest);
                let words = e.words().into_iter().flat_map(|w| std::iter::once(w.longest).chain(w.shorter));
                prop_assert!(words.into_iter().any(|w| Some(w) == spoken));
                prop_assert_eq!(e.circle().look, same.circle().look);
                prop_assert!(e.rows().all(|t| first.kind <= t.kind));
            }
        }

        /// The sentence is a row, a failure, and never less urgent than what the words speak of.
        #[test]
        fn a_sentence_is_one_of_the_rows_and_the_circle_is_failed(e in elsewhere(), h in heard()) {
            if let Some(said) = e.sentence(&h.meet(&e)) {
                prop_assert!(said.kind.failed());
                prop_assert!(e.rows().any(|t| t == said));
                prop_assert_eq!(e.circle().look, Look::Failed);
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

        #[test]
        fn offline_is_never_hidden(e in elsewhere()) {
            let off = e.rows().any(|t| t.kind == Kind::Offline);
            prop_assert_eq!(e.circle().offline, off);
            prop_assert_eq!(e.words().is_some_and(|w| w.longest.to_lowercase().contains("offline")), off);
        }
    }
}
