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

pub use answer::Answer;
pub use ask::Ask;
pub use reading::{Due, Effect, Held, Standing, due, latest, read, refusals, signers, waits};
pub use rule::AskRule;

use crate::stores::Kind;
use prodrome_data::event::{Actor, Hash};
use prodrome_data::fold::sole::{One, Only, Whole};
use prodrome_data::literal::codec::{Constructor, Fields, Literal as _, headed};
use prodrome_data::literal::{Datetime, ProdromeError, Signature, Table, Value, Vocabulary};
use prodrome_data::schema::Schema;
use prodrome_data::schema::headed::{Body, Constructors};
use sha2::{Digest, Sha256};
use suzatary_signatures::devices::Platform;
use suzatary_store::receipt::{RefusalEvent, Refused};

prodrome_data::word_literal!(Kind: Kind::ALL.iter().copied() => |kind| kind.name());

/// The actor the box writes every refusal and answer as.
#[must_use]
pub fn keeper() -> Actor {
    Actor::new("box").expect("a literal actor name")
}

/// What one object of the asks store says.
#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    /// The box refused the request named by the key.
    Refused(Refused<Kind>),
    /// A tab asked; the key is the ask's name.
    Asked(Ask),
    /// The box answered the ask the key names.
    Answered(Answer),
}

/// One object of the asks store.
#[derive(Debug, Clone, PartialEq)]
pub struct AskEvent {
    key: Hash,
    at: Datetime,
    actor: Actor,
    said: Said,
}

const SIGNATURES: &[Constructor] = &[
    ("AskedForget", &["ask", "at", "actor", "fact"]),
    ("AskedRetract", &["ask", "at", "actor", "node"]),
    ("AskedCancelWatch", &["ask", "at", "actor", "watch"]),
    (
        "AskedRegister",
        &["ask", "at", "actor", "platform", "token"],
    ),
    ("AskedBuild", &["ask", "at", "actor", "todo"]),
    ("AnsweredDone", &["ask", "at", "actor"]),
    ("AnsweredFound", &["ask", "at", "actor"]),
    ("AnsweredDeclined", &["ask", "at", "actor", "reason"]),
];

impl AskEvent {
    /// A tab's ask, under the name its content gives it.
    #[must_use]
    pub fn asked(ask: Ask, at: Datetime, actor: Actor) -> Self {
        Self {
            key: Self::name_of(&ask, at, &actor),
            at,
            actor,
            said: Said::Asked(ask),
        }
    }

    /// The box's answer to the ask `ask` names.
    #[must_use]
    pub fn answered(ask: Hash, answer: Answer, at: Datetime) -> Self {
        Self {
            key: ask,
            at,
            actor: keeper(),
            said: Said::Answered(answer),
        }
    }

    /// The name an ask holds: the SHA-256 of its print without a name, so two asks are one object
    /// exactly when they say the same, at the same instant, as the same actor.
    #[must_use]
    pub fn name_of(ask: &Ask, at: Datetime, actor: &Actor) -> Hash {
        let (constructor, values) = ask.body();
        let print = prodrome_data::literal::print_literal(&headed(
            vec![("at", at.to_value()), ("actor", actor.to_value())],
            constructor,
            values,
        ));
        Hash::new(hex::encode(Sha256::digest(print.as_bytes()))).expect("a SHA-256 is a name")
    }

    #[must_use]
    pub fn said(&self) -> &Said {
        &self.said
    }

    fn head(&self) -> Vec<(&'static str, Value)> {
        vec![
            ("ask", self.key.to_value()),
            ("at", self.at.to_value()),
            ("actor", self.actor.to_value()),
        ]
    }
}

impl From<RefusalEvent<Kind>> for AskEvent {
    fn from(refusal: RefusalEvent<Kind>) -> Self {
        Self {
            key: refusal.key().clone(),
            at: refusal.at(),
            actor: refusal.actor().clone(),
            said: Said::Refused(refusal.body().clone()),
        }
    }
}

/// The constructors of the asks and the answers, then the refusals', whose print is the one the
/// receipts have always had.
#[derive(Debug, Clone, Default)]
pub struct AskVocabulary;

impl Vocabulary for AskVocabulary {
    fn signature(&self, name: &str) -> Option<Signature<'_>> {
        Table(SIGNATURES)
            .find(name)
            .or_else(|| {
                Table(<Platform as prodrome_data::literal::codec::Literal>::CONSTRUCTORS).find(name)
            })
            .or_else(|| Table(Refused::<Kind>::EVENTS).find(name))
            .or_else(|| Refused::<Kind>::nested(name))
    }
}

// By hand: a refusal prints as it always has, and an ask or an answer under the head of its own.
impl Schema for AskEvent {
    type Vocabulary = AskVocabulary;
    type Key = Hash;
    type Register = Only;

    fn registers(_: &AskVocabulary) -> Vec<Only> {
        vec![Only]
    }

    type Registers<'a> = One<'a, Whole<AskEvent>>;

    fn to_value(&self) -> Value {
        let (constructor, values) = match &self.said {
            Said::Refused(refused) => {
                return RefusalEvent::of(
                    self.key.clone(),
                    self.at,
                    self.actor.clone(),
                    refused.clone(),
                )
                .to_value();
            }
            Said::Asked(ask) => ask.body(),
            Said::Answered(answer) => answer.body(),
        };
        headed(self.head(), constructor, values)
    }

    fn from_value(_: &AskVocabulary, value: &Value) -> Result<Self, ProdromeError> {
        let name = value.as_call().map_or("", |call| call.name.as_str());
        if Table(Refused::<Kind>::EVENTS).find(name).is_some() {
            return RefusalEvent::<Kind>::from_value(&Constructors::default(), value)
                .map(AskEvent::from);
        }
        let fields = Fields::among(value, "AskEvent", SIGNATURES)?;
        let said = match (Ask::of_fields(fields), Answer::of_fields(fields)) {
            (Some(ask), _) => Said::Asked(ask?),
            (None, Some(answer)) => Said::Answered(answer?),
            (None, None) => return Err(prodrome_data::literal::codec::no_arm("AskEvent", name)),
        };
        Ok(AskEvent {
            key: fields.get("ask")?,
            at: fields.get("at")?,
            actor: fields.get("actor")?,
            said,
        })
    }

    fn key(&self) -> &Hash {
        &self.key
    }

    fn at(&self) -> Datetime {
        self.at
    }

    fn actor(&self) -> &Actor {
        &self.actor
    }

    fn writes(&self) -> impl Iterator<Item = Only> {
        std::iter::once(Only)
    }
}
