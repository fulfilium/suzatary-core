//! Takes what an older build kept of the Inbox, its log and the answers in its journal, into the store of the shared
//! part.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::Dag;
use prodrome_data::event::{Envelope, Hash};
use prodrome_data::instant::instant_of;
use prodrome_data::sign::{PublicKey, Signature};
use prosopon::kept::{Given, Root};
use prosopon_store::server::Gives;
use serde::{Deserialize, Serialize};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary, Said};
use suzatary_inbox::secretary::phase::Phase;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_signatures::signatures::as_text;
use suzatary_skeleton::prints::Prints;
use suzatary_skeleton::replica::{Header, Skeletal};
use suzatary_store::replica::held::Node as _;
use suzatary_store::replica::journal::{Hold, Seen};
use suzatary_store::replica::objects::{self, Objects};
use suzatary_store::replica::writes::Standing;
use suzatary_store::snapshot::{self, Held as _};
use suzatary_taps::Tap;
use suzatary_topics::secretary::readings;
use viewtree::Whose;
use viewtree::replica::{Heads, Over, Store as _};
use viewtree::state::{Holder, Wait};
use wasm_bindgen::prelude::*;

use crate::decision::{actor_of, card_of};
use crate::inbox_thread::InboxThread;
use crate::line_rows::prints;
use crate::object_rows::form_of;
use crate::{json, parsed, refused};

/// An answer of the older build's journal, under its key there.
#[derive(Deserialize)]
struct Kept {
    id: String,
    row: serde_json::Value,
    /// What a trusted key says for the one that a vouch is of.
    vouched: Option<Vouched>,
}

#[derive(Deserialize)]
struct Vouched {
    #[serde(with = "as_text")]
    key: PublicKey,
    #[serde(with = "as_text")]
    signature: Signature,
}

#[derive(Deserialize)]
struct Row {
    decision: String,
    hold: Hold,
    spelled: Vec<Spelled>,
}

#[derive(Deserialize)]
struct Spelled {
    name: String,
}

/// What the older build's journal kept of an answer to a card.
#[derive(Deserialize)]
struct Decision {
    at: String,
    actor: String,
    #[serde(flatten)]
    chose: Chose,
}

#[derive(Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
enum Chose {
    Answer {
        proposal: String,
        answer: TapAnswer,
    },
    /// The device card `proposal` answered by vouching for `key`, which asks to write as
    /// `writes_as`.
    Vouch {
        proposal: String,
        note: String,
        writes_as: String,
        key: String,
    },
}

impl Decision {
    fn tapped(&self, proposal: &str, answer: TapAnswer) -> Result<InboxEvent, JsError> {
        Ok(InboxEvent {
            proposal: card_of(proposal)?,
            at: crate::instant(&self.at)?,
            actor: actor_of(&self.actor)?,
            said: Said::Tapped(answer),
        })
    }
}

/// A row of the journal, read whole.
struct Answer {
    decision: Decision,
    hold: Hold,
    names: Vec<Hash>,
}

impl Kept {
    /// The answer, or `None` where this build reads it no more.
    fn answer(&self) -> Option<Answer> {
        let row = Row::deserialize(&self.row).ok()?;
        Some(Answer {
            decision: serde_json::from_str(&row.decision).ok()?,
            hold: row.hold,
            names: row
                .spelled
                .iter()
                .map(|one| Hash::new(one.name.as_str()).ok())
                .collect::<Option<_>>()?,
        })
    }
}

/// What the device is to keep, and the rows that this does away with.
#[derive(Serialize)]
struct Moved {
    roots: Vec<Root>,
    done: Vec<String>,
}

/// [`Moved`] of the rows that no object spelled.
#[derive(Serialize)]
struct Sealed {
    roots: Vec<Root>,
    done: Vec<String>,
    /// The rows that do not read.
    unread: Vec<String>,
    /// The rows that wait for a trusted key to say its word.
    vouches: Vec<Vouches>,
}

/// The key `key` is to be vouched for as one that writes as `writes_as`.
#[derive(Serialize)]
struct Vouches {
    id: String,
    writes_as: String,
    key: String,
}

/// What the log of the older build says of an object beside its name.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "node", rename_all = "lowercase")]
enum InboxHeader {
    Structure { kind: String },
    Asked { proposal: String },
    Responded { proposal: String, phase: Phase },
    Tapped { proposal: String },
    Removed { proposal: String },
}

impl Header for InboxHeader {
    fn genesis(&self) -> bool {
        matches!(self, InboxHeader::Structure { kind } if kind == "Genesis")
    }
}

type Log = Objects<Skeletal<InboxHeader>>;

/// `"This"`, `"Other"` or `"None"`: whether `bytes`, a snapshot or a frame of the older build's log, are of the form
/// that this build reads, of another, or too short to name one.
#[wasm_bindgen]
#[must_use]
pub fn inbox_form(bytes: &[u8]) -> String {
    form_of(Log::FORM, bytes).to_owned()
}

/// The Inbox as the older build kept it, read for the last time.
#[wasm_bindgen]
#[derive(Default)]
pub struct InboxBefore {
    log: Log,
    texts: Prints,
}

#[wasm_bindgen]
impl InboxBefore {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load(&mut self, bytes: &[u8]) -> Result<(), JsError> {
        let kept = snapshot::from_snapshot(bytes).map_err(|e| refused(e.to_string()))?;
        self.log.join(&kept);
        Ok(())
    }

    pub fn apply(&mut self, frame: &[u8]) -> Result<(), JsError> {
        let step = objects::unframe(frame).map_err(|e| refused(e.to_string()))?;
        self.log.apply(&step);
        Ok(())
    }

    /// Takes in `[{hash, text}]`, the texts that the device kept beside the log.
    pub fn hold(&mut self, texts: &str) -> Result<(), JsError> {
        self.texts.hold(prints(texts, "texts")?, &BTreeSet::new());
        Ok(())
    }

    /// The name of every object the log speaks of, as a JSON array.
    pub fn named(&self) -> Result<String, JsError> {
        let holding = self.log.rows().holding();
        let nodes = holding.replica().nodes();
        json(&nodes.map(|node| node.name().to_hex()).collect::<Vec<_>>())
    }

    /// `Moved`, as JSON, for the answers `rows` of the journal. A write that the box refused goes with its reason. One
    /// that the box took is given to it again, and it says that it has it.
    pub fn moves(&self, rows: &str) -> Result<String, JsError> {
        let rows: Vec<Kept> = parsed("rows", rows)?;
        let replica = &self.log;
        let mut done = Vec::new();
        let mut cards = BTreeSet::new();
        for row in rows {
            let Some(answer) = row.answer() else {
                continue;
            };
            let names = answer.names;
            let stands = |name: &Hash| !matches!(replica.seen(name), Seen::Nowhere);
            if !names.is_empty() && names.iter().all(stands) {
                done.push(row.id);
                continue;
            }
            let (Chose::Answer { proposal, .. } | Chose::Vouch { proposal, .. }) =
                answer.decision.chose;
            cards.insert(card_of(&proposal)?);
        }

        let mut carried = BTreeSet::new();
        let mut notes = Vec::new();
        for own in replica.own().filter(|own| !own.node.is_signature()) {
            let name = own.node.name();
            match replica.seen(name) {
                Seen::Nowhere | Seen::Landed => continue,
                Seen::Unsent {
                    standing: Standing::Refused { why },
                } => notes.push(format!("no {name} {why}")),
                Seen::Unsent {
                    standing: Standing::Sending | Standing::AwaitingTrust,
                }
                | Seen::Taken => {}
            }
            carried.insert(*name);
        }

        let texts: BTreeMap<&Hash, &str> = self
            .texts
            .names()
            .filter_map(|name| Some((name, self.texts.get(name)?)))
            .chain(
                replica
                    .own()
                    .filter(|own| !matches!(replica.seen(own.node.name()), Seen::Nowhere))
                    .map(|own| (own.node.name(), own.node.literal())),
            )
            .collect();
        let dag = Dag::<InboxEvent>::from_texts(&InboxVocabulary, texts.values().copied());
        cards.extend(
            dag.held()
                .filter(|(name, _)| carried.contains(*name))
                .filter_map(|(_, object)| Some(object.event()?.proposal.clone())),
        );
        let mut roots = Vec::new();
        for (name, object) in dag.held() {
            let goes = match object.event() {
                Some(event) => cards.contains(&event.proposal),
                None => matches!(object, Envelope::Genesis(_)),
            };
            if let Some(text) = texts.get(name).filter(|_| goes) {
                let whose = if carried.contains(name) {
                    Whose::Person
                } else {
                    Whose::Outside
                };
                roots.push(Root::of(whose, (*text).to_owned().into()));
            }
        }
        roots.extend(
            notes
                .into_iter()
                .map(|note| Root::of(Whose::Outside, note.into())),
        );
        json(&Moved { roots, done })
    }
}

/// What an answer of the journal is to the Inbox.
enum Says {
    Taps {
        proposal: String,
        answer: TapAnswer,
    },
    /// It waits for a trusted key to say its word.
    Waits {
        writes_as: String,
        key: String,
    },
}

fn says(chose: &Chose, vouched: Option<Vouched>) -> Says {
    match (chose, vouched) {
        (Chose::Answer { proposal, answer }, _) => Says::Taps {
            proposal: proposal.clone(),
            answer: answer.clone(),
        },
        (Chose::Vouch { proposal, note, .. }, Some(Vouched { key, signature })) => Says::Taps {
            proposal: proposal.clone(),
            answer: TapAnswer::Endorse {
                note: note.clone(),
                key,
                signature,
            },
        },
        (Chose::Vouch { writes_as, key, .. }, None) => Says::Waits {
            writes_as: writes_as.clone(),
            key: key.clone(),
        },
    }
}

/// For how long an answer of `at` waits from its tap: not at all when its time is over at `now`.
fn waits(hold: &Hold, at: u64, now: u64) -> u64 {
    match hold {
        Hold::Free => 0,
        Hold::Until { at: until } => match u64::try_from(*until) {
            Ok(until) if until > now => until.saturating_sub(at),
            Ok(_) | Err(_) => 0,
        },
    }
}

#[wasm_bindgen]
impl InboxThread {
    /// `Sealed`, as JSON, for the answers of the older build's journal that no object of it spelled: each is sealed over
    /// its card as this store holds it. One whose card is not here stays in the journal.
    pub fn moves(&self, rows: &str, now: f64) -> Result<String, JsError> {
        let rows: Vec<Kept> = parsed("rows", rows)?;
        let now = crate::inbox_thread::instant(now);
        let store = self.store()?;
        let dag = store.read().dag();
        let fold = self.fold()?;
        let mut sealed = store.clone();
        let mut vouches = Vec::new();
        let mut done = Vec::new();
        let mut unread = Vec::new();
        for row in rows {
            let Some(Answer { decision, hold, .. }) = row.answer() else {
                unread.push(row.id);
                continue;
            };
            let (proposal, answer) = match says(&decision.chose, row.vouched) {
                Says::Taps { proposal, answer } => (proposal, answer),
                Says::Waits { writes_as, key } => {
                    let id = row.id;
                    vouches.push(Vouches { id, writes_as, key });
                    continue;
                }
            };
            let Ok(event) = decision.tapped(&proposal, answer.clone()) else {
                unread.push(row.id);
                continue;
            };
            // A signature is another one each time it is made, so what it says is not asked.
            let same = |held: &InboxEvent| {
                (&held.proposal, held.at, &held.actor) == (&event.proposal, event.at, &event.actor)
            };
            if dag
                .held()
                .filter_map(|(_, object)| object.event())
                .any(same)
            {
                done.push(row.id);
                continue;
            }
            let Some(card) = fold.get(&event.proposal) else {
                continue;
            };
            let tips: Vec<String> = card.heads.iter().map(ToString::to_string).collect();
            let over: Heads = store
                .heads()
                .map_err(refused)?
                .into_keys()
                .map(|name| (name, tips.clone()))
                .collect();
            let tap = Tap {
                proposal: event.proposal.clone(),
                answer: answer.clone(),
            };
            let at = u64::try_from(instant_of(event.at).and_utc().timestamp_millis())
                .map_err(|e| refused(e.to_string()))?;
            match u32::try_from(waits(&hold, at, now)) {
                Ok(0) => sealed.seal(&tap, at, Over::Named(&over)),
                Ok(ms) => {
                    let asked = &card.asked.proposal;
                    let sends = answer.performs()
                        && matches!(asked, Proposal::Email(_) | Proposal::Forward(_));
                    let said = if sends { "Sending" } else { "Answered" };
                    let words = format!("{said}: {}", readings::title(asked));
                    sealed.hold(&[tap], at, Over::Named(&over), &Wait { words, ms })
                }
                Err(e) => Err(e.to_string()),
            }
            .map_err(refused)?;
            done.push(row.id);
        }
        let given = match sealed.letters().map_err(refused)?.remove(&Holder::Device) {
            Some(Gives::Device(given)) => given,
            Some(Gives::Server(_)) | None => Vec::new(),
        };
        let roots = given
            .into_iter()
            .filter_map(|given| match given {
                Given::Root(root) => Some(root),
                Given::Unsigned(_) | Given::Replace { .. } => None,
            })
            .collect();
        json(&Sealed {
            roots,
            done,
            unread,
            vouches,
        })
    }
}
