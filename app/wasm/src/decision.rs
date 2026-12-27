//! What a person decided on this device, as the journal keeps it. A decision reads no store when it
//! is made; the store it is for spells its events when it settles. A typed value is sealed to the card's key when the
//! decision is made, so the journal never holds it.

use prodrome_data::event::{Actor, canonical};
use prodrome_data::sign::Signature;
use std::collections::BTreeMap;
use suzatary_api::wire::{Revision, TodoWrite};
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::sealed_value::CardPublic;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_store::replica::journal::{self, Hold, Seen, Tried, reading};
use suzatary_stores::asks::{AskEvent, read, waits};
use suzatary_topics::wire::topics::{CardStanding, TopicWrite};
use wasm_bindgen::prelude::*;

use crate::asks::{Asks, Spelled, ask_from};
use crate::instant;
use crate::seal::{AskedLine, Drawn, How};
use crate::signatures::{enrolment, key_of};
use crate::spelled::Setting;
use crate::topics::{owner_of, write_of};
use crate::{Proposals, Todos};
use crate::{json, parsed, refused};

/// A decision as the journal keeps its print. `at` is the caller's claim and nothing clamps it.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Decision {
    pub(crate) at: String,
    pub(crate) actor: String,
    #[serde(flatten)]
    pub(crate) chose: Chose,
}

/// What the person chose. An answer and an ask are one event whatever their store holds; the others
/// are spelled over the store they write to, each time that store settles.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub(crate) enum Chose {
    Answer {
        proposal: String,
        answer: TapAnswer,
    },
    Ask {
        ask: Spelled,
    },
    Write {
        to: Setting,
        write: TodoWrite,
    },
    Topic {
        write: TopicWrite,
    },
    /// The device card `proposal` answered by vouching for `key`, which asks to write as
    /// `writes_as`. The registration signed is the first chain's, so it is read when the row
    /// settles.
    Vouch {
        proposal: String,
        note: String,
        writes_as: String,
        key: String,
    },
    /// Its lines are sealed over the conversation, each time under keys drawn anew.
    Line {
        line: AskedLine,
    },
}

/// What a page says of a card's answer: a typed value is named with the key it is sealed to.
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Taking {
    Typed(Typed),
    Plain(TapAnswer),
}

#[derive(serde::Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
enum Typed {
    Value {
        note: String,
        to: String,
        value: String,
    },
}

impl Decision {
    /// The event of an answer or an ask as an object of its store.
    fn event(&self) -> Result<String, JsError> {
        match &self.chose {
            Chose::Answer { proposal, answer } => self.tapped(proposal, answer.clone()),
            Chose::Ask { ask } => Ok(canonical(&AskEvent::asked(
                ask_from(ask.clone())?,
                instant(&self.at)?,
                actor_of(&self.actor)?,
            ))),
            Chose::Write { .. }
            | Chose::Topic { .. }
            | Chose::Vouch { .. }
            | Chose::Line { .. } => Err(refused("this decision is spelled over its store")),
        }
    }

    fn tapped(&self, proposal: &str, answer: TapAnswer) -> Result<String, JsError> {
        Ok(canonical(&InboxEvent {
            proposal: card_of(proposal)?,
            at: instant(&self.at)?,
            actor: actor_of(&self.actor)?,
            said: Said::Tapped(answer),
        }))
    }

    /// Printed once all that no store has a say in is known to read.
    fn printed(self) -> Result<String, JsError> {
        instant(&self.at)?;
        actor_of(&self.actor)?;
        match &self.chose {
            Chose::Answer { .. } | Chose::Ask { .. } => {
                self.event()?;
            }
            Chose::Write { .. } | Chose::Line { .. } => {}
            Chose::Topic { write } => {
                owner_of(&self.actor)?;
                write_of(write)?;
            }
            Chose::Vouch {
                proposal,
                writes_as,
                key,
                ..
            } => {
                card_of(proposal)?;
                enrolment(writes_as, key)?;
            }
        }
        json(&self)
    }
}

fn card_of(proposal: &str) -> Result<ProposalId, JsError> {
    ProposalId::new(proposal).map_err(|e| refused(format!("proposal: {e}")))
}

fn actor_of(actor: &str) -> Result<Actor, JsError> {
    Actor::new(actor).map_err(|e| refused(format!("actor: {e}")))
}

/// The decision of answering the card `proposal` with `tap`, as its print. A typed value is sealed
/// to the card's key with the 32 bytes `entropy` holds.
#[wasm_bindgen]
pub fn decide_answer(
    proposal: &str,
    at: &str,
    actor: &str,
    tap: &str,
    entropy: &[u8],
) -> Result<String, JsError> {
    let answer = match parsed("a tap", tap)? {
        Taking::Plain(answer) => answer,
        Taking::Typed(Typed::Value { note, to, value }) => {
            let card = card_of(proposal)?;
            let to = CardPublic::parse(&to).map_err(|e| refused(e.to_string()))?;
            let drawn = Drawn(std::sync::Mutex::new(entropy.to_vec()));
            let sealed = to
                .seal(
                    &card,
                    &suzatary_base::capability::Secret::new(&value),
                    &drawn,
                )
                .map_err(refused)?;
            TapAnswer::Value { note, sealed }
        }
    };
    Decision {
        at: at.to_owned(),
        actor: actor.to_owned(),
        chose: Chose::Answer {
            proposal: proposal.to_owned(),
            answer,
        },
    }
    .printed()
}

/// The decision of `chosen`, JSON of [`Chose`], as its print. It asks no store anything.
#[wasm_bindgen]
pub fn decide(chosen: &str, at: &str, actor: &str) -> Result<String, JsError> {
    Decision {
        at: at.to_owned(),
        actor: actor.to_owned(),
        chose: parsed("a decision", chosen)?,
    }
    .printed()
}

/// The event `decision` (an answer or an ask) is as an object.
#[wasm_bindgen]
pub fn decision_event(decision: &str) -> Result<String, JsError> {
    parsed::<Decision>("a decision", decision)?.event()
}

/// What `decision` is about: two decisions about one subject are first spelled in the order they
/// were kept.
#[wasm_bindgen]
pub fn decision_subject(decision: &str) -> Result<String, JsError> {
    match parsed::<Decision>("a decision", decision)?.chose {
        Chose::Answer { proposal, .. } | Chose::Vouch { proposal, .. } => json(&proposal),
        Chose::Ask { ask } => json(&ask),
        Chose::Topic { write } => match write {
            TopicWrite::Add { target, .. } | TopicWrite::Remove { target, .. } => json(&target),
            TopicWrite::Rename { from, .. } => json(&from),
        },
        Chose::Line { line } => match line {
            AskedLine::Rename { conversation, .. }
            | AskedLine::Say { conversation, .. }
            | AskedLine::Stop { conversation }
            | AskedLine::Erase { conversation, .. }
            | AskedLine::Again { conversation, .. } => json(&conversation),
            AskedLine::Open { .. } | AskedLine::SetUp { .. } => json(&line),
        },
        Chose::Write { write, .. } => match write {
            TodoWrite::Add { todo } => match &todo.id {
                Some(id) => json(id),
                None => json(&todo),
            },
            TodoWrite::Update { update } => json(&update.todo),
            TodoWrite::Edit { edited } => json(&edited.todo),
            TodoWrite::Level { level } => json(&level.situation),
            TodoWrite::Lifecycle { todo, .. } | TodoWrite::Revise { todo, .. } => json(&todo),
        },
    }
}

/// What a decision is about, as the mark names it.
#[derive(Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[serde(tag = "type")]
pub(crate) enum About {
    Todo {
        todo: String,
    },
    NewTodo {
        body: String,
    },
    /// The store alone says what kind of thing it is.
    Store,
}

/// A decision in the words of the person who made it.
#[derive(Debug, PartialEq, serde::Serialize, ts_rs::TS)]
pub(crate) struct Worded {
    about: About,
    /// Every text the person typed, none empty.
    typed: Vec<String>,
}

impl Worded {
    fn of(chose: Chose) -> Worded {
        let todo = |todo: String, typed: Vec<Option<String>>| (About::Todo { todo }, typed);
        let (about, typed) = match chose {
            Chose::Answer { answer, .. } => (
                About::Store,
                match answer {
                    TapAnswer::Perform { note, .. }
                    | TapAnswer::Value { note, .. }
                    | TapAnswer::Endorse { note, .. } => vec![Some(note)],
                    TapAnswer::Dismiss { reason } | TapAnswer::Drop { reason } => {
                        vec![Some(reason)]
                    }
                    TapAnswer::Check | TapAnswer::Fix => Vec::new(),
                },
            ),
            Chose::Vouch { note, .. } => (About::Store, vec![Some(note)]),
            Chose::Ask { .. } => (About::Store, Vec::new()),
            Chose::Topic { write } => (
                About::Store,
                match write {
                    TopicWrite::Add { topic, .. } | TopicWrite::Remove { topic, .. } => {
                        vec![Some(topic)]
                    }
                    TopicWrite::Rename { to, .. } => vec![Some(to)],
                },
            ),
            Chose::Line { line } => (
                About::Store,
                match line {
                    AskedLine::Rename { title, .. }
                    | AskedLine::Open { title }
                    | AskedLine::SetUp { title, .. } => vec![Some(title)],
                    AskedLine::Say { text, .. } => vec![Some(text)],
                    AskedLine::Again {
                        how: How::Edit { say, .. },
                        ..
                    } => vec![Some(say.text)],
                    AskedLine::Again {
                        how: How::Regenerate,
                        ..
                    }
                    | AskedLine::Stop { .. }
                    | AskedLine::Erase { .. } => Vec::new(),
                },
            ),
            Chose::Write { write, .. } => match write {
                TodoWrite::Add { todo } => {
                    let fields = todo.fields;
                    (
                        About::NewTodo {
                            body: fields.body.clone(),
                        },
                        vec![
                            Some(fields.body),
                            Some(fields.detail),
                            Some(fields.rationale),
                            Some(fields.waiting_on),
                        ],
                    )
                }
                TodoWrite::Update { update } => {
                    let patch = update.patch;
                    todo(
                        update.todo,
                        vec![
                            patch.body.set().cloned(),
                            patch.detail.set().cloned(),
                            patch.detail_append.set().cloned(),
                            patch.rationale.set().cloned(),
                            patch.waiting_on.set().cloned(),
                            Some(update.note),
                        ],
                    )
                }
                TodoWrite::Edit { edited } => todo(
                    edited.todo,
                    vec![edited.body, edited.detail, edited.waiting_on],
                ),
                TodoWrite::Level { level } => todo(level.situation, vec![Some(level.why)]),
                TodoWrite::Lifecycle { todo: id, note, .. } => todo(id, vec![Some(note)]),
                TodoWrite::Revise { todo: id, how } => todo(
                    id,
                    match how {
                        Revision::Confirm { note } => vec![Some(note)],
                        Revision::Undo | Revision::Redo => Vec::new(),
                    },
                ),
            },
        };
        Worded {
            about,
            typed: typed
                .into_iter()
                .flatten()
                .filter(|text| !text.trim().is_empty())
                .collect(),
        }
    }
}

/// What `decision` is about and the words typed for it ([`Worded`], as JSON).
#[wasm_bindgen]
pub fn decision_worded(decision: &str) -> Result<String, JsError> {
    json(&Worded::of(
        parsed::<Decision>("a decision", decision)?.chose,
    ))
}

/// The event of the vouch `decision`, with `signature` by the trusted `key` of the name
/// [`Todos::vouching`] gave.
#[wasm_bindgen]
pub fn vouched(decision: &str, key: &str, signature: &str) -> Result<String, JsError> {
    let decision: Decision = parsed("a decision", decision)?;
    let Chose::Vouch { proposal, note, .. } = &decision.chose else {
        return Err(refused("this decision vouches for no device"));
    };
    let answer = TapAnswer::Endorse {
        note: note.clone(),
        key: key_of(key)?,
        signature: Signature::new(signature).map_err(|e| refused(format!("signature: {e}")))?,
    };
    decision.tapped(proposal, answer)
}

#[wasm_bindgen]
impl Todos {
    /// The name of the registration the vouch `decision` is for, in these objects' first prodrome:
    /// what a trusted device signs.
    pub fn vouching(&self, decision: &str) -> Result<String, JsError> {
        let Decision {
            chose: Chose::Vouch { writes_as, key, .. },
            ..
        } = parsed("a decision", decision)?
        else {
            return Err(refused("this decision vouches for no device"));
        };
        self.key_added(&writes_as, &key)
    }
}

/// Where a decision stands and what its store's next settling does with it, from the row's
/// `tried`, its `hold` and what the store says of each of its objects (`[Seen]`), all as JSON, and the clock `now`; `why` of a failed try passes through.
#[wasm_bindgen]
pub fn decision_reading(tried: &str, seen: &str, hold: &str, now: f64) -> Result<String, JsError> {
    let tried: Tried<serde_json::Value> = parsed("tried", tried)?;
    let seen: Vec<Seen> = parsed("seen", seen)?;
    let hold: Hold = parsed("hold", hold)?;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a clock in milliseconds, far inside i64"
    )]
    let now = now.round() as i64;
    json(&reading(&tried, &seen, hold, now))
}

#[wasm_bindgen]
impl Asks {
    /// Whether the latest asking of the ask `decision` makes still waits for the box's answer, so
    /// asking again is no new ask and the box already holds what the decision says.
    pub fn waits_for(&self, decision: &str) -> Result<bool, JsError> {
        let Chose::Ask { ask } = parsed::<Decision>("a decision", decision)?.chose else {
            return Err(refused("this decision asks for nothing"));
        };
        let ask = ask_from(ask)?;
        let reading = self.0.reading()?.read().map_err(refused)?;
        Ok(waits(&read(reading.nodes), &ask))
    }
}

#[wasm_bindgen]
impl Proposals {
    /// Whether the card `decision` answers no longer asks, or is gone. Throws where the inbox does not read.
    pub fn card_ended(&self, decision: &str) -> Result<bool, JsError> {
        let (Chose::Answer { proposal, .. } | Chose::Vouch { proposal, .. }) =
            parsed::<Decision>("a decision", decision)?.chose
        else {
            return Err(refused("this decision answers no card"));
        };
        let id = card_of(&proposal)?;
        Ok(self.fold()?.get(&id).is_none_or(|object| {
            !suzatary_topics::secretary::readings::state(&object.reading)
                .0
                .asks()
        }))
    }
}

/// Why a decision could not be made into an object, as the page's journal keeps it. A store that does
/// not read is a delay; a decision the core will not spell is a loss. A page's mark says why of
/// a loss alone: the words of a delay name objects by hash and stay in the device's report.
#[derive(serde::Deserialize)]
#[serde(tag = "type")]
pub(crate) enum Why {
    Unreadable {},
    Spelling {},
}

/// A journal's standing of a decision as a card says it: a delay reads as a decision kept.
pub(crate) fn card_standing(standing: journal::Standing<Why>) -> CardStanding {
    match standing {
        journal::Standing::Kept
        | journal::Standing::Unmade {
            why: Why::Unreadable {},
            ..
        } => CardStanding::Kept {},
        journal::Standing::Unmade {
            why: Why::Spelling {},
            ..
        } => CardStanding::Unmade {},
        journal::Standing::Held { until } => CardStanding::Held { until },
        journal::Standing::Sending => CardStanding::Sending {},
        journal::Standing::AwaitingTrust => CardStanding::AwaitingTrust {},
        journal::Standing::Refused { why } => CardStanding::Refused { why },
        journal::Standing::Taken => CardStanding::Taken {},
    }
}

/// The standings of the cards this device holds a decision on, `{proposal: Standing}`, as the
/// journal's page reads them.
pub(crate) fn card_standings(
    own: BTreeMap<String, journal::Standing<Why>>,
) -> BTreeMap<String, CardStanding> {
    own.into_iter()
        .map(|(proposal, standing)| (proposal, card_standing(standing)))
        .collect()
}

#[cfg(test)]
mod tests {
    use prodrome_dag::sign::Secret;
    use prodrome_data::event::Hash;

    use super::*;

    const AT: &str = "2026-12-01T12:00:00";

    /// A phone updated with a row in its journal still reads it, and it is the same event.
    #[test]
    fn a_row_kept_before_the_other_choices_reads_the_same() {
        let card = "p0";
        for row in [
            format!(
                r#"{{"type":"Answer","proposal":"{card}","at":"{AT}","actor":"ada","answer":{{"type":"Dismiss","reason":""}}}}"#
            ),
            format!(
                r#"{{"type":"Ask","ask":{{"type":"Forget","fact":7}},"at":"{AT}","actor":"ada"}}"#
            ),
        ] {
            let read: Decision = parsed("a decision", &row).expect("reads");
            let event = read.event().expect("an event");
            let again: Decision =
                parsed("a decision", &read.printed().expect("printed")).expect("reads");
            assert_eq!(again.event().expect("an event"), event);
        }
    }

    /// The mark of a row its store does not take is the one place left with what was typed.
    #[test]
    fn a_row_gives_back_every_word_typed_for_it() {
        let worded = |write: serde_json::Value| {
            let chosen = serde_json::json!({
                "type": "Write", "to": { "chain": "life", "zone": "UTC" }, "write": write,
            });
            let row = decide(&chosen.to_string(), AT, "ada").expect("a decision");
            Worded::of(parsed::<Decision>("a decision", &row).expect("reads").chose)
        };
        let typed = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect();
        assert_eq!(
            worded(serde_json::json!({ "type": "Add", "todo": {
                "body": "Pack the bags", "rationale": "", "category": "", "detail": "The blue one",
            } })),
            Worded {
                about: About::NewTodo {
                    body: "Pack the bags".to_owned()
                },
                typed: typed(&["Pack the bags", "The blue one"]),
            }
        );
        assert_eq!(
            worded(serde_json::json!({ "type": "Update", "update": {
                "todo": "packbags", "detail_append": "Two of them", "note": "asked twice",
            } })),
            Worded {
                about: About::Todo {
                    todo: "packbags".to_owned()
                },
                typed: typed(&["Two of them", "asked twice"]),
            }
        );
        let said = |line: serde_json::Value| {
            let chosen = serde_json::json!({ "type": "Line", "line": line });
            let row = decide(&chosen.to_string(), AT, "ada").expect("a decision");
            Worded::of(parsed::<Decision>("a decision", &row).expect("reads").chose)
        };
        assert_eq!(
            said(serde_json::json!({
                "type": "Say", "conversation": "c0", "text": "Is it packed?", "references": [], "files": [],
            })),
            Worded {
                about: About::Store,
                typed: typed(&["Is it packed?"]),
            }
        );
        assert_eq!(
            said(serde_json::json!({ "type": "Rename", "conversation": "c0", "title": "Bags" })),
            Worded {
                about: About::Store,
                typed: typed(&["Bags"]),
            }
        );
    }

    /// The vouch a row keeps signs the registration its card asks for, and is the tap of that card.
    #[test]
    fn a_kept_vouch_signs_the_registration_its_card_asks_for() {
        let (_, chain) = crate::spelled::tests::a_chain();
        let seed = |digit: &str| Secret::new(&digit.repeat(64)).expect("a seed");
        let (ours, asking) = (seed("1"), seed("2").public());
        let chosen = serde_json::json!({
            "type": "Vouch",
            "proposal": "p0",
            "note": "The new phone",
            "writes_as": "grace",
            "key": asking.as_str(),
        });
        let row = decide(&chosen.to_string(), AT, "ada").expect("a decision");
        let name = chain.vouching(&row).expect("a name");
        assert_eq!(
            name,
            chain.key_added("grace", asking.as_str()).expect("a name")
        );
        let signed = ours.sign(&Hash::new(&name).expect("a name"));
        assert!(signed.verifies());
        let event = vouched(&row, signed.key.as_str(), signed.signature.as_str());
        assert_eq!(
            event.expect("an event"),
            canonical(&InboxEvent {
                proposal: ProposalId::new("p0").expect("a card"),
                at: instant(AT).expect("an instant"),
                actor: Actor::new("ada").expect("an actor"),
                said: Said::Tapped(TapAnswer::Endorse {
                    note: "The new phone".to_owned(),
                    key: signed.key,
                    signature: signed.signature,
                }),
            })
        );
    }
}
