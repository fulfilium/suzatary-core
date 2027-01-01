//! What the tab holds of the open chain: its fold's rows and the acts the box has not taken.

use prodrome_json::FromJson;
use std::cell::OnceCell;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use suzatary_api::wire::{Priced, PricesPayload};
use suzatary_record::wire::Work;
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
    /// What the box had priced the chain at, as last heard: a kept copy's own, until the box sends
    /// newer to the page.
    #[serde(default)]
    pub(crate) pricing: Pricing,
    /// Read from `entries` and `pricing` on first use, so once for each fold the tab reads.
    #[serde(skip)]
    #[ts(skip)]
    needs: OnceCell<Needs>,
    /// Read from `entries` on first use.
    #[serde(skip)]
    #[ts(skip)]
    groups: OnceCell<Groups>,
}

impl Folded {
    /// This fold with its todos at `pricing`.
    #[must_use]
    fn priced(self, pricing: Pricing) -> Folded {
        Folded {
            pricing,
            needs: OnceCell::new(),
            ..self
        }
    }

    /// What the open todos of `chain` wait on, read from this fold once. A fold is of one chain.
    #[must_use]
    pub(crate) fn needs(&self, chain: &str) -> &Needs {
        self.needs
            .get_or_init(|| Needs::of(chain, &self.entries, self.groups(), &self.pricing.prices))
    }

    /// The open groups of this fold, read once.
    #[must_use]
    pub(crate) fn groups(&self) -> &Groups {
        self.groups.get_or_init(|| Groups::of(&self.entries))
    }

    /// What `todo` does for its goals: a reading for each side of a conflict, and none for a todo
    /// the box has not answered about.
    #[must_use]
    pub(crate) fn works(&self, todo: &str) -> &[Work] {
        self.pricing.works.get(todo).map_or(&[], Vec::as_slice)
    }

    /// The row of `todo`.
    #[must_use]
    pub(crate) fn entry(&self, todo: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.todo == todo)
    }
}

/// What the box priced a chain's open todos at, and what each does for its goals: as the box
/// sends it, as the device keeps it beside the rows, and as a fold carries it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub(crate) struct Pricing {
    /// None for a chain that declares no objectives.
    prices: Vec<Priced>,
    /// A reading for each side of a conflict.
    works: BTreeMap<String, Vec<Work>>,
}

/// The prices the box has sent this page. A page applies them to each fold that arrives, and asks
/// again when its fold moves, once the box has sent any: a chain that declares no objectives sends
/// an empty list, and is never asked again.
#[derive(Debug, Clone, Default)]
pub(crate) enum Prices {
    /// The box has not sent the prices yet, so a fold keeps those it came with.
    #[default]
    Awaited,
    Sent(Pricing),
}

impl Prices {
    /// Takes what the box sent, and answers it in the form a fold carries.
    pub(crate) fn heard(&mut self, sent: PricesPayload) -> Pricing {
        let pricing = Pricing {
            prices: sent.prices,
            works: sent
                .works
                .into_iter()
                .map(|of| (of.todo, of.works))
                .collect(),
        };
        *self = Prices::Sent(pricing.clone());
        pricing
    }

    /// `fold` with its todos at the prices the box sent.
    #[must_use]
    pub(crate) fn on(&self, fold: Folded) -> Folded {
        match self {
            Prices::Awaited => fold,
            Prices::Sent(pricing) => fold.priced(pricing.clone()),
        }
    }

    /// The effect that asks the box for the prices of `chain` again, where it has sent any.
    pub(crate) fn again<A>(&self, ask: A, chain: &str) -> Option<Effect<A>> {
        match self {
            Prices::Sent(pricing) if !pricing.prices.is_empty() => Some(Effect::Again {
                ask,
                path: Question::Prices { chain }.path(),
            }),
            Prices::Sent(_) | Prices::Awaited => None,
        }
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

/// An act the box refused for good.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
pub(crate) struct Refused {
    /// Its object's name, read by the shell's left-out line.
    pub(crate) name: String,
    /// The writing of that object the box refused: the same act given again has the same name.
    pub(crate) turn: u32,
    /// What the person did, read by the shell's left-out line.
    #[allow(dead_code)]
    pub(crate) words: String,
    /// The todo it was about.
    pub(crate) todo: String,
    /// The box's reason.
    pub(crate) why: String,
}

impl Refused {
    /// Which writing of which object was refused.
    pub(crate) fn writing(&self) -> (String, u32) {
        (self.name.clone(), self.turn)
    }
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
    /// Each unsent act whose todo and instant the tab read off its object, read by the shell's TypeScript.
    #[allow(dead_code)]
    pub(crate) acts: Vec<Own>,
    /// Each act the box refused for good, which the reading leaves out of `todos` and `acts`.
    pub(crate) refused: Vec<Refused>,
    /// How many unsent acts were made on what the box no longer holds.
    pub(crate) stranded: u32,
    /// Every unsent object a reset would drop, by name.
    pub(crate) losses: Vec<String>,
    /// How many acts wait for this device to be trusted.
    pub(crate) waiting: u32,
    /// Each todo with an act the device keeps and has not written.
    pub(crate) held: BTreeMap<String, HeldAct>,
}

/// An act Undo can still drop.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
pub(crate) struct HeldAct {
    #[ts(type = "number")]
    pub(crate) until: i64,
    /// Its row in the device's journal.
    pub(crate) row: String,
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
    /// The device keeps the decision, and no object spells it yet, or no row shows it yet.
    Kept {},
    /// Kept, and its store has no first copy on this device yet to spell it over.
    AwaitingCopy {},
    /// A store it is spelled over could not be read; the device keeps it and tries again.
    Unmade {},
    /// Its store does not take it, for `why`; the device keeps the words the person typed.
    Unwritable {
        why: String,
        typed: Vec<String>,
    },
}

/// The replica a held write is in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "HeldStore")]
pub(crate) enum Store {
    Chain {
        chain: String,
        todo: String,
    },
    /// A todo no object names yet, by its words.
    NewTodo {
        body: String,
    },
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
