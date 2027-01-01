//! The lines a tab's core holds, whole: the rows of their skeleton as its pull moves them, and what
//! the landed row means.
//!
//! The readings are told the landed row's readable nodes after each move of the rows, and every
//! row's keys after each move and each piece. A print is kept whatever the rows name, until they
//! start over.

use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;

use crate::secretary::held_lines::{HeldLines, Part};
use crate::secretary::line_event::LineEvent;
use crate::secretary::line_form::{Husked, LineDelta, LineFrame, LinePulling, LineReplica};
use crate::secretary::outline::Rounds;
use crate::secretary::outlines::{Frontier, Nodes, NotANode, Outlines, Parsed, Scope};
use crate::secretary::own_line::OwnLine;
use crate::secretary::row::{self, Row};
use crate::secretary::spoken::Plain;
use crate::secretary::spoken::Spoken;
use crate::secretary::step::Step;
use crate::wire::lines::{Heads, NodeHeader, SkeletonNode, SkeletonPayload};
use prodrome_data::event::{Actor, Envelope};
use prodrome_data::topo::reach;
use suzatary_base::capability::{Datetime, Entropy};
use suzatary_base::conversation_id::ConversationId;
use suzatary_connect::connect::TemplateId;
use suzatary_conversations::nonempty::NonEmpty;
use suzatary_conversations::secretary::store::NotAConversation;
use suzatary_conversations::secretary::store::{AnswerState, Entry, Kind, Namer, Title};
use suzatary_memory::secretary::erasure::Erasure;
use suzatary_memory::secretary::key_ring::KeyRing;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_memory::secretary::words::Words;
use suzatary_store::replica::held::Node as _;
use suzatary_store::replica::held::Said;
use suzatary_store::replica::journal::Seen;
use suzatary_store::replica::row::Keys as _;
use suzatary_store::replica::writes::{Answer, Own, Standing, Writes};

/// The lines held: the rows, what this tab wrote, and the readings of the landed row with the
/// own lines it does not hold yet.
#[derive(Default)]
pub struct HeldReplica {
    /// The prints and the keys of their words, every row's keys and the own lines'.
    pub lines: HeldLines,
    outlines: Outlines,
    kept: LineReplica,
    own: Writes<OwnLine>,
    /// The own lines refused for good whose refusal the person acted on (dismissed it, or took its
    /// words back into the composer): a set that only grows, read from the device's row.
    acted: BTreeSet<Hash>,
    /// Each key of an own line that a line held here killed. It opens nothing again: the rows that
    /// told of the erasure go when the replica starts over, and the own line's record may still be here.
    killed: BTreeSet<KeyName>,
    /// Every line written on this device that this replica took, kept past its record, which may
    /// be let go before the box has answered it.
    written: BTreeSet<Hash>,
}

/// The box's last ruling on a line this device wrote and the box does not hold: the line stays a
/// fact on the device whatever the ruling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ruling {
    /// Not answered yet: it goes with the next hand-over.
    Unsent,
    /// Refused until its signer is trusted.
    Trust,
    /// Not taken yet, in the rule's words: posted again.
    Later { why: String },
    /// Refused for good, in the box's words, with what it gives the person back.
    Refused {
        why: String,
        words: crate::secretary::own_line::Words,
    },
    /// Refused for good, in the box's words, and the line gave no words back: only what it did.
    Declined {
        why: String,
        act: crate::secretary::own_line::Act,
    },
}

impl Ruling {
    /// Whether the box refused the line for good, whatever it gives back.
    #[must_use]
    pub fn is_final(&self) -> bool {
        match self {
            Ruling::Refused { .. } | Ruling::Declined { .. } => true,
            Ruling::Unsent | Ruling::Trust | Ruling::Later { .. } => false,
        }
    }
}

/// Which look at a conversation the device does not hold asks for its refused topics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seeking {
    /// Before the box is asked.
    First,
    /// After a pull that ended whole.
    Pulled,
}

/// A line a tab seals.
#[derive(Debug, Clone)]
pub enum Sealing {
    Rename {
        conversation: ConversationId,
        title: Title,
    },
    /// A topic opened under `title`; none leaves it for the title job.
    Open {
        /// Its title.
        title: Option<Title>,
    },
    /// A conversation set up from a template, titled by it: `title` is the template's, as the
    /// box offered it.
    SetUp { template: TemplateId, title: String },
    /// A person's question in a conversation the tab reads, its own opening line among them.
    Say {
        conversation: ConversationId,
        question: Question,
    },
    /// The answer of a conversation the tab reads stopped.
    Stop { conversation: ConversationId },
    /// The words of the lines `lines` of a conversation the tab reads erased, each named as the
    /// page drew it.
    Erase {
        conversation: ConversationId,
        lines: NonEmpty<Hash>,
    },
    /// The question named `question` asked again over the lines `seen`, those the page drew.
    Again {
        conversation: ConversationId,
        question: Hash,
        how: AskedAgain,
        seen: Vec<Hash>,
    },
}

/// How a question is asked again: as it was, or in new words resting on the `Again`, one move.
#[derive(Debug, Clone)]
pub enum AskedAgain {
    Regenerate,
    Edit(Question),
}

impl AskedAgain {
    /// What the `Again` line keeps of its question.
    fn rewind(&self) -> suzatary_conversations::secretary::store::Rewind {
        match self {
            AskedAgain::Regenerate => suzatary_conversations::secretary::store::Rewind::Regenerate,
            AskedAgain::Edit(_) => suzatary_conversations::secretary::store::Rewind::Edit,
        }
    }
}

/// What every line of one seal shares: its store, its writer and the bytes its keys are drawn
/// from.
struct Writer<'s> {
    genesis: Hash,
    actor: &'s Actor,
    entropy: &'s dyn Entropy,
}

impl Writer<'_> {
    /// `entry` as line `held` of `conversation`, resting on `deps`.
    fn line(
        &self,
        conversation: ConversationId,
        held: u32,
        entry: &Plain,
        deps: Vec<Hash>,
    ) -> Result<OwnLine, NotSealed> {
        let (line, keys) =
            LineEvent::write(conversation, self.actor.clone(), held, entry, self.entropy)?;
        self.own(line, &keys, deps)
    }

    /// `entry` as an edit's own question, line `held` of `conversation`, resting on its `Again`.
    fn edited(
        &self,
        conversation: ConversationId,
        held: u32,
        entry: &Plain,
        again: &OwnLine,
    ) -> Result<OwnLine, NotSealed> {
        let (line, keys) =
            LineEvent::edited(conversation, self.actor.clone(), held, entry, self.entropy)?;
        self.own(line, &keys, vec![*again.name()])
    }

    /// `entry` opening a conversation of its own: its id, and the line.
    fn opening(&self, entry: &Plain) -> Result<(ConversationId, OwnLine), NotSealed> {
        let (line, keys) = LineEvent::begin(self.actor.clone(), entry, self.entropy)?;
        Ok((line.begun_id(), self.own(line, &keys, Vec::new())?))
    }

    fn own(
        &self,
        line: LineEvent,
        keys: &[suzatary_memory::secretary::locked_text::TextKey],
        deps: Vec<Hash>,
    ) -> Result<OwnLine, NotSealed> {
        let change = prodrome_data::change::mk_change(self.genesis, deps, line)
            .map_err(|e| NotSealed::Change(e.to_string()))?;
        Ok(
            OwnLine::sealed(&Envelope::Change(change), keys).unwrap_or_else(|_| {
                unreachable!("a line this tab sealed reads back with the keys it sealed it under")
            }),
        )
    }
}

/// A topic's opening under `title`; none leaves it to the title job.
fn topic(title: Option<Title>, at: Datetime) -> Plain {
    Entry::Opened {
        at,
        title: Words::kept(title.map_or_else(String::new, String::from)),
        model: String::new(),
        kind: Kind::Topic,
    }
}

/// A person's question as a tab seals it.
#[derive(Debug, Clone)]
pub struct Question {
    pub text: String,
    pub references: Vec<suzatary_base::reference::Reference>,
    /// Each file as the uploads hold it, named as the person named it.
    pub attachments: Vec<suzatary_held::attachment::Attachment>,
    /// Where the person asks from: a device, or the box's terminal.
    pub seat: suzatary_signatures::signatures::Seat,
}

impl Question {
    fn said(self, at: Datetime, actor: &Actor) -> Plain {
        Entry::Said {
            at,
            turn: Spoken::person(self.text, self.references, self.attachments),
            by: Some(suzatary_inbox::secretary::stamp::Stamp::Actor(
                suzatary_inbox::secretary::stamp::Speaker::at(actor.as_str(), self.seat),
            )),
        }
    }
}

/// A conversation as a tab reads it: whole, or lacking lines its skeleton names.
#[derive(Debug, Clone)]
pub enum Whole {
    /// Read from every line, or why its lines are no conversation.
    Read(
        Result<
            std::sync::Arc<crate::secretary::transcript::Transcript>,
            suzatary_conversations::secretary::store::NotAConversation,
        >,
    ),
    /// This many of its lines are not held yet: a reading asks for them first.
    Lacking(usize),
}

/// Why a tab cannot seal a line now.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotSealed {
    #[error("the lines are not on this device yet, so nothing is written to them")]
    Unpulled,
    #[error("no conversation {0} on this device")]
    Unknown(ConversationId),
    #[error(
        "conversation {0} rests on a line this device has not pulled yet, so nothing is written to it"
    )]
    Unclosed(ConversationId),
    #[error(transparent)]
    Line(#[from] crate::secretary::line_event::NotALine),
    #[error("no change of the lines: {0}")]
    Change(String),
    #[error("the page drew {0}, which this device does not hold")]
    Unseen(Hash),
    #[error("the page drew no line of the conversation, so nothing is asked again")]
    Undrawn,
    #[error("the lines named hold no words, so nothing is erased")]
    Wordless,
}

/// Which conversations a move of the landed row moved: every one, where the row was reset or
/// heard a later epoch; else those with a line come or gone, or a key of their words given or
/// taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Moved {
    All,
    These(BTreeSet<ConversationId>),
}

impl Moved {
    /// This move, and the conversations `more` as moved too.
    fn and(self, more: BTreeSet<ConversationId>) -> Self {
        match self {
            Moved::All => Moved::All,
            Moved::These(mut ids) => {
                ids.extend(more);
                Moved::These(ids)
            }
        }
    }
}

/// What a record raised by [`HeldReplica::acted`] is refused as.
pub const LET_GO: &str = "the box refused it for good, and another tab of this device let it go";

/// What the device may let go of its own records; those let go as refused are kept as acted on, so
/// a tab still holding one as unsent never posts it again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Released {
    /// Every record let go, by print.
    pub prints: BTreeSet<String>,
    /// Those let go as refused, by name.
    pub refused: BTreeSet<Hash>,
}

/// A move of the rows: the frame that makes it, and what it moved.
#[derive(Debug, Clone)]
pub struct Took {
    /// What another replica takes to make the same move.
    pub frame: LineFrame,
    pub moved: Moved,
}

/// A skeleton's answer that does not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotAnAnswer {
    #[error("the answer names {0:?}, which is no object's name")]
    Name(String),
    #[error("the answer names the key {0:?}, which is no key's name")]
    Key(String),
    #[error(transparent)]
    Node(#[from] NotANode),
}

/// A husk the box answered in place of a line's print that this replica does not take.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotItsHusk {
    #[error("the box answered a husk for {0}, which names no line this replica reads")]
    Unknown(String),
    #[error("{0}: {1}")]
    Unread(String, prodrome_data::husk::NotAHusk),
    #[error("the box's husk for {0} is not the line its node says")]
    Header(String),
    #[error("the box answered a husk for {0}, whose words a live key this replica holds opens")]
    Opens(String),
}

impl HeldReplica {
    /// The skeleton's nodes the landed row reads.
    #[must_use]
    pub fn outlines(&self) -> &Outlines {
        &self.outlines
    }

    /// The skeleton's nodes beside the prints, each to read the other by.
    pub fn reading(&mut self) -> (&Outlines, &mut HeldLines) {
        (&self.outlines, &mut self.lines)
    }

    #[must_use]
    pub fn rows(&self) -> &LinePulling {
        &self.kept.rows
    }

    /// The replica as the device keeps it: the rows and the husks.
    #[must_use]
    pub fn kept(&self) -> &LineReplica {
        &self.kept
    }

    /// What this tab wrote, and how the box answered each.
    #[must_use]
    pub fn own(&self) -> &Writes<OwnLine> {
        &self.own
    }

    /// Whether the rows hold the line named `name`: the one test of a line the box took, whatever
    /// answer its own record carries (a post's answer may be lost after the box took it).
    #[must_use]
    pub fn holds(&self, name: &Hash) -> bool {
        self.kept.rows.holding().replica().read().holds(name)
    }

    /// [`Writes::seen`] beside the rows.
    #[must_use]
    pub fn seen(&self, name: &Hash) -> Seen {
        let landed = self.kept.rows.landed().replica().epoch();
        self.own.seen(name, |name| self.holds(name), landed)
    }

    /// The own writes the box does not hold and has not been let go (`Writes::held`), less each
    /// refusal the person acted on, which they have dealt with.
    #[must_use]
    pub fn held(&self) -> Vec<(&OwnLine, Standing)> {
        self.own
            .held()
            .into_iter()
            .filter(|(own, _)| !self.holds(own.name()))
            .filter(|(own, standing)| {
                !(matches!(standing, Standing::Refused { .. }) && self.acted.contains(own.name()))
            })
            .collect()
    }

    /// The own lines the box does not hold that rest on a line neither the rows nor another own line
    /// supplies, and the own lines that rest on those: a later epoch of the rows removed what they
    /// rest on, so the box can never take them as they are. A line whose parents the rows hold is
    /// not among them: its post may be on its way, and the box may take it. Nor is one the person or
    /// the device acted on. Each comes after those it rests on, and there are none until the rows
    /// hold all the box last spoke of.
    #[must_use]
    pub fn stranded(&self) -> Vec<Hash> {
        if !self.holds_all_said() {
            return Vec::new();
        }
        let holding = self.kept.rows.holding();
        let reading = holding.replica().read();
        let landed = self.kept.rows.landed().replica().epoch();
        self.own
            .stranded(|name| reading.holds(name), landed)
            .into_iter()
            .filter(|own| matches!(own, OwnLine::Line { .. }) && !self.acted.contains(own.name()))
            .map(|own| *own.name())
            .collect()
    }

    /// Each own line of conversation `id` the box does not hold, with the box's last ruling on it.
    /// A line refused for good, or resting on one, is ruled only while it gives the person words
    /// back or names an act, and they have not acted on it; one with neither is told and let go.
    #[must_use]
    pub fn rulings(&self, id: &ConversationId) -> Vec<(&OwnLine, Ruling)> {
        use suzatary_store::replica::writes::Refusal;
        let held_back: BTreeMap<&Hash, String> = self
            .own
            .refusals()
            .into_iter()
            .map(|(own, _, reason)| (own.name(), reason))
            .collect();
        self.own
            .iter()
            .filter(|own| own.node.conversation() == Some(id.as_str()))
            .filter(|own| !self.holds(own.node.name()))
            .filter_map(|own| {
                let name = own.node.name();
                let ruling = match held_back.get(name) {
                    Some(_) if self.acted.contains(name) => return None,
                    Some(why) => match own.node.words() {
                        Some(words) => Ruling::Refused {
                            why: why.clone(),
                            words: match (words, self.edit_of(&own.node)) {
                                (
                                    crate::secretary::own_line::Words::Question {
                                        text,
                                        references,
                                        attachments,
                                    },
                                    Some(question),
                                ) => crate::secretary::own_line::Words::Edit {
                                    question,
                                    text,
                                    references,
                                    attachments,
                                },
                                (words, _) => words,
                            },
                        },
                        None => Ruling::Declined {
                            why: why.clone(),
                            act: own.node.act()?,
                        },
                    },
                    None => match &own.answer {
                        Answer::Taken { .. } | Answer::LetGo => return None,
                        Answer::Unsent => Ruling::Unsent,
                        Answer::Refused { kind, reason } => match kind {
                            Refusal::Trust => Ruling::Trust,
                            Refusal::Later => Ruling::Later {
                                why: reason.clone(),
                            },
                            // `Writes::refusals` holds every refusal for good: none reaches here.
                            Refusal::Final | Refusal::Outdated => return None,
                        },
                    },
                };
                Some((&own.node, ruling))
            })
            .collect()
    }

    /// The lines of conversation `id` whose words the own line `own` erases, where it is an
    /// erasure: what its ruling is drawn on.
    #[must_use]
    pub fn erases(&self, own: &OwnLine, id: &ConversationId) -> Vec<Hash> {
        let OwnLine::Line { node, .. } = own else {
            return Vec::new();
        };
        let NodeHeader::Line {
            step: Step::Erased { keys },
            ..
        } = &node.given().header
        else {
            return Vec::new();
        };
        self.outlines
            .outlines()
            .filter(|(conversation, _)| *conversation == id)
            .filter_map(|(_, outline)| outline.as_ref().ok())
            .flat_map(|rounds| rounds.rounds().iter().flat_map(|round| round.turns.iter()))
            .map(|(_, line)| *line)
            .filter(|line| {
                self.slots_of(&[*line])
                    .is_ok_and(|slots| !slots.is_disjoint(keys))
            })
            .collect()
    }

    /// The question an own line edits, where it is an edit's own question: it rests on that edit's
    /// `Again` alone, held as the device's or in its rows.
    fn edit_of(&self, own: &OwnLine) -> Option<Hash> {
        let header = |name: &Hash| {
            self.own
                .iter()
                .find_map(|record| match &record.node {
                    OwnLine::Line { node, .. } if node.name() == name => {
                        Some(node.given().header.clone())
                    }
                    OwnLine::Line { .. } | OwnLine::Signature { .. } => None,
                })
                .or_else(|| self.outlines.node(name).map(|node| node.header.clone()))
        };
        let lines: Vec<crate::wire::lines::NodeHeader> = own
            .rests_on()
            .iter()
            .filter_map(header)
            .filter(|header| matches!(header, crate::wire::lines::NodeHeader::Line { .. }))
            .collect();
        let [
            crate::wire::lines::NodeHeader::Line {
                step:
                    crate::secretary::step::Step::Again {
                        question,
                        how: suzatary_conversations::secretary::store::Rewind::Edit,
                    },
                ..
            },
        ] = lines.as_slice()
        else {
            return None;
        };
        // It is given back plain only where the rows hold the question's line and no round holds
        // it; a question whose row has not landed is not judged gone by its absence.
        let in_a_round = self
            .outlines
            .outlines()
            .filter(|(id, _)| Some(id.as_str()) == own.conversation())
            .filter_map(|(_, outline)| outline.as_ref().ok())
            .any(|rounds| {
                rounds
                    .rounds()
                    .iter()
                    .any(|round| round.turns.iter().any(|(_, line)| line == question))
            });
        let gone = self.holds(question) && !in_a_round;
        (own.edits() && !gone).then_some(*question)
    }

    /// The conversations with an own line refused for good, beside the box's sentence for it, while
    /// a line of it still gives the person words back they have not acted on. A first look reads
    /// only a topic this device opened: a conversation the rows lack may not be pulled yet. After a
    /// whole pull, the rows lacking a conversation mean the box holds none of it (another device
    /// erased it), and any refused line of it counts.
    #[must_use]
    pub fn refused_topics(&self, seeking: Seeking) -> BTreeMap<ConversationId, String> {
        let mut topics: Vec<_> = self
            .own
            .refusals()
            .into_iter()
            .filter(|(own, _, _)| !self.holds(own.name()))
            .filter_map(|(own, _, why)| {
                let id = ConversationId::new(own.conversation()?).ok()?;
                Some((id, why, own.opens()))
            })
            .filter(|(id, _, opens)| match seeking {
                Seeking::First => *opens,
                Seeking::Pulled => *opens || self.outlines.frontier(id).is_none(),
            })
            .filter(|(id, _, _)| self.rulings(id).iter().any(|(_, ruling)| ruling.is_final()))
            .collect();
        // The sentence for a topic is its opening's where this device wrote it.
        topics.sort_by_key(|(_, _, opens)| *opens);
        topics.into_iter().map(|(id, why, _)| (id, why)).collect()
    }

    /// The person acted on the refusals of the own lines `names`, or the device let them go as
    /// refused: what it moved. A record this tab still holds as unsent or refused for now is raised
    /// to a refusal for good: never posted again, and what rests on it is held back with it.
    pub fn acted(&mut self, names: &BTreeSet<Hash>) -> Moved {
        use suzatary_store::replica::writes::Refusal;
        let mut touched = BTreeSet::new();
        let mut raised = Vec::new();
        for own in self.own.iter() {
            let name = own.node.name();
            if !names.contains(name) {
                continue;
            }
            let behind = matches!(
                own.answer,
                Answer::Unsent
                    | Answer::Refused {
                        kind: Refusal::Trust | Refusal::Later,
                        ..
                    }
            );
            if self.acted.insert(*name) || behind {
                touched.extend(
                    own.node
                        .conversation()
                        .and_then(|id| ConversationId::new(id).ok()),
                );
            }
            if behind {
                raised.push((
                    *name,
                    Answer::Refused {
                        kind: Refusal::Final,
                        reason: LET_GO.to_owned(),
                    },
                ));
            }
        }
        if raised.is_empty() {
            return Moved::These(touched);
        }
        let _ = self.own.answered(raised);
        self.moving(|_| ()).1.and(touched)
    }

    /// The lines `sealing` is over the conversation as it reads now, the one it is named by first.
    /// None is held: [`Self::writing`] says what keeping them moves, and [`Self::take_own`] takes it.
    ///
    /// # Errors
    /// What the tab does not hold of the conversation, or a word no line can carry.
    pub fn seal(
        &self,
        sealing: Sealing,
        at: Datetime,
        actor: &Actor,
        entropy: &dyn Entropy,
    ) -> Result<Vec<OwnLine>, NotSealed> {
        let genesis = self
            .kept
            .rows
            .landed()
            .replica()
            .read()
            .word()
            .and_then(|word| word.geneses.first().copied())
            .ok_or(NotSealed::Unpulled)?;
        let writer = Writer {
            genesis,
            actor,
            entropy,
        };
        let onto = |conversation: ConversationId, entry: Plain| {
            let (deps, held) = self.heads(&conversation)?;
            writer.line(conversation, held, &entry, deps)
        };
        Ok(match sealing {
            Sealing::Rename {
                conversation,
                title,
            } => vec![onto(
                conversation,
                Entry::Titled {
                    at,
                    title: Words::kept(title),
                    by: Namer::Person {
                        actor: actor.as_str().to_owned(),
                    },
                },
            )?],
            Sealing::Say {
                conversation,
                question,
            } => vec![onto(conversation, question.said(at, actor))?],
            Sealing::Stop { conversation } => vec![onto(
                conversation,
                Entry::Stopped {
                    at,
                    by: actor.as_str().to_owned(),
                },
            )?],
            Sealing::Erase {
                conversation,
                lines,
            } => vec![onto(
                conversation,
                Entry::Erased {
                    at,
                    keys: self.slots_of(lines.as_slice())?,
                    erasure: Erasure::Asked { by: actor.clone() },
                },
            )?],
            Sealing::Again {
                conversation,
                question,
                how,
                seen,
            } => self.again(&writer, conversation, (question, how), &seen, at)?,
            Sealing::Open { title } => vec![writer.opening(&topic(title, at))?.1],
            Sealing::SetUp { template, title } => vec![
                writer
                    .opening(&Entry::SetUp {
                        at,
                        title: Words::kept(suzatary_connect::connect::called(&title)),
                        template,
                    })?
                    .1,
            ],
        })
    }

    /// The moves of keeping `lines`, read, not taken: each line unsent, and every own write the box
    /// has not taken that they rest on.
    #[must_use]
    pub fn writing(&self, lines: Vec<OwnLine>) -> Vec<Own<OwnLine>> {
        let mut owned = self.own.writing(lines);
        owned.extend(self.rested_on(&owned));
        owned
    }

    /// The key of every slot the lines `named` hold, each by the key it was first sealed under: what
    /// an erasure of them names.
    fn slots_of(&self, named: &[Hash]) -> Result<BTreeSet<KeyName>, NotSealed> {
        let mut slots = BTreeSet::new();
        for name in named {
            let unseen = || NotSealed::Unseen(*name);
            let Some(NodeHeader::Line { keys, step, .. }) =
                self.outlines.node(name).map(|node| &node.header)
            else {
                return Err(unseen());
            };
            if let Step::Resealed { of, .. } = step {
                slots.insert(of.clone());
            } else {
                for key in keys {
                    slots.insert(KeyName::new(key.as_str()).map_err(|_| unseen())?);
                }
            }
        }
        if slots.is_empty() {
            return Err(NotSealed::Wordless);
        }
        Ok(slots)
    }

    /// The lines of `question` asked again `how` in `conversation`: the `Again` over the
    /// conversation's heads, and for an edit the new question, the line after it, over it alone.
    fn again(
        &self,
        writer: &Writer<'_>,
        conversation: ConversationId,
        (question, how): (Hash, AskedAgain),
        seen: &[Hash],
        at: Datetime,
    ) -> Result<Vec<OwnLine>, NotSealed> {
        let (_, held) = self.heads(&conversation)?;
        let deps = self.seen_heads(seen)?;
        let entry = Entry::Again {
            at,
            question,
            how: how.rewind(),
            by: writer.actor.as_str().to_owned(),
        };
        let again = writer.line(conversation.clone(), held, &entry, deps)?;
        Ok(match how {
            AskedAgain::Regenerate => vec![again],
            AskedAgain::Edit(asked) => {
                let said = writer.edited(
                    conversation,
                    held + 1,
                    &asked.said(at, writer.actor),
                    &again,
                )?;
                vec![again, said]
            }
        })
    }

    /// Every own write the box has not taken that `owned` rests on, near or far, as it is held:
    /// kept again with the writes that rest on it, so no kept line rests on a record the device no
    /// longer keeps. One let go as refused is kept as refused for good, so it is never posted
    /// again.
    fn rested_on(&self, owned: &[Own<OwnLine>]) -> Vec<Own<OwnLine>> {
        let by: BTreeMap<&Hash, &Own<OwnLine>> =
            self.own.iter().map(|own| (own.node.name(), own)).collect();
        let written: BTreeSet<&Hash> = owned.iter().map(|own| own.node.name()).collect();
        // Taken, by its answer or by the rows, which hold a line whose answer was lost.
        let taken = |own: &&Own<OwnLine>| {
            matches!(own.answer, Answer::Taken { .. }) || self.holds(own.node.name())
        };
        let kept =
            |name: &&Hash| !written.contains(name) && by.get(name).is_some_and(|own| !taken(own));
        reach(
            owned
                .iter()
                .flat_map(|own| own.node.rests_on())
                .filter(kept),
            |&name| {
                let own = by.get(name).into_iter();
                own.flat_map(|own| own.node.rests_on()).filter(kept)
            },
        )
        .into_iter()
        .filter_map(|name| by.get(name))
        .map(|own| (*own).clone())
        .collect()
    }

    /// The lines of `seen` no other line of it rests on, near or far: what a line resting on the
    /// lines a page drew rests on.
    fn seen_heads(&self, seen: &[Hash]) -> Result<Vec<Hash>, NotSealed> {
        if seen.is_empty() {
            return Err(NotSealed::Undrawn);
        }
        if let Some(unseen) = seen.iter().find(|name| self.outlines.node(name).is_none()) {
            return Err(NotSealed::Unseen(*unseen));
        }
        let parents = |name: &Hash| {
            let node = self.outlines.node(name).into_iter();
            node.flat_map(|node| &node.parents)
                .filter_map(|parent| Hash::new(parent.clone()).ok())
        };
        let beneath = reach(seen.iter().flat_map(parents), parents);
        let heads: BTreeSet<Hash> = seen
            .iter()
            .filter(|name| !beneath.contains(*name))
            .copied()
            .collect();
        Ok(heads.into_iter().collect())
    }

    /// The files of the person's turn on line `question` of `conversation`, as it holds them.
    pub fn files_of(
        &mut self,
        conversation: &ConversationId,
        question: &Hash,
    ) -> Option<Vec<suzatary_held::attachment::Attachment>> {
        let Some(Whole::Read(Ok(read))) = self.transcript(conversation) else {
            return None;
        };
        let written = read
            .lines()
            .iter()
            .find(|written| written.name == *question)?;
        let Entry::Said {
            turn: suzatary_conversations::secretary::model::Turn::Person { attachments, .. },
            ..
        } = &written.entry
        else {
            return None;
        };
        Some(attachments.clone())
    }

    /// The heads of `conversation` among the lines read, own lines included, and how many lines
    /// it holds: defined only where every name a line of it rests on is read, since a line that
    /// lies beneath an unread one may look like a head.
    fn heads(&self, conversation: &ConversationId) -> Result<(Vec<Hash>, u32), NotSealed> {
        match self.outlines.frontier(conversation) {
            None => Err(NotSealed::Unknown(conversation.clone())),
            Some(Frontier::Open(_)) => Err(NotSealed::Unclosed(conversation.clone())),
            Some(Frontier::Closed { heads, lines }) => Ok((
                heads.iter().copied().collect(),
                u32::try_from(lines).unwrap_or(u32::MAX),
            )),
        }
    }

    /// `owned` taken, whoever made it: another tab's writes, or the device's own read back; each
    /// line's print held. What moved, and how many of `owned` were new here or raised an answer.
    pub fn take_own(&mut self, owned: &[Own<OwnLine>]) -> (Moved, usize) {
        let fresh = self.own.moves(owned);
        let prints: Vec<(Hash, Vec<u8>)> = owned
            .iter()
            .filter(|own| matches!(own.node, OwnLine::Line { .. }))
            .map(|own| (*own.node.name(), own.node.print().as_bytes().to_vec()))
            .collect();
        self.written.extend(prints.iter().map(|(name, _)| *name));
        self.lines.hold(prints, &[]);
        self.own.apply(owned);
        (self.moving(|_| ()).1, fresh)
    }

    /// Each question written on this device that the box has still to answer.
    #[must_use]
    pub fn unanswered(&self) -> Vec<Hash> {
        let owed = self.written.iter().filter(|name| self.outlines.owed(name));
        owed.copied().collect()
    }

    /// A move of the own writes made by `step`: what it joined in, and what it moved, the
    /// conversations of those among them included: a box's answer to a line changes what the
    /// conversation says of it (its ruling) while it changes no line the outlines hold.
    pub fn answer_own(
        &mut self,
        step: impl FnOnce(&mut Writes<OwnLine>) -> Vec<Own<OwnLine>>,
    ) -> (Vec<Own<OwnLine>>, Moved) {
        let owned = step(&mut self.own);
        let answered = owned
            .iter()
            .filter_map(|own| own.node.conversation())
            .filter_map(|id| ConversationId::new(id).ok())
            .collect();
        let moved = self.moving(|_| ()).1.and(answered);
        (owned, moved)
    }

    /// Each own write the box took, by its answer or by the rows (a post's answer may be lost),
    /// beside whether its record may go: once the landed rows are the box's later word on it, or,
    /// for a line, hold each of its keys that the box has not retired, since the record is the one
    /// other place they are kept; a signature's at once.
    #[must_use]
    pub fn own_taken(&self) -> Vec<(&OwnLine, bool)> {
        let landed = self.kept.rows.landed();
        let epoch = landed.replica().epoch();
        let keys = landed.keys();
        // A key an erasure or a reseal retired is never served again: its record need not wait.
        let retired = LazyCell::new(|| self.outlines.retired(&self.pending(), &|_| true));
        self.own
            .iter()
            .filter(|own| matches!(own.answer, Answer::Taken { .. }) || self.holds(own.node.name()))
            .map(|own| {
                let free = own.answer.over(epoch)
                    || match &own.node {
                        OwnLine::Line { keys: opens, .. } => opens
                            .iter()
                            .all(|(name, _)| keys.holds(name) || retired.contains(name)),
                        OwnLine::Signature { .. } => true,
                    };
                (&own.node, free)
            })
            .collect()
    }

    /// Every own record the device may let go, by its print, `told` naming the refusals the person
    /// was told of: a taken one whose keys the device holds elsewhere; a refused one the rows hold
    /// all the same; a refused one that gives the person words back once they acted on them, one
    /// that gives neither words nor an act (a signature) once told, and any the device let go as refused before. None of these while
    /// an own record still held back rests on it: letting the parent go would leave the child
    /// posted for ever.
    #[must_use]
    pub fn releasable(&self, told: &BTreeSet<String>) -> Released {
        let refused: BTreeMap<&Hash, &OwnLine> = self
            .own
            .refusals()
            .into_iter()
            .map(|(own, _, _)| (own.name(), own))
            .collect();
        let mut going: BTreeSet<&Hash> = refused
            .iter()
            .filter(|(name, own)| {
                self.holds(name)
                    || self.acted.contains(*name)
                    || (own.words().is_none() && own.act().is_none() && told.contains(own.print()))
            })
            .map(|(name, _)| *name)
            .collect();
        loop {
            let blocked: Vec<&Hash> = going
                .iter()
                .copied()
                .filter(|parent| {
                    refused.iter().any(|(child, own)| {
                        !going.contains(child) && own.rests_on().contains(*parent)
                    })
                })
                .collect();
            if blocked.is_empty() {
                break;
            }
            for name in blocked {
                going.remove(name);
            }
        }
        Released {
            prints: self
                .own_taken()
                .into_iter()
                .filter(|(_, free)| *free)
                .map(|(own, _)| own.print().to_owned())
                .chain(going.iter().map(|name| refused[name].print().to_owned()))
                .collect(),
            refused: going
                .into_iter()
                .filter(|name| !self.holds(name))
                .copied()
                .collect(),
        }
    }

    /// The own writes the box has not taken and may take, beside what is held, landed or not, in
    /// posts that each fit `fit` by the bytes `weight` gives a line, each line beside its signatures.
    #[must_use]
    pub fn unsent(
        &self,
        fit: suzatary_store::replica::writes::Fit,
        weight: impl Fn(&OwnLine) -> usize,
    ) -> Vec<Vec<&OwnLine>> {
        let holding = self.kept.rows.holding();
        let reading = holding.replica().read();
        self.own
            .pieces(|name| reading.holds(name), OwnLine::role, fit, weight)
    }

    /// The own lines no signature written here covers.
    #[must_use]
    pub fn unsigned(&self) -> Vec<&OwnLine> {
        let holding = self.kept.rows.holding();
        let reading = holding.replica().read();
        self.own.unsigned(|name| reading.holds(name), OwnLine::role)
    }

    /// The box's answers to the post of the own writes `posted` ([`Writes::answered_post`]).
    pub fn answered(
        &mut self,
        posted: &BTreeMap<Hash, u32>,
        answers: Vec<(Hash, Answer)>,
    ) -> (Vec<Own<OwnLine>>, Moved) {
        self.answer_own(|own| own.answered_post(posted, answers))
    }

    /// The piece the box answered, `answer` heard at `fetched_at` with the keys `keys`, kept
    /// beside the landed row; it brings no line to the outlines. Its keys open from now, as its
    /// lines' words are asked for from now. The answer's own `keys` are not read: `keys` is what
    /// the piece holds. Heads the answer leaves unsaid are those of what is held now.
    ///
    /// # Errors
    /// Nothing is kept on a refusal.
    pub fn piece(
        &mut self,
        answer: SkeletonPayload,
        keys: KeyRing,
        fetched_at: u64,
    ) -> Result<LineDelta, NotAnAnswer> {
        let SkeletonPayload {
            heads,
            geneses,
            epoch,
            nodes,
            since,
            frontier,
            ..
        } = answer;
        let heads = match heads {
            Heads::Held => self.kept.rows.holding().replica().read().heads(),
            Heads::These { heads } => names(heads)?,
        };
        let said = Said {
            heads,
            geneses: names(geneses)?,
            epoch,
            nodes: nodes
                .into_iter()
                .map(Parsed::of)
                .collect::<Result<_, _>>()?,
            since,
            digest: name(frontier.digest)?,
            count: u64::try_from(frontier.count).unwrap_or(u64::MAX),
        };
        let delta = self.kept.rows.piece(said, keys, fetched_at);
        self.rekey();
        Ok(delta)
    }

    /// Whether every head the box last spoke of is landed. Each conversation has a head of its
    /// own, so the rows then hold some of every conversation the box held.
    #[must_use]
    pub fn holds_all_said(&self) -> bool {
        let read = self.kept.rows.landed().replica().read();
        read.word().is_some_and(|word| !read.behind(&word.heads))
    }

    /// The pending pieces landed.
    pub fn land(&mut self) -> Took {
        self.took(LinePulling::land)
    }

    /// Every row reset, in the generation after both: a later epoch overtook what is held. An own
    /// line the rows held was taken, and is known as taken before they go. The prints go with the
    /// keys, but for own lines', so no line is read before the box answers for it again.
    pub fn start_over(&mut self) -> Took {
        let holding = self.kept.rows.holding();
        let reading = holding.replica().read();
        let proven = self
            .own
            .proven(|name| reading.holds(name), holding.replica().epoch());
        self.own.answered(proven);
        let own: BTreeSet<&Hash> = self.own.iter().map(|line| line.node.name()).collect();
        let prints: Vec<Hash> = self
            .lines
            .names()
            .filter(|name| !own.contains(name))
            .copied()
            .collect();
        self.lines.hold(Vec::new(), &prints);
        self.took(LinePulling::start_over)
    }

    /// The keys `gone` let go, from every row, and every line the rows read each key of whose words
    /// is then let go kept as its husk.
    pub fn forget(&mut self, gone: BTreeSet<KeyName>) -> Took {
        let (delta, moved) = self.moving(|rows| rows.forget(gone));
        let names = self.bare();
        let husked: Vec<Husked> = self
            .lines
            .husk(&names)
            .into_iter()
            .map(|(name, parents, husk)| Husked {
                name,
                parents,
                husk,
            })
            .collect();
        for husked in &husked {
            self.kept.husks.insert(husked.name, husked.clone());
        }
        Took {
            frame: LineFrame { delta, husked },
            moved,
        }
    }

    /// The name of every line the rows read, landed or in a pull's pieces, held as a print with
    /// words each key of which no row holds. A line a slot of which still opens is kept whole.
    #[must_use]
    pub fn bare(&self) -> BTreeSet<Hash> {
        let ring = self.ring();
        let pending: BTreeSet<Hash> = self.pending().iter().map(|n| *n.name()).collect();
        self.lines
            .bare(|key| ring.holds(key))
            .into_iter()
            .filter(|name| self.outlines.holds(name) || pending.contains(name))
            .collect()
    }

    /// A whole pull of the skeleton landed, each piece `ask` answers from the frontier named
    /// (`""` first).
    pub fn pulled<E: From<NotAnAnswer>>(
        mut ask: impl FnMut(&str) -> Result<SkeletonPayload, E>,
    ) -> Result<Self, E> {
        let mut replica = Self::default();
        let mut since = String::new();
        loop {
            let piece = ask(&since)?;
            let (rest, frontier) = (piece.rest, piece.frontier.digest.clone());
            let keys = piece
                .keys
                .iter()
                .map(|(name, key)| {
                    Ok((
                        KeyName::new(name.clone()).map_err(|_| NotAnAnswer::Key(name.clone()))?,
                        key.clone(),
                    ))
                })
                .collect::<Result<_, NotAnAnswer>>()?;
            replica.piece(piece, KeyRing::of(&keys), 0)?;
            if rest == 0 {
                let _ = replica.land();
                return Ok(replica);
            }
            since = frontier;
        }
    }

    /// A content answer taken: each literal held, each husk taken in its place.
    pub fn take(&mut self, content: Vec<crate::wire::lines::Content>) -> Result<Took, NotItsHusk> {
        let (mut prints, mut husks) = (Vec::new(), Vec::new());
        for object in content {
            match object {
                crate::wire::lines::Content::Literal { hash, literal } => {
                    prints.push((
                        Hash::new(hash.clone()).map_err(|_| NotItsHusk::Unknown(hash))?,
                        literal.into_bytes(),
                    ));
                }
                crate::wire::lines::Content::Husk { hash, husk } => {
                    husks.push((
                        Hash::new(hash.clone()).map_err(|_| NotItsHusk::Unknown(hash))?,
                        husk,
                    ));
                }
            }
        }
        self.lines.hold(prints, &[]);
        self.take_husks(husks)
    }

    /// The husks the box answered, each kept where it is its node's line and no live key held opens
    /// it; else none is kept.
    pub fn take_husks(&mut self, given: Vec<(Hash, String)>) -> Result<Took, NotItsHusk> {
        let pending = self.pending();
        let ring = self.kept.rows.holding().keys().clone();
        // A key still held may be dead already, retired by a line held or a reseal the rows
        // read, and waiting on its purge, which fetches the lines naming it first.
        let dead = self.dead(&pending, &|key| ring.holds(key));
        let husked = given
            .into_iter()
            .map(|(name, text)| {
                let shown = name.to_hex();
                let node = self
                    .outlines
                    .node(&name)
                    .or_else(|| {
                        pending
                            .iter()
                            .map(Parsed::given)
                            .find(|node| node.hash == shown)
                    })
                    .ok_or_else(|| NotItsHusk::Unknown(shown.clone()))?;
                let husk =
                    prodrome_data::husk::Husk::<crate::secretary::line_event::LineEvent>::read(
                        &text,
                    )
                    .map_err(|e| NotItsHusk::Unread(shown.clone(), e))?;
                if crate::secretary::line_form::line_header(husk.event()) != node.header {
                    return Err(NotItsHusk::Header(shown));
                }
                if husk.opens(|key| ring.holds(key) && !dead.contains(key)) {
                    return Err(NotItsHusk::Opens(shown));
                }
                let parents = node
                    .parents
                    .iter()
                    .map(|parent| Hash::new(parent.clone()))
                    .collect::<Result<_, _>>()
                    .map_err(|_| NotItsHusk::Header(shown))?;
                Ok(Husked {
                    name,
                    parents,
                    husk,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.husked(husked.iter().cloned());
        let moved = Moved::These(
            husked
                .iter()
                .map(|h| h.husk.event().conversation().clone())
                .collect(),
        );
        // No row moves: the frame's delta forgets nothing, and its husks are the move.
        Ok(Took {
            frame: LineFrame {
                delta: LineDelta::Forgot(BTreeSet::new()),
                husked,
            },
            moved,
        })
    }

    /// `frame` taken: another tab's, or one read back from the log.
    pub fn apply(&mut self, frame: &LineFrame) -> Moved {
        let moved = self.moving(|rows| rows.apply(&frame.delta)).1;
        self.husked(frame.husked.iter().cloned());
        moved
    }

    /// The replica replaced by `kept`, as a warm load reads it; the prints are kept, and each of
    /// its husks stands in place of its line's print.
    pub fn load(&mut self, kept: LineReplica) -> Moved {
        let LineReplica { rows, husks } = kept;
        let moved = self.moving(|held| *held = rows).1;
        self.kept.husks = BTreeMap::new();
        self.husked(husks.into_values());
        moved
    }

    fn husked(&mut self, husks: impl IntoIterator<Item = Husked>) {
        let husks: Vec<Husked> = husks.into_iter().collect();
        self.lines.hold_husks(
            husks
                .iter()
                .map(|h| (h.name, h.parents.clone(), h.husk.clone()))
                .collect(),
        );
        self.kept
            .husks
            .extend(husks.into_iter().map(|h| (h.name, h)));
    }

    fn took(&mut self, step: impl FnOnce(&mut LinePulling) -> LineDelta) -> Took {
        let (delta, moved) = self.moving(step);
        Took {
            frame: LineFrame {
                delta,
                husked: Vec::new(),
            },
            moved,
        }
    }

    /// Every key that opens a line's words: the landed row's and the pieces', since a line's
    /// words are asked for before its piece lands, and [`Self::own_keys`].
    fn ring(&self) -> KeyRing {
        let landed = self.kept.rows.landed().keys().clone();
        let rows = landed.union(self.kept.rows.holding().keys());
        let own = self.own_keys(&rows);
        rows.union(&own)
    }

    /// The print fold told [`Self::ring`]. The names whose keys came or went.
    fn rekey(&mut self) -> BTreeSet<KeyName> {
        let ring = self.ring();
        self.lines.rekey(ring)
    }

    /// The keys of every own line that `held` lacks, less each a line held kills (an erasure, a
    /// reseal), as a landed key is let go. An own line's keys open its words after the box took it
    /// too, since the rows may never hold the key.
    fn own_keys(&self, held: &KeyRing) -> KeyRing {
        let keys = self.own_ring();
        let already: BTreeSet<KeyName> = keys
            .iter()
            .map(|(name, _)| name.clone())
            .filter(|name| held.holds(name))
            .collect();
        let keys = keys.without(&already);
        if keys.is_empty() {
            return keys;
        }
        let dead = self.dead(&self.pending(), &|name| keys.holds(name));
        keys.without(&dead).without(&self.killed)
    }

    /// The keys of every own line the box has not had a later word on.
    fn own_ring(&self) -> KeyRing {
        let landed = self.kept.rows.landed().replica().epoch();
        self.own.iter().filter(|own| !own.answer.over(landed)).fold(
            KeyRing::default(),
            |ring, own| match &own.node {
                OwnLine::Line { keys, .. } => ring.union(keys),
                OwnLine::Signature { .. } => ring,
            },
        )
    }

    /// The keys `holds` admits that are dead: what a line held kills, and what the box's rule
    /// retires over the skeleton the tab holds with `beside`, an erasure whose content it never
    /// fetched included.
    fn dead(&self, beside: &[Parsed], holds: &dyn Fn(&KeyName) -> bool) -> BTreeSet<KeyName> {
        let mut dead = self.lines.dead(holds);
        dead.extend(self.outlines.retired(beside, holds));
        dead
    }

    /// `step` taken, and the readings told the landed row it leaves.
    fn moving<A>(&mut self, step: impl FnOnce(&mut LinePulling) -> A) -> (A, Moved) {
        let opens = self.own_ring();
        if !opens.is_empty() {
            let dead = self.dead(&self.pending(), &|name| opens.holds(name));
            self.killed.extend(dead);
        }
        let landed = self.kept.rows.landed();
        let was = (landed.generation(), landed.replica().epoch());
        let taken = step(&mut self.kept.rows);
        let landed = self.kept.rows.landed();
        let reading = landed.replica().read();
        let mut own: BTreeMap<&Hash, &Parsed> = BTreeMap::new();
        for line in self.own.believed(
            |name| reading.holds(name),
            landed.replica().epoch(),
            reading.gone(),
        ) {
            if let OwnLine::Line { node, .. } = line {
                own.insert(node.name(), node);
            }
        }
        let came: Vec<Parsed> = reading
            .nodes()
            .chain(own.values().copied())
            .filter(|node| !self.outlines.holds(node.name()))
            .cloned()
            .collect();
        let went: Vec<Hash> = self
            .outlines
            .names()
            .filter(|name| !reading.holds(name) && !own.contains_key(name))
            .copied()
            .collect();
        // An own line the reading no longer stands on (refused, or resting on a refusal) is let go
        // of the prints too, which every transcript reads: its record still holds its words.
        let fallen: Vec<Hash> = self
            .own
            .iter()
            .map(|line| line.node.name())
            .filter(|name| !reading.holds(name) && !own.contains_key(name))
            .filter(|name| self.lines.holds(name))
            .copied()
            .collect();
        if !fallen.is_empty() {
            self.lines.hold(Vec::new(), &fallen);
        }
        let mut touched = if came.is_empty() && went.is_empty() {
            BTreeSet::new()
        } else {
            self.outlines.hold(came, &went)
        };
        let same = (landed.generation(), landed.replica().epoch()) == was;
        // After the outline holds what landed, so an erasure that came retires an own line's key.
        let rekeyed = self.rekey();
        touched.extend(self.outlines.naming(&rekeyed));
        let moved = if same {
            Moved::These(touched)
        } else {
            Moved::All
        };
        (taken, moved)
    }
}

fn name(text: String) -> Result<Hash, NotAnAnswer> {
    Hash::new(text.clone()).map_err(|_| NotAnAnswer::Name(text))
}

fn names(texts: Vec<String>) -> Result<BTreeSet<Hash>, NotAnAnswer> {
    texts.into_iter().map(name).collect()
}
/// The origin's storage quota as the browser says it, or nothing where it does not say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quota {
    Unknown,
    Known(u64),
}

impl Quota {
    /// The live store is about 54 MB, so 256 MiB holds it whole with room to grow, and a tenth of
    /// the quota leaves the rest of the origin's storage to the chains, the blocks and the shell.
    pub const MOST: usize = 256 * 1024 * 1024;
    pub const UNKNOWN: usize = 64 * 1024 * 1024;

    /// How many bytes of the lines' content the device keeps.
    #[must_use]
    pub fn budget(self) -> usize {
        match self {
            Quota::Unknown => Self::UNKNOWN,
            Quota::Known(bytes) => {
                usize::try_from(bytes / 10).map_or(Self::MOST, |b| b.min(Self::MOST))
            }
        }
    }
}

/// What a device keeps of the lines' content, and what of the plan the prints held lack.
pub struct Plan<'r> {
    pub keep: BTreeSet<&'r Hash>,
    /// The nodes of the plan whose print is not held, newest conversation first.
    pub ahead: Vec<&'r SkeletonNode>,
}

impl HeldReplica {
    /// Every node `scope` reads, of the landed row and of a pull's pieces not landed yet, whose
    /// print is not held, as it was given.
    /// Under [`Scope::Titles`], the rows of the landed row's conversations alone, each as far as
    /// the words held say which lines it reads.
    pub fn lacking(&mut self, scope: &Scope) -> Vec<SkeletonNode> {
        let nodes = match scope {
            Scope::Nodes(nodes) => nodes,
            Scope::Titles => {
                let mut lacking = BTreeSet::new();
                self.listed(|_, read| {
                    if let Ok((_, Row::Lacking(names))) = read {
                        lacking.extend(names);
                    }
                });
                return lacking
                    .iter()
                    .filter_map(|name| self.outlines.node(name))
                    .cloned()
                    .collect();
            }
        };
        let pending = self.pending();
        let given: BTreeMap<&Hash, &SkeletonNode> = pending
            .iter()
            .map(|node| (node.name(), node.given()))
            .collect();
        self.outlines
            .scope(nodes, &pending)
            .into_iter()
            .filter(|name| !self.lines.holds(name))
            .filter_map(|name| {
                self.outlines
                    .node(name)
                    .or_else(|| given.get(name).copied())
            })
            .cloned()
            .collect()
    }

    /// Every key held, landed or in a pull's pieces, that is dead: one the prints held name as
    /// erased, one the box's rule retires over the landed row and the pieces, or one in `told`
    /// (what the box's pull says an erasure names). What a purge forgets; the compaction after it
    /// forgets every block recorded under one of them ([`HeldLines::keeps`]).
    pub fn owed(&mut self, told: &BTreeSet<KeyName>) -> BTreeSet<KeyName> {
        let holding = self.kept.rows.holding().into_owned();
        let ring = holding.keys();
        let pending = self.pending();
        let mut dead = self.dead(&pending, &|key| ring.holds(key));
        dead.extend(told.iter().cloned());
        ring.iter()
            .map(|(name, _)| name)
            .filter(|name| dead.contains(*name))
            .cloned()
            .collect()
    }

    /// Conversation `id` read as its transcript, from every line its skeleton names: a tab that
    /// holds a window of it reads nothing and is told how many lines it lacks. `None` for a
    /// conversation the tab does not hold.
    pub fn transcript(&mut self, id: &ConversationId) -> Option<Whole> {
        let lacking = self
            .lacking(&Scope::Nodes(Nodes::Conversations(BTreeSet::from([
                id.clone()
            ]))))
            .len();
        if lacking > 0 {
            return Some(Whole::Lacking(lacking));
        }
        self.lines.transcript(id).map(Whole::Read)
    }

    /// The conversations whose answer is being written, from the outline alone: no print is read.
    /// One whose lines are no conversation is not among them.
    pub fn answering(&self) -> impl Iterator<Item = &ConversationId> {
        self.outlines
            .outlines()
            .filter(|(_, outline)| {
                outline
                    .as_ref()
                    .is_ok_and(|rounds| rounds.answer() == AnswerState::Writing)
            })
            .map(|(id, _)| id)
    }

    /// Each conversation of the landed row by id, with its row as the prints held read it
    /// ([`row::read`]), or why its lines are no conversation; a row that lacks lines names those
    /// it lacks.
    pub fn listed<A>(
        &mut self,
        mut each: impl FnMut(&ConversationId, Result<(&Rounds, Row), &NotAConversation>) -> A,
    ) -> Vec<A> {
        let lines = &mut self.lines;
        let mut out = Vec::new();
        for (id, outline) in self.outlines.outlines() {
            let read = outline.as_ref().map(|rounds| {
                let row = match row::read(rounds, |step, objects| {
                    lines.part(id, Part::Row(step), objects)
                }) {
                    Row::Lacking(names) => Row::Lacking(
                        names
                            .into_iter()
                            .filter(|name| !lines.holds(name))
                            .collect(),
                    ),
                    read @ (Row::Read(_) | Row::Unread) => read,
                };
                (rounds, row)
            });
            out.push(each(id, read));
        }
        out
    }

    /// Each conversation of the landed row whose every line, and every node they rest on, is
    /// held, read as its transcript ([`HeldReplica::transcript`]), by id; beside them how many
    /// conversations the landed row names. What a search over the words held reads.
    pub fn held_whole(
        &mut self,
    ) -> (
        Vec<Result<std::sync::Arc<crate::secretary::transcript::Transcript>, NotAConversation>>,
        usize,
    ) {
        // A conversation with a line not held is passed over before its closure is walked.
        let short: BTreeSet<String> = self
            .lacking(&Scope::Nodes(Nodes::Whole))
            .into_iter()
            .filter_map(|node| match node.header {
                crate::wire::lines::NodeHeader::Line { conversation, .. } => Some(conversation),
                crate::wire::lines::NodeHeader::Structure { .. } => None,
            })
            .collect();
        let ids: Vec<ConversationId> = self.outlines.outlines().map(|(id, _)| id.clone()).collect();
        let read = ids
            .iter()
            .filter(|id| !short.contains(id.as_str()))
            .filter_map(|id| match self.transcript(id)? {
                Whole::Read(read) => Some(read),
                Whole::Lacking(_) => None,
            })
            .collect();
        (read, ids.len())
    }

    /// The nodes a pull's pieces read that the landed row's readings do not hold.
    fn pending(&self) -> Vec<Parsed> {
        self.kept
            .rows
            .pending()
            .replica()
            .read()
            .nodes()
            .filter(|node| !self.outlines.holds(node.name()))
            .cloned()
            .collect()
    }

    /// The plan of the skeleton held within the budget of `quota`, beside the prints held.
    #[must_use]
    pub fn plan(&self, quota: Quota) -> Plan<'_> {
        let planned = self.outlines.plan(quota.budget());
        let ahead = planned
            .iter()
            .filter(|name| !self.lines.holds(name))
            .filter_map(|name| self.outlines.node(name))
            .collect();
        let held = self.lines.names().filter(|name| self.outlines.holds(name));
        Plan {
            keep: planned.into_iter().chain(held).collect(),
            ahead,
        }
    }
}
