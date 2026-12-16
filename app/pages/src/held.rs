//! What the tab holds of the open chain: its fold's rows and the acts the box has not taken.

use prodrome_json::FromJson;
use std::cell::OnceCell;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use suzatary_api::wire::{Priced, PricesPayload};
use suzatary_todo::wire::todo::Entry;
use ts_rs::TS;

use crate::groups::Groups;
use crate::needs::Needs;
use crate::places::Question;
use crate::runtime::Effect;
use crate::zone::Instant;

/// The rows of the fold the tab shows, at the instant they were read.
#[derive(Debug, Clone, Deserialize, FromJson, TS)]
pub(crate) struct Folded {
    pub(crate) entries: Vec<Entry>,
    pub(crate) at: String,
    /// What the box last priced the open todos at under the chain's objectives; none for a chain
    /// that declares none.
    #[serde(skip)]
    #[ts(skip)]
    prices: Vec<Priced>,
    /// Read from `entries` and `prices` on first use, so once for each fold the tab reads.
    #[serde(skip)]
    #[ts(skip)]
    needs: OnceCell<Needs>,
    /// Read from `entries` on first use.
    #[serde(skip)]
    #[ts(skip)]
    groups: OnceCell<Groups>,
}

impl Folded {
    /// This fold with the todos priced at `prices`.
    #[must_use]
    pub(crate) fn priced(self, prices: Vec<Priced>) -> Folded {
        Folded {
            prices,
            needs: OnceCell::new(),
            ..self
        }
    }

    /// What the open todos of `chain` wait on, read from this fold once. A fold is of one chain.
    #[must_use]
    pub(crate) fn needs(&self, chain: &str) -> &Needs {
        self.needs
            .get_or_init(|| Needs::of(chain, &self.entries, self.groups(), &self.prices))
    }

    /// The open groups of this fold, read once.
    #[must_use]
    pub(crate) fn groups(&self) -> &Groups {
        self.groups.get_or_init(|| Groups::of(&self.entries))
    }

    /// The row of `todo`.
    #[must_use]
    pub(crate) fn entry(&self, todo: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.todo == todo)
    }

    /// Whether `act`'s object is in its todo's stream. A reading the tab draws while it holds an act
    /// is folded from its own replica, which keeps the act's object until it drops it (a reset, or a
    /// store the box no longer serves), so a reading without it is one no later reading will hold.
    #[must_use]
    pub(crate) fn names(&self, act: &Own) -> bool {
        self.entry(&act.todo)
            .is_some_and(|e| e.stream.contains(&act.name))
    }

    /// Whether this reading believes `act`: it names it and its instant is not after the reading's.
    /// A reading holds the object of an act the box stamped ahead of this device's clock some time
    /// before it believes it.
    #[must_use]
    pub(crate) fn holds(&self, act: &Own) -> bool {
        self.names(act) && Instant::of(&self.at).is_some_and(|t| act.at <= t)
    }
}

/// The prices the box last sent for a chain's open todos. A page applies them to each fold that
/// arrives, and asks again when its fold moves, once the box has sent any: a chain that declares no
/// objectives sends none, and is never asked again.
#[derive(Debug, Clone, Default)]
pub(crate) struct Prices(Vec<Priced>);

impl Prices {
    pub(crate) fn heard(&mut self, sent: PricesPayload) {
        self.0 = sent.prices;
    }

    /// `fold` with its todos priced at these prices.
    #[must_use]
    pub(crate) fn on(&self, fold: Folded) -> Folded {
        fold.priced(self.0.clone())
    }

    /// The effect that asks the box for the prices of `chain` again, where it has sent any.
    pub(crate) fn again<A>(&self, chain: &str) -> Option<Effect<A>> {
        (!self.0.is_empty()).then(|| Effect::Again {
            path: Question::Prices { chain }.path(),
        })
    }
}

/// An act this tab wrote, as its replica holds it.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
pub(crate) struct Own {
    pub(crate) todo: String,
    /// Its object's name.
    pub(crate) name: String,
    /// Its event's instant, naive UTC.
    #[ts(type = "string")]
    pub(crate) at: Instant,
}

/// An act the box refused for good, in what the person did.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
pub(crate) struct Refused {
    /// Its object's name.
    pub(crate) name: String,
    pub(crate) words: String,
    /// The todo it was about.
    pub(crate) todo: String,
}

/// Where a todo's last act this tab holds stands, when the box has not taken it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, FromJson, TS)]
pub(crate) enum Unsent {
    Sending,
    /// Kept until this device is trusted.
    AwaitingTrust,
}

/// What this tab wrote that the box has not taken.
#[derive(Debug, Clone, Default, FromJson, TS)]
#[ts(rename = "UnsentRead")]
pub(crate) struct Unsents {
    /// Each todo an unsent act names, and where its acts stand.
    pub(crate) todos: BTreeMap<String, Unsent>,
    /// Each unsent act whose todo and instant the tab read off its object.
    pub(crate) acts: Vec<Own>,
    /// Each act the box refused for good, which the reading leaves out: read by the shell's left-out line, not by a page.
    #[allow(dead_code)]
    pub(crate) refused: Vec<Refused>,
    /// How many unsent acts were written in a store the box no longer serves.
    pub(crate) stranded: u32,
    /// Every unsent object a reset would drop, by name.
    pub(crate) losses: Vec<String>,
    /// How many acts wait for this device to be trusted.
    pub(crate) waiting: u32,
}

/// Where a write the box has not settled stands, as the store's replica prints it (`Standing` of
/// `suzatary_store::replica::writes`), or a decision this device keeps and no object spells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "HeldStanding")]
pub(crate) enum Standing {
    Sending,
    AwaitingTrust,
    /// In the box's words.
    Refused {
        why: String,
    },
    /// The device keeps the decision, and no object spells it yet.
    Kept {},
    /// The device could not write it as an object; it keeps it and tries again.
    Unmade {},
}

/// The replica a held write is in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "HeldStore")]
pub(crate) enum Store {
    Chain { todo: String },
    Inbox,
    Lines,
    Asks,
    Topics,
    TopicAliases,
}

/// A write this device holds that the box has not taken or has refused, from any replica.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "Held")]
pub(crate) struct Held {
    pub(crate) store: Store,
    /// Its object's name.
    pub(crate) name: String,
    pub(crate) standing: Standing,
}
