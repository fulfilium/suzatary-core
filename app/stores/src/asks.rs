//! The asks store's schema: what a tab asks of the box and how the box answered, and the box's
//! refusal of an object a tab posted, by the object's name and store. Every device of the owner
//! pulls it; a refused object leaves each reading of that store with everything resting on it.
//!
//! An ask is named by what it says, when and by whom, so asking again at the same instant is the
//! same object. The box answers it once, by an object resting on the ask, so two answers beside
//! each other are a conflict shown whole.

mod answer;
mod ask;
mod reading;
mod rule;
mod secret_handle;

pub use answer::Answer;
pub use ask::Ask;
pub use reading::{Due, Effect, Held, Standing, due, latest, read, refusals, signers, waits};
pub use rule::AskRule;
pub use secret_handle::SecretHandle;

use crate::stores::Kind;
use prodrome_data::event::{Actor, Hash};
use prodrome_data::fold::sole::{One, Only, Whole};
use prodrome_data::literal::codec::{Literal, Sum as _, headed};
use prodrome_data::literal::{Datetime, ProdromeError, Signature, Table, Value, Vocabulary};
use prodrome_data::schema::Schema;
use prodrome_data::schema::headed::{Body, Constructors, Stored};
use sha2::{Digest, Sha256};
use suzatary_signatures::devices::Platform;
use suzatary_store::receipt::{RefusalEvent, Refused};

prodrome_data::word_literal!(Kind: Kind::ALL.iter().copied() => |kind| kind.name());

/// The actor the box writes every refusal and answer as.
#[must_use]
pub fn keeper() -> Actor {
    Actor::new("box").expect("a literal actor name")
}

/// What a tab asked or the box answered.
#[derive(Debug, Clone, PartialEq, Literal)]
#[literal(crate = prodrome_data)]
pub enum Said {
    Asked(Ask),
    Answered(Answer),
}

/// An ask or an answer under the head of its own: the key is the ask's name.
#[derive(Debug, Clone, PartialEq, Literal)]
#[literal(crate = prodrome_data)]
pub struct Entry {
    #[literal(rename = "ask")]
    key: Hash,
    at: Datetime,
    actor: Actor,
    #[literal(sum)]
    said: Said,
}

/// One object of the asks store: a tab's ask or the box's answer, or the box's refusal of a
/// request, which prints as the receipts have always printed it.
#[derive(Debug, Clone, PartialEq)]
pub enum AskEvent {
    Entry(Entry),
    /// The box refused the request named by the key.
    Refusal(RefusalEvent<Kind>),
}

impl Entry {
    #[must_use]
    pub fn said(&self) -> &Said {
        &self.said
    }
}

impl AskEvent {
    /// A tab's ask, under the name its content gives it.
    #[must_use]
    pub fn asked(ask: Ask, at: Datetime, actor: Actor) -> Self {
        Self::Entry(Entry {
            key: Self::name_of(&ask, at, &actor),
            at,
            actor,
            said: Said::Asked(ask),
        })
    }

    /// The box's answer to the ask `ask` names.
    #[must_use]
    pub fn answered(ask: Hash, answer: Answer, at: Datetime) -> Self {
        Self::Entry(Entry {
            key: ask,
            at,
            actor: keeper(),
            said: Said::Answered(answer),
        })
    }

    /// The name an ask holds: the SHA-256 of its print without a name, so two asks are one object
    /// exactly when they say the same, at the same instant, as the same actor.
    #[must_use]
    pub fn name_of(ask: &Ask, at: Datetime, actor: &Actor) -> Hash {
        let (constructor, values) = ask.arm();
        let print = prodrome_data::literal::print_literal(&headed(
            vec![("at", at.to_value()), ("actor", actor.to_value())],
            constructor,
            values,
        ));
        Hash::of_digest(Sha256::digest(print.as_bytes()).into())
    }
}

impl From<RefusalEvent<Kind>> for AskEvent {
    fn from(refusal: RefusalEvent<Kind>) -> Self {
        Self::Refusal(refusal)
    }
}

/// The constructors of the asks and the answers, then the refusals', whose print is the one the
/// receipts have always had.
#[derive(Debug, Clone, Default)]
pub struct AskVocabulary;

impl Vocabulary for AskVocabulary {
    fn signature(&self, name: &str) -> Option<Signature<'_>> {
        Table(Entry::CONSTRUCTORS)
            .find(name)
            .or_else(|| Table(Platform::CONSTRUCTORS).find(name))
            .or_else(|| Table(Refused::<Kind>::EVENTS).find(name))
            .or_else(|| Refused::<Kind>::nested(name))
    }
}

// By hand: a refusal prints as it always has, and the entries as their record does.
impl Schema for AskEvent {
    type Vocabulary = AskVocabulary;
    type Key = Hash;
    type Register = Only;

    fn registers(_: &AskVocabulary) -> Vec<Only> {
        vec![Only]
    }

    type Registers<'a> = One<'a, Whole<AskEvent>>;

    fn to_value(&self) -> Value {
        match self {
            AskEvent::Entry(entry) => entry.to_value(),
            AskEvent::Refusal(refusal) => refusal.to_value(),
        }
    }

    fn from_value(_: &AskVocabulary, value: Value) -> Result<Self, ProdromeError> {
        let name = value
            .as_call()
            .map_or("", |call| call.name.as_str())
            .to_owned();
        if Table(Refused::<Kind>::EVENTS).find(&name).is_some() {
            RefusalEvent::<Kind>::from_value(&Constructors::default(), value).map(AskEvent::from)
        } else {
            Entry::from_value(value).map(AskEvent::Entry)
        }
    }

    fn key(&self) -> &Hash {
        match self {
            AskEvent::Entry(entry) => &entry.key,
            AskEvent::Refusal(refusal) => refusal.key(),
        }
    }

    fn at(&self) -> Datetime {
        match self {
            AskEvent::Entry(entry) => entry.at,
            AskEvent::Refusal(refusal) => refusal.at(),
        }
    }

    fn actor(&self) -> &Actor {
        match self {
            AskEvent::Entry(entry) => &entry.actor,
            AskEvent::Refusal(refusal) => refusal.actor(),
        }
    }

    fn writes(&self) -> impl Iterator<Item = Only> {
        std::iter::once(Only)
    }
}
