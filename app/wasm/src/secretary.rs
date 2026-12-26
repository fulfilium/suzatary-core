//! The secretary's readings a page takes from its replicas, so a page reads what the box would
//! answer for the same objects. A conversation's reading takes the inbox's class by reference:
//! its objects are already in the module, and nothing crosses again.

use crate::asks::Asks;
use crate::topics::TopicReading;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use suzatary_base::conversation_id::DEFAULT;

use crate::pulls::Puller;
use prodrome_dag::dag::{Absent, Unread};
use prodrome_data::event::Hash;
use prodrome_data::instant::datetime_of;
use prodrome_wasm_exports::wire::parse_instant;
use suzatary_api::query;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::offsets::Offset;
use suzatary_base::reference::Reference;
use suzatary_conversations::secretary::store::Stored;
use suzatary_inbox::secretary::executor::{Verdict, verdict};
use suzatary_inbox::secretary::inbox::Fold;
use suzatary_lines::secretary::held_lines::{Admitted, Part};
use suzatary_lines::secretary::held_replica::HeldReplica;
use suzatary_lines::secretary::held_replica::Quota;
use suzatary_lines::secretary::held_replica::Ruling;
use suzatary_lines::secretary::held_replica::Seeking;
use suzatary_lines::secretary::held_replica::Whole;
use suzatary_lines::secretary::outlines::{Nodes, Scope};
use suzatary_lines::wire::lines::{NodeHeader, SkeletonNode, SkeletonScope};
use suzatary_memory::secretary::copied::Copied;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_topics::secretary::readings::{self, DEFAULT_TURN_WINDOW, Dress, Window};
use suzatary_topics::secretary::rounds::{self, About};
use suzatary_topics::secretary::stream;
use suzatary_topics::wire::topics::{
    ConversationPayload, ConversationRow, ConversationsPayload, Counted, MemoryPayload,
    ProposalRow, RowWords, Speaker, TurnRow,
};
use ts_rs::TS;
use wasm_bindgen::prelude::*;

use crate::decision::{Why, card_standings};
use crate::{Chains, Proposals, Read, json, parsed, read, refused};
use suzatary_store::replica::held::Node as _;
use suzatary_store::replica::journal;
use suzatary_topics::secretary::decided;

/// A rendered block a device keeps, and the keys whose words it copies (`HeldLines::sealed`).
#[derive(serde::Serialize, serde::Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub(crate) struct Recorded {
    pub(crate) key: String,
    pub(crate) seals: Vec<String>,
}

/// A block a device would keep, and the slot the box drew it for.
#[derive(serde::Deserialize, TS)]
pub(crate) struct AskedCopy {
    key: String,
    copied: suzatary_api::wire::BlockCopied,
}

/// How many nodes a scope lacks the print of, and how many of them are lines.
#[derive(serde::Serialize, TS)]
pub(crate) struct Lacks {
    nodes: usize,
    lines: usize,
}

/// The names whose content the device keeps, and the nodes it fetches ahead of being asked.
#[derive(serde::Serialize, TS)]
pub(crate) struct Ahead<'a> {
    keep: Vec<String>,
    ahead: Vec<&'a SkeletonNode>,
}

/// The conversations, the title lines to fetch before the list is drawn again, and the rows it
/// draws with their words.
#[derive(serde::Serialize, TS)]
pub(crate) struct Listing {
    list: ConversationsPayload,
    need: Vec<SkeletonNode>,
    words: Vec<String>,
}

/// The key names `names` as the record of a copy; none is [`Copied::NoSlot`].
fn named(what: &str, names: Vec<String>) -> Result<Copied, JsError> {
    names
        .into_iter()
        .map(KeyName::new)
        .collect::<Result<Vec<_>, _>>()
        .map(Copied::of)
        .map_err(|e| refused(format!("{what}: {e}")))
}

/// What the skeleton is of the box's: `whole` where it names every conversation.
fn counted(whole: bool) -> Counted {
    if whole {
        Counted::Every
    } else {
        Counted::SoFar
    }
}

/// What every answer block's key begins with: its template's function.
fn answer_prefix() -> String {
    format!("{} ", suzatary_todo::rendering::ANSWER.function().to_hex())
}

/// A block of a model's answer as a page asks the box for its HTML, and the slot of the turn it
/// was drawn for: a block the device already holds is a copy of that slot's words too.
#[derive(serde::Serialize, TS)]
pub(crate) struct AnsweredBlock<'a> {
    conversation: &'a str,
    source: &'a str,
    key: String,
    copied: suzatary_api::wire::BlockCopied,
}

/// Each block of the model's turns of `turns`, by the conversation each is in, with the slot
/// `slot` names for its turn.
fn answered_blocks<'a>(
    turns: impl Iterator<Item = (&'a str, &'a TurnRow)>,
    mut slot: impl FnMut(&str, usize) -> Copied,
) -> Result<Vec<AnsweredBlock<'a>>, JsError> {
    turns
        .flat_map(|(conversation, t)| match &t.who {
            Speaker::Model { blocks } => {
                blocks.iter().map(|b| (conversation, t.index, b)).collect()
            }
            Speaker::Person { .. }
            | Speaker::Verb { .. }
            | Speaker::Act { .. }
            | Speaker::Box { .. } => Vec::new(),
        })
        .map(|(conversation, turn, b)| {
            Ok(AnsweredBlock {
                conversation,
                source: &b.source,
                key: crate::rendering::answer_key(&b.source)?,
                copied: (&slot(conversation, turn)).into(),
            })
        })
        .collect()
}

#[wasm_bindgen]
impl Proposals {
    /// Every proposal, oldest first, with its state and value at `at` (ISO), priced through
    /// `chains`; a remember card's words come from the memory, unread for `undefined`. `failed`:
    /// the chains priced without.
    pub fn inbox(
        &self,
        at: &str,
        chains: &Chains,
        memory: Option<String>,
    ) -> Result<Read, JsError> {
        let at = parse_instant("at", at).map_err(refused)?;
        let now = datetime_of(at).map_err(|e| refused(format!("at: {e}")))?;
        let memory = memory_of(memory)?;
        let inbox = readings::inbox(self.fold()?, &chains.set(now), memory.as_ref());
        read(&inbox, &inbox.failed)
    }

    /// `rows` (`[ProposalRow]`, as the box drew them) decided as `decisions` (`{proposal: Standing}`)
    /// says: a decision stands over an inbox that does not read.
    pub fn taps(&self, rows: &str, decisions: &str) -> Result<String, JsError> {
        let mut rows: Vec<ProposalRow> = parsed("rows", rows)?;
        let own = card_standings(parsed("decisions", decisions)?);
        let fold = self.fold().ok();
        for row in &mut rows {
            decided::join(row, fold, &own);
        }
        json(&rows)
    }
}

impl Proposals {
    /// The taps of this device the box has still to perform at `at` (ISO): the writes that are not
    /// over until it answers them, though it holds them. Where the inbox does not read, as while what
    /// a pull landed is not all here yet, every standing write: none of them is seen to be done with.
    fn unperformed(&self, at: &str) -> Result<Vec<String>, JsError> {
        let at = parse_instant("at", at).map_err(refused)?;
        let now = datetime_of(at).map_err(|e| refused(format!("at: {e}")))?;
        let own: BTreeSet<String> = self.0.own_names().collect();
        if own.is_empty() {
            return Ok(Vec::new());
        }
        let Ok(fold) = self.fold() else {
            return Ok(own.into_iter().collect());
        };
        Ok(fold
            .objects()
            .flat_map(|object| {
                object
                    .taps
                    .iter()
                    .filter(move |tap| verdict(object, tap, now) == Verdict::Perform)
                    .map(|tap| tap.name.to_hex())
                    .filter(|name| own.contains(name))
            })
            .collect())
    }
}

/// `[<name>]`: the writes of this device the box has still to answer at `at` (ISO).
#[wasm_bindgen]
pub fn unanswered(
    asks: &Asks,
    proposals: &Proposals,
    lines: &Lines,
    at: &str,
) -> Result<String, JsError> {
    let mut names = asks.open_asks()?;
    names.extend(proposals.unperformed(at)?);
    names.extend(lines.0.unanswered().iter().map(|name| name.to_hex()));
    json(&names)
}

/// The lines this replica holds, each print decoded once as it is held. A slot whose key is not
/// held reads as missing, and one an erasure names as erased.
#[wasm_bindgen]
pub struct Lines(pub(crate) HeldReplica, pub(crate) Puller);

#[wasm_bindgen]
impl Lines {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Lines {
        Lines(HeldReplica::default(), Puller::new(crate::line_rows::SHAPE))
    }

    /// `add`, `[{hash, text}]`, each hashed against its name and held, and `drop`,
    /// `[<name>, …]`, let go.
    pub fn hold(&mut self, add: &str, drop: &str) -> Result<(), JsError> {
        self.0.lines.hold(objects(add)?, &names(drop, "drop")?);
        Ok(())
    }

    /// `add`, `[{hash, text}]`, each a literal the tab's content admission checked against its
    /// name, held without hashing it again, and `drop`, `[<name>, …]`, let go. Answers the
    /// conversations of the lines held, `[<id>, …]`: their readings moved.
    pub fn hold_admitted(&mut self, add: &str, drop: &str) -> Result<String, JsError> {
        let add = objects(add)?;
        let moved: BTreeSet<String> = add
            .iter()
            .filter_map(|(name, _)| self.0.outlines().node(name))
            .filter_map(|node| match &node.header {
                suzatary_lines::wire::lines::NodeHeader::Line { conversation, .. } => {
                    Some(conversation.clone())
                }
                suzatary_lines::wire::lines::NodeHeader::Structure { .. } => None,
            })
            .collect();
        self.0.lines.hold_admitted(
            add.into_iter()
                .map(|(name, bytes)| Admitted::vouched(name, bytes))
                .collect(),
            &names(drop, "drop")?,
        );
        json(&moved)
    }

    /// Of the conversations `ids` (`[<id>, …]`), those held whole, lines and nodes rested on: what
    /// a search over the words held reads.
    pub fn whole_of(&mut self, ids: &str) -> Result<String, JsError> {
        let ids: Vec<String> = parsed("ids", ids)?;
        let mut whole = Vec::new();
        for id in ids {
            let conversation = ConversationId::new(id).map_err(|e| refused(e.to_string()))?;
            let scope = Scope::Nodes(Nodes::Conversations(BTreeSet::from([conversation.clone()])));
            if self.0.lacking(&scope).is_empty() {
                whole.push(conversation.as_str().to_owned());
            }
        }
        json(&whole)
    }

    /// `[<name>, …]`: every print these lines hold.
    pub fn held(&self) -> Result<String, JsError> {
        json(
            &self
                .0
                .lines
                .names()
                .map(|name| name.to_hex())
                .collect::<Vec<_>>(),
        )
    }

    /// Moves with each change of the prints held: a reading of which are held is named by it.
    #[must_use]
    pub fn version(&self) -> u32 {
        self.0.lines.moves()
    }

    /// `[{hash, parents, size, header}, …]`: every node `scope` reads, of the landed row and a
    /// pull's pieces, whose print is not held, as it was given.
    pub fn lacking(&mut self, scope: &str) -> Result<String, JsError> {
        json(&self.0.lacking(&scope_of(scope)?))
    }

    /// `{nodes, lines}`: how many of the nodes `scope` reads, and of its line nodes, lack their
    /// print.
    pub fn lacks(&mut self, scope: &str) -> Result<String, JsError> {
        let lacking = self.0.lacking(&scope_of(scope)?);
        let lines = lacking
            .iter()
            .filter(|node| {
                matches!(
                    node.header,
                    suzatary_lines::wire::lines::NodeHeader::Line { .. }
                )
            })
            .count();
        json(&Lacks {
            nodes: lacking.len(),
            lines,
        })
    }

    /// Whether the skeleton holds a line of conversation `id`.
    pub fn holds(&self, id: &str) -> Result<bool, JsError> {
        let id = ConversationId::new(id).map_err(|e| refused(e.to_string()))?;
        Ok(self.0.outlines().frontier(&id).is_some())
    }

    /// `[<name>, …]`: every dead key held (erased, retired or `told`): what a purge forgets.
    pub fn owed(&mut self, told: &str) -> Result<String, JsError> {
        let told: BTreeSet<KeyName> = parsed("told", told)?;
        json(&self.0.owed(&told))
    }

    /// `{keep, ahead}`: the names whose content the device keeps within the budget of `quota`
    /// (the origin's quota in bytes, `undefined` where the browser does not say), the plan and
    /// every print held, and the plan's nodes whose print is not held, newest first.
    pub fn plan(&self, quota: Option<f64>) -> Result<String, JsError> {
        let quota = match quota {
            Some(bytes) => Quota::Known(crate::line_rows::whole(bytes, "quota")?),
            None => Quota::Unknown,
        };
        let plan = self.0.plan(quota);
        json(&Ahead {
            keep: plan.keep.iter().map(|name| name.to_hex()).collect(),
            ahead: plan.ahead,
        })
    }

    /// Every conversation the skeleton holds, newest first, each row's words as far as the prints
    /// held read them, with what of each stands in `inbox`.
    pub fn list(&mut self, inbox: &Proposals) -> Result<String, JsError> {
        json(&self.listed(inbox)?)
    }

    /// [`Lines::list`], and beside it what keeps a row its words: `drawn` (a JSON array) names the
    /// rows a list last drew with their words, and `need` is every title line a row of them that
    /// no longer reads its words lacks, which the page fetches before it draws the list again;
    /// `words` names the rows this list draws with their words.
    pub fn listing(&mut self, inbox: &Proposals, drawn: &str) -> Result<String, JsError> {
        let drawn: BTreeSet<String> = parsed("drawn", drawn)?;
        let list = self.listed(inbox)?;
        let (words, fell): (Vec<&ConversationRow>, Vec<&ConversationRow>) =
            list.conversations.iter().partition(|c| match c.words {
                RowWords::Read { .. } => true,
                RowWords::NotHere { .. } | RowWords::Unread {} => false,
            });
        let fell: BTreeSet<&str> = fell
            .iter()
            .map(|c| c.id.as_str())
            .filter(|id| drawn.contains(*id))
            .collect();
        let need: Vec<_> = if fell.is_empty() {
            Vec::new()
        } else {
            self.0
                .lacking(&Scope::Titles)
                .into_iter()
                .filter(|n| match &n.header {
                    NodeHeader::Line { conversation, .. } => fell.contains(conversation.as_str()),
                    NodeHeader::Structure { .. } => false,
                })
                .collect()
        };
        let words = words.iter().map(|c| c.id.as_str().to_owned()).collect();
        json(&Listing { list, need, words })
    }

    /// Whether a round of conversation `id` touches the reference `about`: one boolean, whatever
    /// the conversation holds. False where the device does not hold it whole.
    pub fn talks(&mut self, id: &str, about: &str) -> Result<bool, JsError> {
        let id = ConversationId::new(id).map_err(|e| refused(e.to_string()))?;
        let Some(about) = query::about(Some(about)).map_err(|r| said(&r))? else {
            return Ok(false);
        };
        Ok(self.touches(&id, &about))
    }

    /// One conversation's window, as the box's route reads it; a memory `undefined` reads every
    /// receipt as unread. Blocks stay their source, and no changeset is drawn.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "wasm-bindgen hands an optional string over by value"
    )]
    pub fn conversation(
        &mut self,
        id: &str,
        inbox: &Proposals,
        before: Option<String>,
        limit: Option<String>,
        about: Option<String>,
        memory: Option<String>,
    ) -> Result<String, JsError> {
        let id = ConversationId::new(id).map_err(|e| refused(e.to_string()))?;
        let window = Window {
            before: query::turn_before(before.as_deref()).map_err(|r| said(&r))?,
            limit: query::turn_limit(limit.as_deref(), DEFAULT_TURN_WINDOW)
                .map_err(|r| said(&r))?,
            about: query::about(about.as_deref()).map_err(|r| said(&r))?,
        };
        let memory = memory_of(memory)?;
        json(&self.payload(&id, inbox.fold()?, &window, memory.as_ref())?)
    }

    /// One conversation's window as its page draws it, `asked` being `{before?, limit?, about?,
    /// from?}`: read further back where it starts after turn `from`, and grouped into rounds on
    /// the owner's days under `page.offsets` (`[{from, minutes}]`). Asked about a reference no round
    /// held touches, it is the whole conversation, which `whole` (a pull has ended whole since)
    /// says is all of it. Said beside it: what it found of `about`, each block of its answers as
    /// [`Lines::stream`] says them, each card the box draws with the print of its row, and how
    /// many rows read the memory's words. `page.given` (`[{from, row}]`) is the cards the page holds as
    /// the box drew them: a card whose print it names is not drawn again, and said as `drawn`.
    pub fn window(
        &mut self,
        id: &str,
        inbox: &Proposals,
        asked: &str,
        memory: Option<String>,
        page: &str,
        whole: bool,
    ) -> Result<Read, JsError> {
        let id = ConversationId::new(id).map_err(|e| refused(e.to_string()))?;
        let asked: AskedWindow = parsed("window", asked)?;
        let Page {
            offsets,
            given,
            decisions,
        } = parsed("page", page)?;
        let decisions = card_standings(decisions);
        let given: HashMap<String, ProposalRow> =
            given.into_iter().map(|g| (g.from, g.row)).collect();
        let memory = memory_of(memory)?;
        let fold = inbox.fold()?;
        let about = match query::about(asked.about.as_deref()).map_err(|r| said(&r))? {
            None => (About::Asked, None),
            Some(r) if self.touches(&id, &r) => (About::Asked, Some(r)),
            Some(_) if whole => (About::Quiet, None),
            Some(_) => (About::Unheard, None),
        };
        let window = Window {
            before: asked.before,
            limit: query::turn_limit(
                asked.limit.map(|n| n.to_string()).as_deref(),
                DEFAULT_TURN_WINDOW,
            )
            .map_err(|r| said(&r))?,
            about: about.1,
        };
        let mut grouped = rounds::grouped(
            rounds::covering(&window, asked.from, |w| {
                self.payload(&id, fold, w, memory.as_ref())
            })?,
            &offsets,
        );
        // A card the box draws keeps the print it was drawn from, so it is decided once its row comes back.
        for row in grouped
            .payload
            .proposals
            .iter_mut()
            .filter(|p| !p.drawn_by_the_box())
        {
            decided::join(row, Some(fold), &decisions);
        }
        let p = &grouped.payload;
        let drawing = p
            .proposals
            .iter()
            .filter(|p| p.drawn_by_the_box())
            .map(|row| {
                Ok(Drawing {
                    from: json(row)?,
                    row,
                })
            })
            .collect::<Result<Vec<_>, JsError>>()?;
        let (drawn, drawing): (Vec<_>, Vec<_>) = drawing
            .into_iter()
            .partition(|d| given.contains_key(&d.from));
        let drawn = drawn
            .iter()
            .filter_map(|d| given.get(&d.from).cloned())
            .map(|mut row| {
                decided::join(&mut row, Some(fold), &decisions);
                row
            })
            .collect();
        // A drawn block copies its turn's slot: the window reads the conversation whole.
        let whole = match self.0.transcript(&id) {
            Some(Whole::Read(Ok(read))) => Some(read),
            Some(Whole::Read(Err(_)) | Whole::Lacking(_)) | None => None,
        };
        let said = WindowSaid {
            about: about.0,
            blocks: answered_blocks(p.turns.iter().map(|t| (id.as_str(), t)), |_, turn| {
                whole
                    .as_ref()
                    .map_or(Copied::NoSlot, |read| read.prose([turn]))
            })?,
            drawing,
            drawn,
            receipts: p.turns.iter().filter(|t| t.reads_memory()).count()
                + p.proposals.iter().filter(|p| p.reads_memory()).count(),
        };
        read(&grouped, &said)
    }

    /// The box's sentence where `id` is a conversation with a line of this device's the box
    /// refused for good, else `undefined`: its page says so instead of reading it. Before a pull
    /// that ended whole (`pulled` false) only a topic this device opened counts; after one, a
    /// conversation the rows hold none of counts too.
    #[must_use]
    pub fn refused_topic(&self, id: &str, pulled: bool) -> Option<String> {
        let id = ConversationId::new(id).ok()?;
        let seeking = if pulled {
            Seeking::Pulled
        } else {
            Seeking::First
        };
        self.0.refused_topics(seeking).remove(&id)
    }

    /// `[{hash, parents, size, header}, …]`: the node of every line whose words the newest `pages`
    /// pages of the stream read, chosen by the skeleton's outlines alone, which a page holds before
    /// it reads the stream.
    pub fn chosen(
        &self,
        topics: &TopicReading,
        chosen: &str,
        pages: u32,
    ) -> Result<String, JsError> {
        let chosen = crate::topics::topics_of(chosen)?;
        let choice = stream::choose(
            self.0.outlines().outlines(),
            self.held_of(),
            &topics.0,
            &chosen,
            pages_of(pages)?,
        )
        .map_err(|e| refused(e.to_string()))?;
        json(
            &choice
                .objects()
                .iter()
                .filter_map(|name| self.0.outlines().node(name))
                .collect::<Vec<_>>(),
        )
    }

    /// The newest `pages` pages of the rounds of every conversation carrying each topic of
    /// `chosen` (a JSON array), oldest first, with how many the filter shows in all. Said beside
    /// it: each block of the rounds' answers, `{conversation, source, key}`, `key` the one the box
    /// keeps its HTML under. None while the lines held are too few to say any round.
    pub fn stream(
        &mut self,
        topics: &TopicReading,
        chosen: &str,
        pages: u32,
    ) -> Result<Option<Read>, JsError> {
        let chosen = crate::topics::topics_of(chosen)?;
        let pages = pages_of(pages)?;
        let rulings = self.rulings_of(&DEFAULT);
        let counted = self.held_of();
        let (outlines, held) = self.0.reading();
        let Some(mut stream) = stream::stream(
            outlines.outlines(),
            |id, turn, objects| held.part(id, Part::Round(turn), objects),
            counted,
            &topics.0,
            &chosen,
            pages,
            &Dress::BARE,
        )
        .map_err(|e| refused(e.to_string()))?
        else {
            return Ok(None);
        };
        (stream.waiting, stream.refused) = ruled(&stream.rounds, outlines, rulings);
        let blocks = answered_blocks(
            stream
                .rounds
                .iter()
                .flat_map(|r| r.answer.iter().map(move |a| (r.conversation.as_str(), a))),
            // The stream reads rounds, not whole conversations: its drawings record no slot.
            |_, _| Copied::NoSlot,
        )?;
        read(&stream, &blocks).map(Some)
    }

    /// The turns holding `q`, newest first, of every conversation whose every line is held, said
    /// as read from those of all the skeleton names; `whole` where the device's pull of the
    /// skeleton ended whole, so the skeleton names every conversation.
    pub fn search(&mut self, q: &str, whole: bool) -> Result<String, JsError> {
        let counted = counted(whole);
        let (whole, of) = self.0.held_whole();
        let read: Vec<std::sync::Arc<suzatary_lines::secretary::transcript::Transcript>> = whole
            .into_iter()
            .collect::<Result<_, _>>()
            .map_err(|e| refused(e.to_string()))?;
        let stored: Vec<&Stored> = read.iter().map(|read| read.stored()).collect();
        json(&readings::search(&stored, of, counted, q).map_err(|r| said(&r))?)
    }

    /// Of the blocks `asked` (`[{key, copied}]`, `copied` as the box's `BlockRender` says it), each a
    /// device keeps, with the record it keeps beside it: `[{key, seals}]`. A block of another
    /// template copies no slot's words and is kept with no record; an answer block is kept only
    /// where a slot it copies is sealed under a key held (`HeldLines::sealed`), so a block of words
    /// an erasure let go is kept nowhere, whenever its answer lands.
    pub fn copies(&self, asked: &str) -> Result<String, JsError> {
        let asked: Vec<AskedCopy> = parsed("copies", asked)?;
        let answer = answer_prefix();
        let kept = asked
            .into_iter()
            .map(|AskedCopy { key, copied }| {
                if !key.starts_with(&answer) {
                    return Ok(Some(Recorded {
                        key,
                        seals: Vec::new(),
                    }));
                }
                let copied = match copied {
                    suzatary_api::wire::BlockCopied::Slots { slots } => named("copies", slots)?,
                    suzatary_api::wire::BlockCopied::NoSlot => Copied::NoSlot,
                };
                Ok(match self.0.lines.sealed(&copied) {
                    Copied::Slots(seals) => Some(Recorded {
                        key,
                        seals: seals.iter().map(|name| name.as_str().to_owned()).collect(),
                    }),
                    Copied::NoSlot => None,
                })
            })
            .collect::<Result<Vec<Option<Recorded>>, JsError>>()?;
        json(&kept.into_iter().flatten().collect::<Vec<_>>())
    }

    /// Of the rows `rows` (`[{key, seals}]`, as [`Lines::copies`] recorded them), the keys a device
    /// keeps: every key of another template, and an answer key while one key its record names is
    /// held (`HeldLines::keeps`). A row with no record, as a build before records kept, goes.
    pub fn kept(&self, rows: &str) -> Result<String, JsError> {
        let rows: Vec<Recorded> = parsed("kept", rows)?;
        let answer = answer_prefix();
        let kept = rows
            .into_iter()
            .map(|Recorded { key, seals }| {
                let record = named("kept", seals)?;
                Ok((!key.starts_with(&answer) || self.0.lines.keeps(&record)).then_some(key))
            })
            .collect::<Result<Vec<Option<String>>, JsError>>()?;
        json(&kept.into_iter().flatten().collect::<Vec<_>>())
    }

    /// `{excluded}`: what the history leaves out, `[{name, why, resting}]` in name order, as every
    /// class's `tips` answers it.
    pub fn excluded(&self) -> Result<String, JsError> {
        let excluded: Vec<serde_json::Value> = self
            .0
            .lines
            .excluded(|name| self.0.outlines().holds(name))
            .into_iter()
            .map(|out| {
                let why = match &out.why {
                    Absent::NotHeld => "not held".to_owned(),
                    Absent::Unread(why) => unread(&out.name, why),
                    Absent::Refused(words) => words.clone(),
                };
                serde_json::json!({
                    "name": out.name.to_hex(),
                    "why": why,
                    "resting": out.resting.iter().map(|name| name.to_hex()).collect::<Vec<_>>(),
                })
            })
            .collect();
        json(&serde_json::json!({ "excluded": excluded }))
    }
}

fn scope_of(text: &str) -> Result<Scope, JsError> {
    let spelled: SkeletonScope = parsed("scope", text)?;
    let fail = |e: String| refused(format!("scope: {e}"));
    Ok(match spelled {
        SkeletonScope::Titles => Scope::Titles,
        SkeletonScope::Whole => Scope::Nodes(Nodes::Whole),
        SkeletonScope::Conversations { ids } => Scope::Nodes(Nodes::Conversations(
            ids.into_iter()
                .map(|id| ConversationId::new(id).map_err(|e| fail(e.to_string())))
                .collect::<Result<_, _>>()?,
        )),
        SkeletonScope::Objects { names } => Scope::Nodes(Nodes::Objects(
            names
                .into_iter()
                .map(|name| Hash::new(name).map_err(|e| fail(e.to_string())))
                .collect::<Result<_, _>>()?,
        )),
        SkeletonScope::Naming { keys } => Scope::Nodes(Nodes::Naming(
            keys.into_iter()
                .map(|key| KeyName::new(key).map_err(|e| fail(e.to_string())))
                .collect::<Result<_, _>>()?,
        )),
    })
}

impl Lines {
    fn listed(&mut self, inbox: &Proposals) -> Result<ConversationsPayload, JsError> {
        let fold = inbox.fold()?;
        readings::listed(self.0.listed(|id, read| {
            read.map(|(rounds, row)| readings::listed_row(id, rounds, row, fold))
                .map_err(Clone::clone)
        }))
        .map_err(|e| refused(e.to_string()))
    }

    fn touches(&mut self, id: &ConversationId, about: &Reference) -> bool {
        match self.0.transcript(id) {
            Some(Whole::Read(Ok(read))) => readings::talks(&read, about),
            Some(Whole::Read(Err(_)) | Whole::Lacking(_)) | None => false,
        }
    }

    /// The window as the box's route reads it, with this device's own lines the box does not
    /// hold: one drawn on the line it names, one refused for good beside the transcript.
    fn payload(
        &mut self,
        id: &ConversationId,
        fold: &Fold,
        window: &Window,
        memory: Option<&MemoryPayload>,
    ) -> Result<ConversationPayload, JsError> {
        let read = match self
            .0
            .transcript(id)
            .ok_or_else(|| refused(format!("no conversation named {id}")))?
        {
            Whole::Read(read) => read.map_err(|e| refused(e.to_string()))?,
            Whole::Lacking(lacking) => {
                return Err(refused(format!(
                    "{id} lacks {lacking} of its lines here: a reading asks for them first"
                )));
            }
        };
        let dress = Dress {
            memory,
            ..Dress::BARE
        };
        let mut payload = readings::conversation(&read, fold, window, &dress);
        let drawn: BTreeSet<&str> = payload.lines.iter().map(String::as_str).collect();
        payload.waiting = self
            .rulings_of(id)
            .into_iter()
            .flat_map(|ruled| {
                let ruling = ruled.wire();
                ruled
                    .on
                    .into_iter()
                    .filter(|line| ruled.ruling.is_final() || drawn.contains(line.as_str()))
                    .map(|line| suzatary_topics::wire::topics::Waiting {
                        line,
                        ruling: ruling.clone(),
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        Ok(payload)
    }

    /// Every conversation once a pull has ended whole, and after a reload, which forgets that,
    /// once every head the box spoke of is held.
    fn held_of(&self) -> Counted {
        counted(self.ever_whole() || self.0.holds_all_said())
    }

    /// Each own line of conversation `id` the box does not hold, with the lines its ruling is
    /// drawn on.
    fn rulings_of(&self, id: &ConversationId) -> Vec<Ruled> {
        self.0
            .rulings(id)
            .into_iter()
            .map(|(own, ruling)| {
                // An erasure is drawn on each turn whose words it erases.
                let erased = self.0.erases(own, id);
                let on = if erased.is_empty() {
                    vec![own.drawn_on().to_hex()]
                } else {
                    erased.iter().map(|line| line.to_hex()).collect()
                };
                Ruled {
                    own: own.name().to_hex(),
                    on,
                    ruling,
                }
            })
            .collect()
    }
}

/// An own line the box does not hold, its ruling, and the lines the ruling is drawn on.
struct Ruled {
    own: String,
    on: Vec<String>,
    ruling: Ruling,
}

impl Ruled {
    fn wire(&self) -> suzatary_topics::wire::topics::Ruling {
        suzatary_topics::wire::topics::Ruling::of(self.ruling.clone(), self.own.clone())
    }
}

/// The default conversation's rulings as the stream draws them: a line the box has not refused
/// for good beside the round it opens, a refusal beside the stream.
fn ruled(
    rounds: &[suzatary_topics::wire::topics::StreamRound],
    outlines: &suzatary_lines::secretary::outlines::Outlines,
    rulings: Vec<Ruled>,
) -> (
    Vec<suzatary_topics::wire::topics::RoundWaiting>,
    Vec<suzatary_topics::wire::topics::Waiting>,
) {
    use suzatary_topics::wire::topics::{RoundWaiting, Waiting};
    // Each line of a round of the default conversation, beside the turn that opens its round.
    let opens: BTreeMap<String, usize> = outlines
        .outlines()
        .filter(|(id, _)| id.as_str() == DEFAULT.as_str())
        .filter_map(|(_, outline)| outline.as_ref().ok())
        .flat_map(suzatary_lines::secretary::outline::Rounds::rounds)
        .flat_map(|round| {
            round
                .turns
                .iter()
                .map(|(_, line)| (line.to_hex(), round.opening.turn))
        })
        .collect();
    let (mut waiting, mut refused) = (Vec::new(), Vec::new());
    for ruled in rulings {
        let ruling = ruled.wire();
        if ruled.ruling.is_final() {
            refused.extend(ruled.on.iter().map(|line| Waiting {
                line: line.clone(),
                ruling: ruling.clone(),
            }));
        } else if let Some(round) =
            ruled
                .on
                .iter()
                .find_map(|line| opens.get(line))
                .and_then(|turn| {
                    rounds
                        .iter()
                        .find(|r| r.conversation == DEFAULT.as_str() && r.turn == *turn)
                })
        {
            waiting.push(RoundWaiting {
                target: round.target.clone(),
                ruling,
            });
        }
    }
    (waiting, refused)
}

/// A window as a page asks for it.
#[derive(serde::Deserialize, TS)]
#[ts(optional_fields)]
pub(crate) struct AskedWindow {
    before: Option<usize>,
    limit: Option<usize>,
    about: Option<String>,
    /// The first turn the page holds, which the window reaches back to.
    from: Option<usize>,
}

/// What a page holds of a window: the owner's days, and the cards it holds.
#[derive(serde::Deserialize)]
struct Page {
    offsets: Vec<Offset>,
    given: Vec<Given>,
    /// Where this device's journal stands for each card it holds a decision on, by proposal.
    decisions: BTreeMap<String, journal::Standing<Why>>,
}

/// A card the page holds as the box drew it, and the print of the row it was drawn from.
#[derive(serde::Deserialize)]
struct Given {
    from: String,
    row: ProposalRow,
}

/// A card the box draws, and the print of the row it draws it from.
#[derive(serde::Serialize, TS)]
pub(crate) struct Drawing<'a> {
    from: String,
    row: &'a ProposalRow,
}

#[derive(serde::Serialize, TS)]
pub(crate) struct WindowSaid<'a> {
    about: About,
    blocks: Vec<AnsweredBlock<'a>>,
    /// The cards the box would draw that the page already holds, each with its tap as this device holds it.
    drawn: Vec<ProposalRow>,
    /// The cards the box would draw that the page does not hold.
    drawing: Vec<Drawing<'a>>,
    receipts: usize,
}

impl Default for Lines {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(serde::Deserialize)]
struct Object {
    hash: String,
    text: String,
}

fn objects(text: &str) -> Result<Vec<(Hash, Vec<u8>)>, JsError> {
    let add: Vec<Object> = parsed("add", text)?;
    add.into_iter()
        .map(|object| {
            Hash::new(object.hash)
                .map(|name| (name, object.text.into_bytes()))
                .map_err(|e| refused(format!("add: {e}")))
        })
        .collect()
}

fn names(text: &str, what: &str) -> Result<Vec<Hash>, JsError> {
    let names: Vec<String> = parsed(what, text)?;
    names
        .into_iter()
        .map(|name| Hash::new(name).map_err(|e| refused(format!("{what}: {e}"))))
        .collect()
}

/// Why the print under `name` is not an object, in the words the Prodrome's exports use.
fn unread(name: &Hash, why: &Unread) -> String {
    match why {
        Unread::Tampered(computed) => format!(
            "does not hash to its own name (tampered/corrupt): its bytes hash to {}",
            computed.to_hex()
        ),
        Unread::Io(_) | Unread::NotText | Unread::Unparsed(_) => {
            format!("failed to parse: {}", why.refusal(name))
        }
    }
}

/// What an erasure does, as the box's card says it before the owner confirms one.
#[wasm_bindgen]
#[must_use]
pub fn erase_warning() -> String {
    suzatary_memory::secretary::erasure::Erasure::for_good()
}

fn memory_of(memory: Option<String>) -> Result<Option<MemoryPayload>, JsError> {
    memory.map(|text| parsed("memory", &text)).transpose()
}

impl Proposals {
    /// The proposals as the standing objects fold, made once per move.
    pub(crate) fn fold(&self) -> Result<&Fold, JsError> {
        let read = self.0.reading()?.read().map_err(refused)?;
        Ok(self.0.folded.get_or_init(|| Fold::of(read.nodes)))
    }
}

fn pages_of(pages: u32) -> Result<usize, JsError> {
    usize::try_from(pages).map_err(|e| refused(format!("pages: {e}")))
}

fn said(refusal: &suzatary_base::refusal::Refusal) -> JsError {
    refused(refusal.message())
}
