//! The lines this tab writes, each sealed as the box seals it, its words through the redaction
//! door and locked under keys drawn from bytes the worker draws (`crypto.getRandomValues`), each
//! slot's key beside its line.
//!
//! Every move of the own lines answers a [`Step`] whose `delta` is the device's record of them
//! (`[{literal, keys, answer}]`, UTF-8 JSON), which the worker keeps apart from the rows' log, in
//! a form no build changes, so no snapshot of another build, reset or upgrade drops an unsent line.

use std::collections::BTreeMap;
use std::sync::Mutex;

use prodrome_data::event::Actor;
use suzatary_base::capability::Entropy;
use suzatary_base::conversation_id::ConversationId;
use suzatary_conversations::nonempty::NonEmpty;
use suzatary_conversations::secretary::store::Title;
use suzatary_lines::secretary::held_replica::{AskedAgain, Moved, NotSealed, Question, Sealing};
use suzatary_lines::secretary::line_shape::TemplateId;
use suzatary_lines::secretary::object_stores;
use suzatary_lines::secretary::own_line::OwnLine;
use suzatary_lines::wire::lines::{NodeHeader, ReceiptPayload};
use suzatary_store::replica::held::Node as _;
use suzatary_store::replica::writes::{Answer, Own, Turned};
use wasm_bindgen::prelude::*;

use crate::decision::{Chose, Decision};
use crate::instant;
use crate::line_rows::{Step, hash_list, hashes, name, named};
use crate::object_rows::{refusals_of, turns};
use crate::own_row::Record;
use crate::secretary::Lines;
use crate::told::Told;
use crate::{json, parsed, refused};

/// Bytes the worker drew, handed out once each; a seal that needs more is refused.
pub(crate) struct Drawn(pub(crate) Mutex<Vec<u8>>);

impl Entropy for Drawn {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), String> {
        let mut drawn = self
            .0
            .lock()
            .map_err(|_| "the drawn bytes are poisoned".to_owned())?;
        if drawn.len() < bytes.len() {
            return Err(format!(
                "{} bytes drawn, {} wanted",
                drawn.len(),
                bytes.len()
            ));
        }
        let rest = drawn.split_off(bytes.len());
        bytes.copy_from_slice(&drawn);
        *drawn = rest;
        Ok(())
    }
}

/// A line a person asks for, as the page says it and the journal keeps it.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub(crate) enum AskedLine {
    Rename {
        conversation: String,
        title: String,
    },
    Open {
        title: String,
    },
    SetUp {
        template: String,
        title: String,
    },
    Say {
        conversation: String,
        text: String,
        references: Vec<String>,
        files: Vec<Filed>,
    },
    Stop {
        conversation: String,
    },
    /// The words of the lines named, by name.
    Erase {
        conversation: String,
        lines: Vec<String>,
    },
    /// The question named `question` asked again, `how`, over the lines named `seen`, those the
    /// page drew.
    Again {
        conversation: String,
        question: String,
        how: How,
        seen: Vec<String>,
    },
}

/// An edit's `keeps` names the files of the question it keeps, by id.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub(crate) enum How {
    Regenerate,
    Edit { say: Asking, keeps: Vec<String> },
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Asking {
    pub(crate) text: String,
    references: Vec<String>,
    files: Vec<Filed>,
}

impl Asking {
    /// A file on the box takes the person's name for it; a private one is held as it was kept.
    fn question(self) -> Result<Question, JsError> {
        let Asking {
            text,
            references,
            files,
        } = self;
        Ok(Question {
            text,
            references: references
                .iter()
                .map(|r| r.parse().map_err(|e| refused(format!("a reference: {e}"))))
                .collect::<Result<_, _>>()?,
            attachments: files
                .into_iter()
                .map(|Filed { attachment, name }| match attachment.private {
                    Some(_) => Ok(attachment),
                    None => attachment
                        .named(&name)
                        .map_err(|e| refused(format!("a file's name: {e}"))),
                })
                .collect::<Result<_, _>>()?,
            seat: suzatary_signatures::signatures::Seat::Device,
        })
    }
}

/// A blank title leaves it to the title job.
fn titled(title: &str) -> Result<Option<Title>, JsError> {
    if title.trim().is_empty() {
        Ok(None)
    } else {
        Title::new(title)
            .map(Some)
            .map_err(|e| refused(e.to_string()))
    }
}

/// A file of a question: the upload's answer, and the name the person gave it.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Filed {
    attachment: suzatary_held::attachment::Attachment,
    name: String,
}

/// The lines of one decision with their keys, held nowhere yet, tagged `type: "Sealed"`. Free it
/// once kept.
#[wasm_bindgen]
pub struct Sealed {
    lines: Vec<OwnLine>,
}

#[wasm_bindgen]
impl Sealed {
    /// `[<hash>, …]`: the lines by name, the one the person asked for first.
    #[wasm_bindgen(getter)]
    pub fn names(&self) -> Result<String, JsError> {
        json(
            &self
                .lines
                .iter()
                .map(|line| line.name().to_hex())
                .collect::<Vec<_>>(),
        )
    }

    /// Its conversation: a new one's id is its opening line's.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn conversation(&self) -> String {
        self.lines
            .iter()
            .find_map(OwnLine::conversation)
            .unwrap_or_default()
            .to_owned()
    }

    /// The tag a seal's answer is matched by.
    #[wasm_bindgen(getter = type)]
    #[must_use]
    #[expect(
        clippy::unused_self,
        reason = "a getter of the class's own constant tag"
    )]
    pub fn tag(&self) -> String {
        "Sealed".to_owned()
    }
}

/// Nothing sealed, for a cause a pull may cure, in that cause's sentence; tagged `type: "Unheld"`.
#[wasm_bindgen(getter_with_clone)]
pub struct Unheld {
    pub why: String,
}

#[wasm_bindgen]
impl Unheld {
    /// The tag a seal's answer is matched by.
    #[wasm_bindgen(getter = type)]
    #[must_use]
    #[expect(
        clippy::unused_self,
        reason = "a getter of the class's own constant tag"
    )]
    pub fn tag(&self) -> String {
        "Unheld".to_owned()
    }
}

#[wasm_bindgen]
impl Lines {
    /// The lines `decision` is, over the conversation as it reads now, under keys drawn from
    /// `entropy`: [`Sealed`], or [`Unheld`] where a pull may cure the cause; any other refusal
    /// throws. No line is held yet.
    pub fn seal(&mut self, decision: &str, entropy: &[u8]) -> Result<JsValue, JsError> {
        let Decision {
            at,
            actor,
            chose: Chose::Line { line },
        } = parsed("a decision", decision)?
        else {
            return Err(refused("this decision is no line"));
        };
        let sealing = self.sealing(line)?;
        let actor = Actor::new(actor).map_err(|e| refused(format!("actor: {e}")))?;
        let drawn = Drawn(Mutex::new(entropy.to_vec()));
        match self.0.seal(sealing, instant(&at)?, &actor, &drawn) {
            Ok(lines) => Ok(Sealed { lines }.into()),
            Err(why @ (NotSealed::Unpulled | NotSealed::Unknown(_) | NotSealed::Unclosed(_))) => {
                Ok(Unheld {
                    why: why.to_string(),
                }
                .into())
            }
            Err(e) => Err(refused(e.to_string())),
        }
    }

    /// The device's record of keeping `sealed` and `signatures`, its lines' own, as UTF-8 JSON.
    /// Nothing is held until [`Self::take_own`] reads it.
    pub fn writing(&self, sealed: &Sealed, signatures: &str) -> Result<Vec<u8>, JsError> {
        let signatures: Vec<String> = parsed("signatures", signatures)?;
        let mut lines = sealed.lines.clone();
        for print in signatures {
            lines.push(OwnLine::read(print, &BTreeMap::new()).map_err(refused)?);
        }
        records(&self.0.writing(lines))
    }

    /// The device's record of letting go the own writes `names`, and those resting on them.
    pub fn let_go(&self, names: &str) -> Result<Vec<u8>, JsError> {
        records(&self.0.own().letting_go(&hashes(names, "names")?))
    }

    /// `[Seen]`: what this tab says of each own write of `names`, in its order.
    pub fn seen(&self, names: &str) -> Result<String, JsError> {
        json(
            &hash_list(names, "names")?
                .iter()
                .map(|name| self.0.seen(name))
                .collect::<Vec<_>>(),
        )
    }

    /// `{free: [<print>, …], refused: [<name>, …]}`: every own record the device may let go, and
    /// the names of those it lets go as refused, which it keeps as acted on; `told` the device's
    /// told set (`[<key>, …]`).
    pub fn releasable(&self, told: &str) -> Result<String, JsError> {
        let told: Vec<Told> = parsed("told", told)?;
        let told_refused = told
            .into_iter()
            .filter_map(|told| match told {
                Told::Refused(print) => Some(print),
                Told::Waits(_) => None,
            })
            .collect();
        let released = self.0.releasable(&told_refused);
        json(&serde_json::json!({
            "free": released.prints,
            "refused": released.refused.iter().map(|name| name.to_hex()).collect::<Vec<_>>(),
        }))
    }

    /// The person acted on the refusals of the own lines `names` (`[<name>, …]`).
    pub fn acted(&mut self, names: &str) -> Result<String, JsError> {
        said(&self.0.acted(&hashes(names, "acted")?))
    }

    /// The device's record of own writes, `[{literal, keys, answer}]`, taken. A record that does
    /// not read is passed over and named in the answer's `unread`: `{moved, unread, fresh}`,
    /// `fresh` how many records were new here or raised an answer.
    pub fn take_own(&mut self, records: &str) -> Result<String, JsError> {
        let records: Vec<serde_json::Value> = parsed("own lines", records)?;
        let mut owned = Vec::new();
        let mut unread = Vec::new();
        for record in records {
            let read = serde_json::from_value::<Record>(record)
                .map_err(|e| e.to_string())
                .and_then(|r| {
                    OwnLine::read(r.literal, &r.keys).map(|node| Own {
                        node,
                        turn: r.answer.turn,
                        answer: r.answer.answer,
                    })
                });
            match read {
                Ok(own) => owned.push(own),
                Err(why) => unread.push(why),
            }
        }
        let (moved, fresh) = self.0.take_own(&owned);
        json(&serde_json::json!({
            "moved": reading(&moved),
            "unread": unread,
            "fresh": fresh,
        }))
    }

    /// `[{hash, literal, line}]`: each own write the box took, by its answer or by the rows: a
    /// line's print is content the device keeps.
    pub fn own_taken(&self) -> Result<String, JsError> {
        json(&self.taken())
    }

    fn taken(&self) -> Vec<serde_json::Value> {
        self.0
            .own_taken()
            .into_iter()
            .map(|(own, _)| {
                serde_json::json!({
                    "hash": own.name().to_hex(),
                    "literal": own.print(),
                    "line": matches!(own, OwnLine::Line { .. }),
                })
            })
            .collect()
    }

    /// `[[{hash, literal, keys, uploads}]]`: the own writes the box may take, in posts it takes whole,
    /// each line beside its signatures, `keys` each slot's key in hex in slot order, `uploads` the
    /// files it names by id, `line` whether it is a line or a signature of one.
    pub fn unsent(&self) -> Result<String, JsError> {
        json(
            &self
                .0
                .unsent(POST_FITS, |own| self.posted(own).to_string().len() + 1)
                .iter()
                .map(|piece| piece.iter().map(|own| self.posted(own)).collect::<Vec<_>>())
                .collect::<Vec<_>>(),
        )
    }

    fn posted(&self, own: &OwnLine) -> serde_json::Value {
        let keys = own.keys();
        let in_order: Vec<&String> = match own {
            OwnLine::Line { node, .. } => match &node.given().header {
                NodeHeader::Line { keys: names, .. } => names
                    .iter()
                    .filter_map(|name| {
                        keys.iter()
                            .find(|(k, _)| k.as_str() == name)
                            .map(|(_, v)| v)
                    })
                    .collect(),
                NodeHeader::Structure { .. } => Vec::new(),
            },
            OwnLine::Signature { .. } => Vec::new(),
        };
        serde_json::json!({ "hash": own.name().to_hex(), "turn": self.0.own().turn(own.name()), "literal": own.print(), "keys": in_order, "uploads": own.uploads(), "line": matches!(own, OwnLine::Line { .. }) })
    }

    /// `[{hash, standing}]`: each own line the box has not taken or has refused, a signature counted
    /// with the line it signs.
    pub fn held_writes(&self) -> Result<String, JsError> {
        crate::object_rows::held_json(self.0.held(), |own| matches!(own, OwnLine::Line { .. }))
    }

    pub fn stranded(&self) -> Result<String, JsError> {
        json(
            &self
                .0
                .stranded()
                .iter()
                .map(|name| name.to_hex())
                .collect::<Vec<_>>(),
        )
    }

    /// `[<name>, …]`: the own lines no signature written here covers.
    pub fn unsigned(&self) -> Result<String, JsError> {
        json(
            &self
                .0
                .unsigned()
                .iter()
                .map(|own| own.name().to_hex())
                .collect::<Vec<_>>(),
        )
    }

    pub fn signed(&mut self, literal: &str) -> Result<Step, JsError> {
        let own = OwnLine::read(literal.to_owned(), &BTreeMap::new()).map_err(refused)?;
        let (owned, moved) = self.0.answer_own(|w| w.write(vec![own]));
        own_step(&owned, &moved)
    }

    /// The box's answer to the post of `posted`, `[[<name>, <turn>], …]`.
    pub fn answered(&mut self, receipt: &str, posted: &str) -> Result<Step, JsError> {
        let receipt: ReceiptPayload = parsed("receipt", receipt)?;
        let posted = turns(posted)?;
        let (owned, moved) = self.0.answered(&posted, object_stores::answers(&receipt));
        own_step(&owned, &moved)
    }

    /// The own writes `posted` refused for good in the box's words `reason`.
    pub fn refuse(&mut self, posted: &str, reason: &str) -> Result<Step, JsError> {
        let posted = turns(posted)?;
        let (owned, moved) = self.0.answered(&posted, refusals_of(&posted, reason));
        own_step(&owned, &moved)
    }

    /// The box's answer to the own write `name`: `"Unsent"`, `{"Refused": {kind, reason}}` or
    /// `"Taken"`; `"Taken"` too for one this tab no longer holds as its own, which only the box's
    /// rows hold.
    pub fn answer(&self, name: &str) -> Result<String, JsError> {
        let name = crate::line_rows::name(name.to_owned(), "name")?;
        let own = self.0.own();
        match own.iter().find(|own| *own.node.name() == name) {
            None => json(&"Taken"),
            Some(own) => match &own.answer {
                Answer::Taken { .. } => json(&"Taken"),
                answer @ (Answer::Unsent | Answer::Refused { .. } | Answer::LetGo) => json(answer),
            },
        }
    }

    /// `[{hash, kind, reason, literal, words, signature}]`: every own write a refusal for good
    /// holds back, `kind` `Final` or `Outdated`, `literal` its print as the device's row keeps it,
    /// `words` what the person wrote in it, so they can copy them once the box refused them, and
    /// whether it is a signature, which tells nothing of its own.
    pub fn refusals(&self) -> Result<String, JsError> {
        json(
            &self
                .0
                .own()
                .refusals()
                .iter()
                .map(|(own, kind, reason)| {
                    serde_json::json!({
                        "hash": own.name().to_hex(),
                        "kind": kind,
                        "reason": reason,
                        "literal": own.print(),
                        "words": own.words().map(|words| words.quoted().to_owned()),
                        "act": own.act().is_some(),
                        "signature": matches!(own.role(), suzatary_store::replica::writes::Role::Signs(_)),
                    })
                })
                .collect::<Vec<_>>(),
        )
    }

    /// `[{hash, reason, literal, words, at, signature}]`: every own write the box has not taken
    /// yet, in the rule's words; a signature tells nothing of its own, and is marked so.
    pub fn waiting(&self) -> Result<String, JsError> {
        json(
            &self
                .0
                .own()
                .waiting()
                .iter()
                .map(|(own, reason)| {
                    serde_json::json!({
                        "hash": own.name().to_hex(),
                        "reason": reason,
                        "literal": own.print(),
                        "words": own.words().map(|words| words.quoted().to_owned()),
                        "at": own.at(),
                        "signature": matches!(own.role(), suzatary_store::replica::writes::Role::Signs(_)),
                    })
                })
                .collect::<Vec<_>>(),
        )
    }

    /// When a line the box refused for now may be posted again, by `writes::due` over the
    /// waiting lines' own instants: milliseconds on this device's clock, `undefined` for never.
    pub fn due(&self, ahead: Option<f64>, now: f64) -> Result<Option<f64>, JsError> {
        crate::receipt::due(
            self.0
                .own()
                .waiting()
                .iter()
                .filter_map(|(own, _)| own.at()),
            ahead,
            now,
        )
    }

    /// The asks' refusals of the own writes, held as refused; none where none is new.
    pub fn refused_in(&mut self, asks: &crate::asks::Asks) -> Result<Option<Step>, JsError> {
        let refused = suzatary_stores::asks::refusals(
            asks.0
                .standing_envelopes()
                .iter()
                .map(|(name, o)| (name, o)),
            &suzatary_stores::stores::Kind::Lines,
        );
        let (owned, moved) = self.0.answer_own(|w| w.refused(refused));
        if owned.is_empty() {
            return Ok(None);
        }
        own_step(&owned, &moved).map(Some)
    }
}

impl Lines {
    /// `asked` as the core seals it.
    fn sealing(&mut self, asked: AskedLine) -> Result<Sealing, JsError> {
        Ok(match asked {
            AskedLine::Rename {
                conversation,
                title,
            } => Sealing::Rename {
                conversation: ConversationId::new(conversation)
                    .map_err(|e| refused(e.to_string()))?,
                title: Title::new(title).map_err(|e| refused(e.to_string()))?,
            },
            AskedLine::Open { title } => Sealing::Open {
                title: titled(&title)?,
            },
            AskedLine::SetUp { template, title } => Sealing::SetUp {
                template: TemplateId::parse(&template).map_err(|e| refused(e.to_string()))?,
                title,
            },
            AskedLine::Say {
                conversation,
                text,
                references,
                files,
            } => Sealing::Say {
                conversation: ConversationId::new(conversation)
                    .map_err(|e| refused(e.to_string()))?,
                question: Asking {
                    text,
                    references,
                    files,
                }
                .question()?,
            },
            AskedLine::Stop { conversation } => Sealing::Stop {
                conversation: ConversationId::new(conversation)
                    .map_err(|e| refused(e.to_string()))?,
            },
            AskedLine::Erase {
                conversation,
                lines,
            } => Sealing::Erase {
                conversation: ConversationId::new(conversation)
                    .map_err(|e| refused(e.to_string()))?,
                lines: NonEmpty::of(named(lines, "a line")?)
                    .ok_or_else(|| refused("an erasure names a line"))?,
            },
            AskedLine::Again {
                conversation,
                question,
                how,
                seen,
            } => self.again(&conversation, &question, how, seen)?,
        })
    }

    /// An `Again` as the core seals it: an edit's kept files read off the question it edits, as the
    /// turn holds them, before its new ones.
    fn again(
        &mut self,
        conversation: &str,
        question: &str,
        how: How,
        seen: Vec<String>,
    ) -> Result<Sealing, JsError> {
        let conversation = ConversationId::new(conversation).map_err(|e| refused(e.to_string()))?;
        let question = name(question.to_owned(), "question")?;
        let how = match how {
            How::Regenerate => AskedAgain::Regenerate,
            How::Edit { say, keeps } => {
                let mut edited = say.question()?;
                let held = if keeps.is_empty() {
                    Vec::new()
                } else {
                    self.0.files_of(&conversation, &question).ok_or_else(|| {
                        refused("the question edited does not read on this device")
                    })?
                };
                let kept = keeps
                    .iter()
                    .map(|id| {
                        held.iter()
                            .find(|file| file.id.as_str() == id)
                            .cloned()
                            .ok_or_else(|| refused(format!("no file {id} on the question edited")))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                edited.attachments.splice(0..0, kept);
                AskedAgain::Edit(edited)
            }
        };
        Ok(Sealing::Again {
            conversation,
            question,
            how,
            seen: named(seen, "seen")?,
        })
    }
}

/// What one post of a tab's writes may carry: the route's count, and its body's bytes less room
/// for what a post holds beside its objects (its `since`, its brackets, each key's name).
pub(crate) const POST_FITS: suzatary_store::replica::writes::Fit =
    suzatary_store::replica::writes::Fit {
        most: suzatary_api::routes::MAX_POSTED,
        bytes: suzatary_api::routes::MAX_POSTED_BYTES / 2,
    };

fn own_step(owned: &[Own<OwnLine>], moved: &Moved) -> Result<Step, JsError> {
    Ok(Step::of(records(owned)?, said(moved)?))
}

/// The device's record of `owned`, as UTF-8 JSON.
fn records(owned: &[Own<OwnLine>]) -> Result<Vec<u8>, JsError> {
    let records: Vec<Record> = owned
        .iter()
        .map(|own| Record {
            literal: own.node.print().to_owned(),
            keys: own.node.keys(),
            answer: Turned {
                turn: own.turn,
                answer: own.answer.clone(),
            },
        })
        .collect();
    Ok(json(&records)?.into_bytes())
}

fn said(moved: &Moved) -> Result<String, JsError> {
    json(&reading(moved))
}

/// What `moved` moved, as a JSON value: `"All"`, or the conversations' ids.
fn reading(moved: &Moved) -> serde_json::Value {
    match moved {
        Moved::All => serde_json::json!("All"),
        Moved::These(ids) => {
            serde_json::json!(ids.iter().map(ConversationId::as_str).collect::<Vec<_>>())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a move moved is a JSON value inside an answer, never a JSON string of one, which the
    /// tab's decoder fails.
    #[test]
    fn a_move_reads_as_a_value() {
        let ids = std::collections::BTreeSet::from([ConversationId::new("garden").expect("an id")]);
        assert_eq!(reading(&Moved::These(ids)), serde_json::json!(["garden"]));
        assert_eq!(reading(&Moved::All), serde_json::json!("All"));
    }
}
