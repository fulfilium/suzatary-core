//! The lines' replica in the device's form: its snapshot and its frames, each name printed as its
//! 32 bytes rather than 64 hex characters. A node reads back through [`Parsed::of`], as the box's
//! are read, so a snapshot holds nothing a pull could not; a husk reads back through
//! [`Husk::read`], which reads no words.

use std::collections::BTreeMap;

use prodrome_data::event::Hash;
use serde::{Deserialize, Serialize};

use crate::secretary::line_event::LineEvent;
use crate::secretary::outlines::Parsed;
use crate::secretary::step::Step;
use crate::wire::lines::{LineWriter, NodeHeader, SkeletonNode};
use prodrome_data::husk::Husk;
use suzatary_conversations::secretary::store::RunId;
use suzatary_memory::secretary::key_ring::KeyRing;
use suzatary_memory::secretary::locked_text::{KEY_BYTES, KeyName};
use suzatary_store::replica::form::{self, DeltaForm, Name, RowForm, bytes, hash};
use suzatary_store::replica::interned::Interned;
use suzatary_store::replica::pulling::{Delta, Pulling};
use suzatary_store::replica::row::Row;
use suzatary_store::snapshot::{self, NotASnapshot, Unprinted};

/// The lines' rows.
pub type LinePulling = Pulling<Parsed, KeyRing>;

/// One move of the lines' rows.
pub type LineDelta = Delta<Parsed, KeyRing>;

/// A line the device keeps as its husk ([`Husk`]): its name, the names it rests on, and the husk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Husked {
    pub name: Hash,
    pub parents: Vec<Hash>,
    /// The line, its words dropped.
    pub husk: Husk<LineEvent>,
}

/// The lines' replica as the device keeps it: the rows, and the husk of every line each key of
/// whose words it let go, by name. A husk stands where its print stood, so it is never fetched
/// again.
#[derive(Debug, Default, PartialEq)]
pub struct LineReplica {
    pub rows: LinePulling,
    pub husks: BTreeMap<Hash, Husked>,
}

/// One move of the replica: the rows' delta, and the lines it husked.
#[derive(Debug, Clone)]
pub struct LineFrame {
    pub delta: LineDelta,
    pub husked: Vec<Husked>,
}

impl LineReplica {
    /// `frame` taken: another tab's, or one read back from the log.
    pub fn apply(&mut self, frame: &LineFrame) {
        self.rows.apply(&frame.delta);
        for husked in &frame.husked {
            self.husks.insert(husked.name.clone(), husked.clone());
        }
    }
}

/// What a snapshot of the lines' replica prints.
#[derive(Serialize, Deserialize)]
pub struct Given {
    landed: LineRowForm,
    landings: u64,
    pending: LineRowForm,
    husks: Vec<HuskForm>,
}

#[derive(Serialize, Deserialize)]
struct HuskForm {
    name: Name,
    parents: Vec<Name>,
    line: String,
}

#[derive(Serialize, Deserialize)]
struct FrameForm {
    delta: DeltaForm<LineRowForm, Name>,
    husked: Vec<HuskForm>,
}

/// A row of the lines: each node with its header, and each key's bytes by its name.
type LineRowForm = RowForm<NodeForm, Vec<(Name, [u8; KEY_BYTES])>>;

#[derive(Serialize, Deserialize)]
struct NodeForm {
    name: Name,
    parents: Vec<Name>,
    size: usize,
    header: HeaderForm,
}

#[derive(Serialize, Deserialize)]
enum HeaderForm {
    Structure {
        kind: String,
    },
    Line {
        conversation: String,
        at: String,
        kind: String,
        keys: Vec<Name>,
        step: StepForm,
        writer: WriterForm,
    },
}

#[derive(Serialize, Deserialize)]
enum WriterForm {
    Box,
    Other,
}

#[derive(Serialize, Deserialize)]
enum StepForm {
    Opened { kind: Option<String> },
    Asks,
    Noted,
    Answers,
    Rewound { to: usize },
    Proposed,
    Coding { proposal: usize },
    Titled,
    Resealed { of: Name, from: Name },
    Erased { keys: Vec<Name> },
    Still,
    Began { covers: Vec<Name>, run: String },
    Again { question: Name, how: String },
    Edits,
    Acts,
    Works,
}

impl snapshot::Held for LineReplica {
    type Given = Given;
    /// 6: the landed row and the pending pieces, each with its nodes (each line's writer among
    /// them, and an opening's kind), keys, words and frontier, every name as its 32 bytes, and
    /// the husks, each line's print with its words dropped.
    const FORM: u32 = 6;

    fn given(&self) -> Given {
        Given {
            landed: row_form(self.rows.landed()),
            landings: self.rows.landings(),
            pending: row_form(self.rows.pending()),
            husks: self.husks.values().map(husk_form).collect(),
        }
    }

    fn of_given(given: Given) -> Result<Self, String> {
        Ok(Self {
            rows: Pulling::of(
                row_of(given.landed)?,
                given.landings,
                row_of(given.pending)?,
            ),
            husks: given
                .husks
                .iter()
                .map(|form| husked(form).map(|h| (h.name.clone(), h)))
                .collect::<Result<_, _>>()?,
        })
    }
}

/// `frame` as a frame of the log: the snapshot's form, then the frame in postcard.
pub fn frame(frame: &LineFrame) -> Result<Vec<u8>, Unprinted> {
    let form = FrameForm {
        delta: form::delta_form(&frame.delta, row_form, |k| bytes(k.as_str())),
        husked: frame.husked.iter().map(husk_form).collect(),
    };
    snapshot::print(<LineReplica as snapshot::Held>::FORM, &form)
}

/// The frame `bytes` prints. A frame of another form is [`NotASnapshot::Form`], as a snapshot of
/// another form is: the caller decides what an earlier form's copy becomes, for both alike.
pub fn unframe(bytes: &[u8]) -> Result<LineFrame, NotASnapshot> {
    let form: FrameForm = snapshot::read(<LineReplica as snapshot::Held>::FORM, bytes)?;
    Ok(LineFrame {
        delta: form::delta_of(form.delta, row_of, key_name).map_err(NotASnapshot::Refused)?,
        husked: form
            .husked
            .iter()
            .map(husked)
            .collect::<Result<_, _>>()
            .map_err(NotASnapshot::Refused)?,
    })
}

fn husk_form(husked: &Husked) -> HuskForm {
    HuskForm {
        name: bytes(husked.name.as_str()),
        parents: husked.parents.iter().map(|p| bytes(p.as_str())).collect(),
        line: husked.husk.print(),
    }
}

fn husked(form: &HuskForm) -> Result<Husked, String> {
    Ok(Husked {
        name: hash(&form.name)?,
        parents: form.parents.iter().map(hash).collect::<Result<_, _>>()?,
        husk: Husk::read(&form.line).map_err(|e| e.to_string())?,
    })
}

fn row_form(row: &Row<Parsed, KeyRing>) -> LineRowForm {
    form::row_form(
        row,
        |n| node_form(n.given()),
        |keys| {
            keys.iter()
                .map(|(name, key)| (bytes(name.as_str()), *key))
                .collect()
        },
    )
}

fn row_of(form: LineRowForm) -> Result<Row<Parsed, KeyRing>, String> {
    let (hashes, key_names) = (Interned::default(), Interned::default());
    form::row_of(
        form,
        |n| parsed(n, &hashes, &key_names),
        |keys| {
            let keys: BTreeMap<KeyName, [u8; KEY_BYTES]> = keys
                .iter()
                .map(|(name, key)| Ok((key_names.of(name, key_name)?, *key)))
                .collect::<Result<_, String>>()?;
            KeyRing::try_from(keys).map_err(|e| e.to_string())
        },
    )
}

fn node_form(node: &SkeletonNode) -> NodeForm {
    NodeForm {
        name: bytes(&node.hash),
        parents: node.parents.iter().map(|p| bytes(p)).collect(),
        size: node.size,
        header: match &node.header {
            NodeHeader::Structure { kind } => HeaderForm::Structure { kind: kind.clone() },
            NodeHeader::Line {
                conversation,
                at,
                kind,
                keys,
                step,
                writer,
            } => HeaderForm::Line {
                conversation: conversation.clone(),
                at: at.clone(),
                kind: kind.clone(),
                keys: keys.iter().map(|k| bytes(k)).collect(),
                step: step_form(step),
                writer: match writer {
                    LineWriter::Box => WriterForm::Box,
                    LineWriter::Other => WriterForm::Other,
                },
            },
        },
    }
}

/// A node from its form: each name is parsed once, and the text the wire form holds is the
/// parsed name's own.
fn parsed(
    form: NodeForm,
    hashes: &Interned<Hash>,
    key_names: &Interned<KeyName>,
) -> Result<Parsed, String> {
    let name = hashes.of(&form.name, hash)?;
    let parents: Vec<Hash> = form
        .parents
        .iter()
        .map(|parent| hashes.of(parent, hash))
        .collect::<Result<_, _>>()?;
    let text = |hashes: &[Hash]| hashes.iter().map(|h| h.as_str().to_owned()).collect();
    let (keys, header) = match form.header {
        HeaderForm::Structure { kind } => (Vec::new(), NodeHeader::Structure { kind }),
        HeaderForm::Line {
            conversation,
            at,
            kind,
            keys,
            step,
            writer,
        } => {
            let keys: Vec<KeyName> = keys
                .iter()
                .map(|key| key_names.of(key, key_name))
                .collect::<Result<_, _>>()?;
            let header = NodeHeader::Line {
                conversation,
                at,
                kind,
                keys: keys.iter().map(|k| k.as_str().to_owned()).collect(),
                step: step_of(step)?,
                writer: match writer {
                    WriterForm::Box => LineWriter::Box,
                    WriterForm::Other => LineWriter::Other,
                },
            };
            (keys, header)
        }
    };
    let node = SkeletonNode {
        hash: name.as_str().to_owned(),
        parents: text(&parents),
        size: form.size,
        header,
    };
    Parsed::named(name, parents, keys, node).map_err(|e| e.to_string())
}

fn step_form(step: &Step) -> StepForm {
    match step {
        Step::Opened { kind } => StepForm::Opened {
            kind: kind.map(|kind| kind.as_str().to_owned()),
        },
        Step::Asks => StepForm::Asks,
        Step::Edits => StepForm::Edits,
        Step::Noted => StepForm::Noted,
        Step::Acts => StepForm::Acts,
        Step::Answers => StepForm::Answers,
        Step::Works => StepForm::Works,
        Step::Rewound { to } => StepForm::Rewound { to: *to },
        Step::Proposed => StepForm::Proposed,
        Step::Coding { proposal } => StepForm::Coding {
            proposal: *proposal,
        },
        Step::Titled => StepForm::Titled,
        Step::Resealed { of, from } => StepForm::Resealed {
            of: bytes(of.as_str()),
            from: bytes(from.as_str()),
        },
        Step::Erased { keys } => StepForm::Erased {
            keys: keys.iter().map(|k| bytes(k.as_str())).collect(),
        },
        Step::Still => StepForm::Still,
        Step::Again { question, how } => StepForm::Again {
            question: bytes(question.as_str()),
            how: how.as_str().to_owned(),
        },
        Step::Began { covers, run } => StepForm::Began {
            covers: covers.iter().map(|line| bytes(line.as_str())).collect(),
            run: run.as_str().to_owned(),
        },
    }
}

fn step_of(form: StepForm) -> Result<Step, String> {
    let name = key_name;
    Ok(match form {
        StepForm::Opened { kind } => Step::Opened {
            kind: kind
                .map(|kind| {
                    suzatary_conversations::secretary::store::Kind::ALL
                        .into_iter()
                        .find(|known| known.as_str() == kind)
                        .ok_or("an opening's kind is no kind")
                })
                .transpose()?,
        },
        StepForm::Asks => Step::Asks,
        StepForm::Edits => Step::Edits,
        StepForm::Noted => Step::Noted,
        StepForm::Acts => Step::Acts,
        StepForm::Answers => Step::Answers,
        StepForm::Works => Step::Works,
        StepForm::Rewound { to } => Step::Rewound { to },
        StepForm::Proposed => Step::Proposed,
        StepForm::Coding { proposal } => Step::Coding { proposal },
        StepForm::Titled => Step::Titled,
        StepForm::Resealed { of, from } => Step::Resealed {
            of: name(&of)?,
            from: name(&from)?,
        },
        StepForm::Erased { keys } => Step::Erased {
            keys: keys.iter().map(name).collect::<Result<_, _>>()?,
        },
        StepForm::Still => Step::Still,
        StepForm::Again { question, how } => Step::Again {
            question: hash(&question)?,
            how: suzatary_conversations::secretary::store::Rewind::ALL
                .into_iter()
                .find(|known| known.as_str() == how)
                .ok_or("an again's how is no rewind")?,
        },
        StepForm::Began { covers, run } => Step::Began {
            covers: covers.iter().map(hash).collect::<Result<_, _>>()?,
            run: RunId::parse(&run).ok_or("a claim's run is no run")?,
        },
    })
}

fn key_name(bytes: &Name) -> Result<KeyName, String> {
    KeyName::new(hex::encode(bytes)).map_err(|e| e.to_string())
}

/// A line's header, what a fold reads of it without its words: its husk's is its own.
#[must_use]
pub(crate) fn line_header(line: &crate::secretary::line_event::LineEvent) -> NodeHeader {
    NodeHeader::Line {
        conversation: line.conversation().as_str().to_owned(),
        at: prodrome_data::instant::iso(prodrome_data::instant::instant_of(line.at())),
        kind: line.shape().name().to_owned(),
        keys: line.keys().map(|key| key.as_str().to_owned()).collect(),
        step: Step::of(line.shape()),
        writer: LineWriter::of(prodrome_data::schema::Schema::actor(line)),
    }
}

/// One line's node, as the box serves it and the tab computes its own: its name, what it rests
/// on, its print's length and its header.
#[must_use]
pub fn skeleton_node(
    name: &prodrome_data::event::Hash,
    envelope: &prodrome_data::event::Envelope<LineEvent>,
) -> SkeletonNode {
    sized_node(
        name,
        envelope,
        prodrome_data::event::canonical_envelope(envelope).len(),
    )
}

/// One line's node, sized by `size`.
#[must_use]
pub fn sized_node(
    name: &prodrome_data::event::Hash,
    envelope: &prodrome_data::event::Envelope<LineEvent>,
    size: usize,
) -> SkeletonNode {
    suzatary_skeleton::node::parts(name, envelope, size, line_header, |kind| {
        NodeHeader::Structure {
            kind: kind.to_owned(),
        }
    })
    .into()
}
