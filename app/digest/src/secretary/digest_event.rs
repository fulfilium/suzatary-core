//! The digest's schema: what was said of one node of the conversations' summary tree, keyed by
//! the node's content name.
//!
//! Every call to a model is an `Asked`, appended BEFORE the call is made, so no failure can
//! leave a call uncounted. Two summaries no later write descends from are a conflict, never
//! settled by time.

use prodrome_data::event::{Actor, Hash};
use prodrome_data::literal::{Datetime, ProdromeError, Value};

use prodrome_data::fold::sole::{One, Only, Whole};
use prodrome_data::literal::codec::{Constructor, Fields, Literal as _};
use prodrome_data::schema::headed::{Body, Constructors, Event};

use crate::model_name::ModelName;
use crate::secretary::compact_ask::{Asking, Beside};
use crate::secretary::digest_line::{Line, NODE_BYTES};
use suzatary_base::rule_version::Under;
use suzatary_conversations::secretary::taint::Taint;
use suzatary_memory::secretary::salted_text::{Text, TextName};
use suzatary_signatures::signatures::Tap;

pub type DigestEvent = Event<Said>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Summarized {
        /// The name of its words in the digest's text store.
        text: TextName,
        /// What it was written from, in the log's order: each child's line, or the summary of
        /// it that was read.
        over: Vec<Hash>,
        model: ModelName,
        /// Its words' length in bytes, at most `NODE_BYTES`.
        bytes: u32,
        /// The node's taint when it was written: the join of the lines it spans.
        taint: Taint,
        asked: Under<Asking>,
    },
    /// No answer of an attempt was a line of at most `limit` bytes; keyed by both, so another
    /// model, or a larger `NODE_BYTES`, is owed the node again.
    Unfit {
        model: ModelName,
        /// The most bytes a line could hold when it was asked: `NODE_BYTES` then.
        limit: u32,
        /// The shortest answer's length in bytes, once its spaces were joined.
        shortest: u32,
    },
    /// A call to the model about this node, of `sent` bytes, recorded before it was made.
    Asked {
        /// The bytes sent: the whole system prompt and question.
        sent: u64,
    },
    /// The node's summary is wrong: it reads as having none.
    Retracted,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotADigestEvent {
    #[error("a summary is written from at least one line or summary")]
    FromNothing,
    #[error("a summary's length is 1 to {NODE_BYTES} bytes, got {0}")]
    Length(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    pub over: Vec<Hash>,
    pub model: ModelName,
    pub taint: Taint,
    /// What the node's class is asked beside, whose current asking it is written under.
    pub beside: Beside,
}

/// Node `node` summarized by `actor` as `text`, under the current asking; the name and length
/// are the text's own.
///
/// # Errors
/// [`NotADigestEvent::FromNothing`] for an attempt over nothing.
pub fn summarized(
    node: Hash,
    at: Datetime,
    actor: Actor,
    text: &Text<Line>,
    attempt: Attempt,
) -> Result<DigestEvent, NotADigestEvent> {
    let bytes = u32::try_from(text.words().as_str().len())
        .map_err(|_| NotADigestEvent::Length(u32::MAX))?;
    let Attempt {
        over,
        model,
        taint,
        beside,
    } = attempt;
    Event::new(
        node,
        at,
        actor,
        Said::Summarized {
            text: text.name(),
            over,
            model,
            bytes,
            taint,
            asked: Under::current(beside),
        },
    )
}

/// Node `node` left unsummarized by `actor`'s attempt with `model`, whose shortest answer was
/// `shortest` bytes.
pub fn unfit(
    node: Hash,
    at: Datetime,
    actor: Actor,
    model: ModelName,
    shortest: u32,
) -> Result<DigestEvent, NotADigestEvent> {
    let limit = u32::try_from(NODE_BYTES).unwrap_or(u32::MAX);
    Event::new(
        node,
        at,
        actor,
        Said::Unfit {
            model,
            limit,
            shortest,
        },
    )
}

/// A call of `sent` bytes about `node` that `actor` is about to make.
pub fn asked(
    node: Hash,
    at: Datetime,
    actor: Actor,
    sent: u64,
) -> Result<DigestEvent, NotADigestEvent> {
    Event::new(node, at, actor, Said::Asked { sent })
}

/// The actor is the gate's mapping of the peer who tapped, never an argument.
pub fn retracted(node: Hash, at: Datetime, tap: &Tap) -> Result<DigestEvent, NotADigestEvent> {
    Event::new(node, at, tap.who().clone(), Said::Retracted)
}

impl Said {
    #[must_use]
    pub fn sent(&self) -> Option<u64> {
        match self {
            Said::Asked { sent } => Some(*sent),
            Said::Summarized { .. } | Said::Unfit { .. } | Said::Retracted => None,
        }
    }
}

/// `Summarized(node, at, actor, text, over, model, bytes, taint)`: a summary that names no asking.
const SUMMARIZED: Constructor = (
    "Summarized",
    &[
        "node", "at", "actor", "text", "over", "model", "bytes", "taint",
    ],
);
/// `SummarizedUnder(node, at, actor, text, over, model, bytes, taint, asked)`.
const SUMMARIZED_UNDER: Constructor = (
    "SummarizedUnder",
    &[
        "node", "at", "actor", "text", "over", "model", "bytes", "taint", "asked",
    ],
);
/// `Unfit(node, at, actor, model, limit, shortest)`.
const UNFIT: Constructor = (
    "Unfit",
    &["node", "at", "actor", "model", "limit", "shortest"],
);
/// `Asked(node, at, actor, sent)`.
const ASKED: Constructor = ("Asked", &["node", "at", "actor", "sent"]);
/// `Retracted(node, at, actor)`.
const RETRACTED: Constructor = ("Retracted", &["node", "at", "actor"]);
const SIGNATURES: &[Constructor] = &[SUMMARIZED, SUMMARIZED_UNDER, UNFIT, ASKED, RETRACTED];

/// The digest's whitelist: its constructors and nothing else, since no event nests a term.
pub type DigestVocabulary = Constructors<Said>;

impl Body for Said {
    const NAME: &'static str = "Said";
    type Key = Hash;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<DigestEvent>>;
    type Refusal = NotADigestEvent;

    const EVENTS: &'static [Constructor] = SIGNATURES;

    /// A call writes no register: it is counted, and never a node's reading.
    fn writes(&self) -> impl Iterator<Item = Only> {
        (!matches!(self, Said::Asked { .. }))
            .then_some(Only)
            .into_iter()
    }

    /// A retraction is about standing; an attempt binds whoever wrote it.
    fn asks(&self) -> bool {
        matches!(self, Said::Retracted)
    }

    fn admits(_: &Hash, said: &Said) -> Result<(), NotADigestEvent> {
        match said {
            Said::Summarized { over, .. } if over.is_empty() => Err(NotADigestEvent::FromNothing),
            Said::Summarized { bytes, .. }
                if !(1..=NODE_BYTES).contains(&usize::try_from(*bytes).unwrap_or(usize::MAX)) =>
            {
                Err(NotADigestEvent::Length(*bytes))
            }
            Said::Summarized { .. } | Said::Unfit { .. } | Said::Asked { .. } | Said::Retracted => {
                Ok(())
            }
        }
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        match self {
            Said::Summarized {
                text,
                over,
                model,
                bytes,
                taint,
                asked,
            } => {
                let mut values = vec![
                    text.to_value(),
                    over.to_value(),
                    model.to_value(),
                    bytes.to_value(),
                    taint.to_value(),
                ];
                match asked {
                    Under::Version(version) => {
                        values.push(version.to_value());
                        (SUMMARIZED_UNDER, values)
                    }
                    Under::Unversioned => (SUMMARIZED, values),
                }
            }
            Said::Unfit {
                model,
                limit,
                shortest,
            } => (
                UNFIT,
                vec![model.to_value(), limit.to_value(), shortest.to_value()],
            ),
            Said::Asked { sent } => (ASKED, vec![sent.to_value()]),
            Said::Retracted => (RETRACTED, Vec::new()),
        }
    }

    fn parse(fields: &mut Fields) -> Result<DigestEvent, ProdromeError> {
        let name = fields.name().to_owned();
        let said = match name.as_str() {
            "Summarized" | "SummarizedUnder" => Said::Summarized {
                text: fields.get("text")?,
                over: fields.get("over")?,
                model: fields.get("model")?,
                bytes: fields.get("bytes")?,
                taint: fields.get("taint")?,
                asked: if name == "SummarizedUnder" {
                    Under::Version(fields.get("asked")?)
                } else {
                    Under::Unversioned
                },
            },
            "Unfit" => Said::Unfit {
                model: fields.get("model")?,
                limit: fields.get("limit")?,
                shortest: fields.get("shortest")?,
            },
            "Asked" => Said::Asked {
                sent: fields.get("sent")?,
            },
            "Retracted" => Said::Retracted,
            other => {
                return Err(prodrome_data::literal::codec::no_arm(Self::NAME, other));
            }
        };
        Event::new(
            fields.get("node")?,
            fields.get("at")?,
            fields.get("actor")?,
            said,
        )
        .map_err(|failed| ProdromeError::invalid(failed.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::{canonical, parse_event};
    use prodrome_data::schema::Schema as _;
    use proptest::prelude::*;

    use super::*;

    fn at() -> Datetime {
        Datetime::new(2026, 10, 6, 9, 0, 0, 0).expect("an instant")
    }

    fn name(n: u8) -> Hash {
        Hash::new(format!("{n:064x}")).expect("a name")
    }

    fn model() -> ModelName {
        ModelName::parse("a-model").expect("a model")
    }

    fn attempt(over: Vec<Hash>, taint: Taint) -> Attempt {
        Attempt {
            over,
            model: model(),
            taint,
            beside: Beside::CleanWords,
        }
    }

    #[test]
    fn no_constructor_is_a_term_or_an_envelope() {
        suzatary_base::own::assert_own(SIGNATURES);
    }

    proptest! {
        /// Every event prints and parses back as itself, and its print never holds its words.
        #[test]
        fn every_event_prints_and_parses_back(
            words in "[A-Z]{3}[A-Z ]{8,60}[A-Z]", salt in proptest::array::uniform16(any::<u8>()),
            node in any::<u8>(), over in proptest::collection::vec(any::<u8>(), 1..16),
            tainted in any::<bool>(), sent in any::<u64>(), shortest in any::<u32>(),
        ) {
            let text = Text::new(Line::new(&words).expect("a line"), salt);
            let ada = Actor::new("ada").expect("an actor");
            let over = over.into_iter().map(name).collect();
            let taint = if tainted { Taint::Tainted } else { Taint::Clean };
            let summarized = summarized(
                name(node), at(), ada.clone(), &text, attempt(over, taint),
            )
            .expect("an event");
            let mut said = summarized.body().clone();
            if let Said::Summarized { asked, .. } = &mut said {
                *asked = Under::Unversioned;
            }
            let unversioned = DigestEvent::new(name(node), at(), ada.clone(), said).expect("a summary");
            prop_assert!(canonical(&unversioned).starts_with("Summarized("));
            prop_assert!(canonical(&summarized).starts_with("SummarizedUnder("));
            for event in [
                summarized,
                unversioned,
                unfit(name(node), at(), ada.clone(), model(), shortest).expect("an attempt"),
                asked(name(node), at(), ada.clone(), sent).expect("a call"),
                DigestEvent::new(name(node), at(), ada, Said::Retracted).expect("a retraction"),
            ] {
                let print = canonical(&event);
                prop_assert!(!print.contains(words.trim()), "{print}");
                prop_assert_eq!(parse_event::<DigestEvent>(&DigestVocabulary::default(), &print), Ok(event));
            }
        }
    }

    #[test]
    fn every_count_round_trips_at_its_widest() {
        let ada = Actor::new("ada").expect("an actor");
        let unfit = DigestEvent::new(
            name(1),
            at(),
            ada.clone(),
            Said::Unfit {
                model: model(),
                limit: u32::MAX,
                shortest: u32::MAX,
            },
        )
        .expect("an attempt");
        let asked = asked(name(1), at(), ada, u64::MAX).expect("a call");
        for event in [asked, unfit] {
            let print = canonical(&event);
            assert_eq!(
                parse_event::<DigestEvent>(&DigestVocabulary::default(), &print),
                Ok(event),
                "{print}"
            );
        }
    }

    #[test]
    fn a_summary_is_written_from_something_and_fits_a_node() {
        let text = Text::new(Line::new("a line").expect("a line"), [0; 16]);
        let ada = Actor::new("ada").expect("an actor");
        assert_eq!(
            summarized(
                name(1),
                at(),
                ada.clone(),
                &text,
                attempt(Vec::new(), Taint::Clean)
            ),
            Err(NotADigestEvent::FromNothing)
        );
        let event = summarized(
            name(1),
            at(),
            ada,
            &text,
            attempt(vec![name(2)], Taint::Clean),
        )
        .expect("ok");
        let long = canonical(&event).replace("bytes=6", &format!("bytes={}", NODE_BYTES + 1));
        assert!(parse_event::<DigestEvent>(&DigestVocabulary::default(), &long).is_err());
    }

    #[test]
    fn a_call_writes_no_register() {
        let ada = Actor::new("ada").expect("an actor");
        let call = asked(name(1), at(), ada.clone(), 9).expect("a call");
        assert_eq!(call.writes().count(), 0);
        assert_eq!(call.body().sent(), Some(9));
        let unfit = unfit(name(1), at(), ada, model(), 9).expect("an attempt");
        assert_eq!(unfit.writes().count(), 1);
    }
}
