//! The skeleton's lines by conversation, each conversation's outline kept until a line of it comes
//! or goes: what the stream counts and chooses its rounds by, with no line's object read; and
//! each conversation's heads, which a new line rests on.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use prodrome_data::event::Hash;
use prodrome_data::instant;
use prodrome_data::literal::Datetime;

use crate::secretary::outline::{self, Outline};
use crate::secretary::step::Step;
use crate::wire::lines as wire;
use suzatary_base::conversation_id::ConversationId;
use suzatary_memory::secretary::locked_text::KeyName;

/// The skeleton's lines held, by conversation, and every node it holds as it was given.
#[derive(Default)]
pub struct Outlines {
    held: BTreeMap<Hash, Parsed>,
    conversations: BTreeMap<ConversationId, Conversation>,
    children: BTreeMap<Hash, BTreeSet<Hash>>,
}

/// A conversation's lines as a new line rests on them.
#[derive(Debug)]
pub enum Frontier<'o> {
    /// All its lines rest on is held: the lines none rests on, and how many it has.
    Closed {
        heads: &'o BTreeSet<Hash>,
        lines: usize,
    },
    /// What its lines rest on that is not held.
    Open(&'o BTreeSet<Hash>),
}

/// What a reading reads of the skeleton.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// Nodes the skeleton alone names.
    Nodes(Nodes),
    /// Each conversation's row (`row::read`), whose last turn with words only the words held say.
    Titles,
}

/// Nodes of the skeleton, named by the skeleton alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nodes {
    Whole,
    /// These conversations, each with every node its lines rest on.
    Conversations(BTreeSet<ConversationId>),
    /// These nodes (the lines the stream chose), and nothing they rest on.
    Objects(BTreeSet<Hash>),
    /// Each conversation a line naming one of these keys is in, read as `Conversations`.
    Naming(BTreeSet<KeyName>),
}

/// One skeleton node, parsed once where it arrives. Its text form, the node as the box serves it,
/// is spelled when first asked for. A copy shares the node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed(Rc<Shared>);

#[derive(Debug, PartialEq, Eq)]
struct Shared {
    read: Read,
    size: usize,
    spelled: Spelled,
}

/// The node's text form once spelled: a cache of `read`, so it takes no part in equality.
#[derive(Debug, Default)]
struct Spelled(OnceCell<wire::SkeletonNode>);

impl PartialEq for Spelled {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Spelled {}

/// What a node is: a line, or a node that carries none, such as the genesis, by its name, what it
/// rests on and its kind.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Read {
    Line(Node),
    Structure(Hash, Vec<Hash>, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub(crate) name: Hash,
    pub(crate) conversation: ConversationId,
    pub(crate) at: Datetime,
    /// The instant as its node spells it.
    pub(crate) spelling: String,
    pub(crate) kind: String,
    pub(crate) parents: Vec<Hash>,
    pub(crate) keys: Vec<KeyName>,
    pub(crate) step: Step,
    pub(crate) writer: wire::LineWriter,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a node of the lines does not read: {0}")]
pub struct NotANode(String);

impl Parsed {
    pub fn of(node: wire::SkeletonNode) -> Result<Self, NotANode> {
        let name = |text: &str| Hash::new(text).map_err(|e| NotANode(e.to_string()));
        let parents = node
            .parents
            .iter()
            .map(|parent| name(parent))
            .collect::<Result<_, _>>()?;
        let wire::SkeletonNode {
            hash,
            parents: _,
            size,
            header,
        } = node;
        let name = name(&hash)?;
        Ok(match header {
            wire::NodeHeader::Structure { kind } => Self::structure(name, parents, size, kind),
            wire::NodeHeader::Line {
                conversation,
                at,
                kind,
                keys,
                step,
                writer,
            } => Self::from_line(
                LineParts {
                    name,
                    parents,
                    keys: keys
                        .into_iter()
                        .map(|key| KeyName::new(key).map_err(|e| NotANode(e.to_string())))
                        .collect::<Result<_, _>>()?,
                    conversation,
                    at,
                    kind,
                    step,
                    writer,
                },
                size,
            )?,
        })
    }

    /// A node that carries no line, such as the genesis.
    pub(crate) fn structure(name: Hash, parents: Vec<Hash>, size: usize, kind: String) -> Self {
        Self::shared(Read::Structure(name, parents, kind), size)
    }

    /// A line's node from its parts, the instant and the conversation still as text.
    pub(crate) fn from_line(line: LineParts, size: usize) -> Result<Self, NotANode> {
        let LineParts {
            name,
            parents,
            keys,
            conversation,
            at,
            kind,
            step,
            writer,
        } = line;
        let instant = instant::parse_iso(&at)
            .map_err(|e| NotANode(e.to_string()))
            .and_then(|at| instant::datetime_of(at).map_err(|e| NotANode(e.to_string())))?;
        Ok(Self::shared(
            Read::Line(Node {
                name,
                conversation: ConversationId::new(conversation)
                    .map_err(|e| NotANode(e.to_string()))?,
                at: instant,
                spelling: at,
                kind,
                parents,
                keys,
                step,
                writer,
            }),
            size,
        ))
    }

    fn shared(read: Read, size: usize) -> Self {
        Parsed(Rc::new(Shared {
            read,
            size,
            spelled: Spelled::default(),
        }))
    }
}

/// The parts of a line's node.
pub(crate) struct LineParts {
    pub name: Hash,
    pub parents: Vec<Hash>,
    pub keys: Vec<KeyName>,
    pub conversation: String,
    pub at: String,
    pub kind: String,
    pub step: Step,
    pub writer: wire::LineWriter,
}

impl Parsed {
    #[must_use]
    pub fn name(&self) -> &Hash {
        match &self.0.read {
            Read::Line(line) => &line.name,
            Read::Structure(name, ..) => name,
        }
    }

    #[must_use]
    pub fn parents(&self) -> &[Hash] {
        match &self.0.read {
            Read::Line(line) => &line.parents,
            Read::Structure(_, parents, _) => parents,
        }
    }

    /// The node as the box serves it, spelled on first use.
    #[must_use]
    pub fn given(&self) -> &wire::SkeletonNode {
        self.0.spelled.0.get_or_init(|| self.spell())
    }

    /// The length of the node's print.
    #[must_use]
    pub fn size(&self) -> usize {
        self.0.size
    }

    fn spell(&self) -> wire::SkeletonNode {
        let text = |hashes: &[Hash]| hashes.iter().map(|h| h.to_hex()).collect();
        let (hash, parents, header) = match &self.0.read {
            Read::Structure(name, parents, kind) => (
                name,
                parents,
                wire::NodeHeader::Structure { kind: kind.clone() },
            ),
            Read::Line(line) => (
                &line.name,
                &line.parents,
                wire::NodeHeader::Line {
                    conversation: line.conversation.as_str().to_owned(),
                    at: line.spelling.clone(),
                    kind: line.kind.clone(),
                    keys: line.keys.iter().map(|k| k.as_str().to_owned()).collect(),
                    step: line.step.clone(),
                    writer: line.writer,
                },
            ),
        };
        wire::SkeletonNode {
            hash: hash.to_hex(),
            parents: text(parents),
            size: self.0.size,
            header,
        }
    }

    /// The node as it is, for a print of it.
    pub(crate) fn view(&self) -> View<'_> {
        match &self.0.read {
            Read::Line(line) => View::Line(line),
            Read::Structure(name, parents, kind) => View::Structure {
                name,
                parents,
                kind,
            },
        }
    }

    fn line(&self) -> Option<&Node> {
        match &self.0.read {
            Read::Line(line) => Some(line),
            Read::Structure(..) => None,
        }
    }
}

/// A node of the lines as it is held.
pub(crate) enum View<'a> {
    Structure {
        name: &'a Hash,
        parents: &'a [Hash],
        kind: &'a str,
    },
    Line(&'a Node),
}

/// A node of the lines' replica: a genesis is its own prodrome, and a line rests on its genesis
/// through its parents.
impl suzatary_store::replica::held::Node for Parsed {
    fn name(&self) -> &Hash {
        Parsed::name(self)
    }

    fn rests_on(&self) -> &[Hash] {
        self.parents()
    }

    fn prodrome(&self) -> Option<&Hash> {
        match &self.0.read {
            Read::Structure(name, _, kind) => (kind == "Genesis").then_some(name),
            Read::Line(_) => None,
        }
    }
}

/// One conversation's lines, its heads and what its lines rest on that is not held, and its
/// outline once folded, emptied whenever a line comes or goes.
#[derive(Default)]
struct Conversation {
    lines: BTreeSet<Hash>,
    heads: BTreeSet<Hash>,
    lacking: BTreeSet<Hash>,
    outline: OnceCell<Outline>,
}

/// What a hold places again: the names it touched, or every name of a replica it filled whole,
/// which no name need be collected for.
enum Touched {
    Everything,
    These(BTreeSet<(Hash, ConversationId)>),
}

impl Touched {
    fn add(&mut self, pair: impl FnOnce() -> (Hash, ConversationId)) {
        if let Self::These(touched) = self {
            touched.insert(pair());
        }
    }

    fn extend(&mut self, pairs: impl FnOnce() -> Vec<(Hash, ConversationId)>) {
        if let Self::These(touched) = self {
            touched.extend(pairs());
        }
    }
}

impl Outlines {
    /// Whether the line `name` asks the box for what no line resting on it has given.
    pub(crate) fn owed(&self, name: &Hash) -> bool {
        let step = |name: &Hash| {
            self.held
                .get(name)
                .and_then(Parsed::line)
                .map(|node| &node.step)
        };
        if !step(name).is_some_and(Step::asks) {
            return false;
        }
        let mut seen = BTreeSet::new();
        let mut next = vec![name];
        while let Some(at) = next.pop() {
            for child in self.children.get(at).into_iter().flatten() {
                if seen.insert(child) {
                    if step(child).is_some_and(Step::ends_asking) {
                        return false;
                    }
                    next.push(child);
                }
            }
        }
        true
    }

    /// The nodes `add` held and the names `drop` let go: each conversation a line of which came
    /// or went is folded again at its next reading, and named in the answer.
    pub fn hold(&mut self, add: Vec<Parsed>, drop: &[Hash]) -> BTreeSet<ConversationId> {
        let mut moved = BTreeSet::new();
        let mut touched = if self.held.is_empty() && drop.is_empty() {
            Touched::Everything
        } else {
            Touched::These(BTreeSet::new())
        };
        for name in drop {
            if let Some(node) = self.held.remove(name).as_ref().and_then(Parsed::line) {
                if let Some(conversation) = self.conversations.get_mut(&node.conversation) {
                    conversation.lines.remove(name);
                }
                for parent in &node.parents {
                    if let Some(children) = self.children.get_mut(parent) {
                        children.remove(name);
                        if children.is_empty() {
                            self.children.remove(parent);
                        }
                    }
                    touched.add(|| (*parent, node.conversation.clone()));
                }
                touched.add(|| (*name, node.conversation.clone()));
                moved.insert(node.conversation.clone());
            }
            touched.extend(|| self.resting_on(name));
        }
        for parsed in add {
            if self.held.contains_key(parsed.name()) {
                continue;
            }
            let Some(node) = parsed.line() else {
                touched.extend(|| self.resting_on(parsed.name()));
                self.held.insert(*parsed.name(), parsed);
                continue;
            };
            // Each of these looks first, since a line's conversation and parent are mostly held
            // already and an owned key made for a lookup that hits is a copy for nothing.
            let lines = match self.conversations.get_mut(&node.conversation) {
                Some(conversation) => &mut conversation.lines,
                None => {
                    &mut self
                        .conversations
                        .entry(node.conversation.clone())
                        .or_default()
                        .lines
                }
            };
            lines.insert(node.name);
            for parent in &node.parents {
                match self.children.get_mut(parent) {
                    Some(children) => {
                        children.insert(node.name);
                    }
                    None => {
                        self.children.insert(*parent, BTreeSet::from([node.name]));
                    }
                }
                touched.add(|| (*parent, node.conversation.clone()));
            }
            touched.add(|| (node.name, node.conversation.clone()));
            touched.extend(|| self.resting_on(&node.name));
            if !moved.contains(&node.conversation) {
                moved.insert(node.conversation.clone());
            }
            self.held.insert(node.name, parsed);
        }
        self.restand(touched);
        for id in &moved {
            match self.conversations.get_mut(id) {
                Some(conversation) if conversation.lines.is_empty() => {
                    self.conversations.remove(id);
                }
                Some(conversation) => conversation.outline = OnceCell::new(),
                None => {}
            }
        }
        moved
    }

    fn resting_on(&self, name: &Hash) -> Vec<(Hash, ConversationId)> {
        self.children
            .get(name)
            .into_iter()
            .flatten()
            .filter_map(|child| line_in(&self.held, child))
            .map(|child| (*name, child.conversation.clone()))
            .collect()
    }

    /// Each of `touched` placed again among its conversation's heads and what it lacks.
    fn restand(&mut self, touched: Touched) {
        let Outlines {
            held,
            conversations,
            children,
        } = self;
        let mut stand = |name: &Hash, id: &ConversationId| {
            let Some(conversation) = conversations.get_mut(id) else {
                return;
            };
            let line = line_in(held, name).is_some_and(|node| node.conversation == *id);
            let is_held = held.contains_key(name);
            // Never asked of the genesis, which every line rests on.
            let rested_on = (line || !is_held)
                && children.get(name).is_some_and(|children| {
                    children.iter().any(|child| {
                        line_in(held, child).is_some_and(|child| child.conversation == *id)
                    })
                });
            place(&mut conversation.heads, name, line && !rested_on);
            place(&mut conversation.lacking, name, !is_held && rested_on);
        };
        match touched {
            Touched::These(touched) => {
                for (name, id) in &touched {
                    stand(name, id);
                }
            }
            Touched::Everything => {
                for conversation in conversations.values_mut() {
                    for node in conversation
                        .lines
                        .iter()
                        .filter_map(|name| line_in(held, name))
                    {
                        let rested_on = children.get(&node.name).is_some_and(|children| {
                            children.iter().any(|child| {
                                line_in(held, child)
                                    .is_some_and(|child| child.conversation == node.conversation)
                            })
                        });
                        if !rested_on {
                            conversation.heads.insert(node.name);
                        }
                        conversation.lacking.extend(
                            node.parents
                                .iter()
                                .filter(|parent| !held.contains_key(*parent))
                                .copied(),
                        );
                    }
                }
            }
        }
    }

    /// Conversation `id`'s frontier; none where no line of it is held.
    #[must_use]
    pub fn frontier(&self, id: &ConversationId) -> Option<Frontier<'_>> {
        let conversation = self.conversations.get(id)?;
        Some(if conversation.lacking.is_empty() {
            Frontier::Closed {
                heads: &conversation.heads,
                lines: conversation.lines.len(),
            }
        } else {
            Frontier::Open(&conversation.lacking)
        })
    }

    /// Every node `scope` reads of the skeleton held and `beside` (nodes not held yet), by name.
    #[must_use]
    pub fn scope<'s>(&'s self, scope: &Nodes, beside: &'s [Parsed]) -> BTreeSet<&'s Hash> {
        let beside: BTreeMap<&Hash, &Parsed> =
            beside.iter().map(|node| (node.name(), node)).collect();
        let lines = || {
            self.lines().chain(
                beside
                    .values()
                    .filter_map(|node| node.line())
                    .filter(|line| !self.held.contains_key(&line.name)),
            )
        };
        let closure = |ids: &BTreeSet<ConversationId>| {
            let mut under = BTreeSet::new();
            let mut walk: Vec<&Hash> = lines()
                .filter(|line| ids.contains(&line.conversation))
                .map(|line| &line.name)
                .collect();
            while let Some(name) = walk.pop() {
                let parents = match self.held.get_key_value(name) {
                    Some((name, node)) => Some((name, node.parents())),
                    None => beside
                        .get_key_value(name)
                        .map(|(name, node)| (*name, node.parents())),
                };
                let Some((name, parents)) = parents else {
                    continue;
                };
                if under.insert(name) {
                    walk.extend(parents);
                }
            }
            under
        };
        match scope {
            Nodes::Whole => self.held.keys().chain(beside.keys().copied()).collect(),
            Nodes::Objects(names) => names
                .iter()
                .filter_map(|name| {
                    self.held
                        .get_key_value(name)
                        .map(|(name, _)| name)
                        .or_else(|| beside.get_key_value(name).map(|(name, _)| *name))
                })
                .collect(),
            Nodes::Conversations(ids) => closure(ids),
            Nodes::Naming(keys) => closure(&naming(lines(), keys)),
        }
    }

    #[must_use]
    pub fn naming(&self, keys: &BTreeSet<KeyName>) -> BTreeSet<ConversationId> {
        naming(self.lines(), keys)
    }

    /// The keys the lines held and the line nodes of `beside` retire, given which keys `holds`.
    #[must_use]
    pub fn retired(
        &self,
        beside: &[Parsed],
        holds: &dyn Fn(&KeyName) -> bool,
    ) -> BTreeSet<KeyName> {
        let more = beside
            .iter()
            .filter_map(Parsed::line)
            .filter(|line| !self.held.contains_key(&line.name));
        retired(self.lines().chain(more), holds)
    }

    /// The nodes of the newest conversations, each whole with every node its lines rest on, newest
    /// first, up to the first conversation that would take the bytes past `budget`.
    #[must_use]
    pub fn plan(&self, budget: usize) -> Vec<&Hash> {
        let mut newest: Vec<(&ConversationId, Datetime)> = self
            .conversations
            .iter()
            .filter_map(|(id, conversation)| {
                let at = conversation
                    .lines
                    .iter()
                    .filter_map(|name| line_in(&self.held, name))
                    .map(|node| node.at)
                    .max()?;
                Some((id, at))
            })
            .collect();
        newest.sort_by(|(a, x), (b, y)| y.cmp(x).then_with(|| a.cmp(b)));
        let mut kept: BTreeSet<&Hash> = BTreeSet::new();
        let mut out = Vec::new();
        let mut bytes = 0;
        for (id, _) in newest {
            let more: Vec<&Hash> = self
                .scope(&Nodes::Conversations(BTreeSet::from([id.clone()])), &[])
                .into_iter()
                .filter(|name| !kept.contains(*name))
                .collect();
            let size: usize = more
                .iter()
                .filter_map(|name| self.held.get(*name))
                .map(Parsed::size)
                .sum();
            if bytes + size > budget {
                break;
            }
            bytes += size;
            kept.extend(more.iter().copied());
            out.extend(more);
        }
        out
    }

    #[must_use]
    pub fn holds(&self, name: &Hash) -> bool {
        self.held.contains_key(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &Hash> {
        self.held.keys()
    }

    fn lines(&self) -> impl Iterator<Item = &Node> {
        self.held.values().filter_map(Parsed::line)
    }

    #[must_use]
    pub fn node(&self, name: &Hash) -> Option<&wire::SkeletonNode> {
        self.held.get(name).map(Parsed::given)
    }

    /// Every conversation's outline, by id, each folded again only if a line of it moved.
    pub fn outlines(&self) -> impl Iterator<Item = (&ConversationId, &Outline)> {
        self.conversations.iter().map(|(id, conversation)| {
            let outline = conversation.outline.get_or_init(|| {
                let lines: Vec<outline::Line<'_>> = conversation
                    .lines
                    .iter()
                    .filter_map(|name| line_in(&self.held, name))
                    .map(|node| outline::Line {
                        name: &node.name,
                        at: node.at,
                        parents: &node.parents,
                        keys: &node.keys,
                        step: &node.step,
                        writer: &node.writer,
                    })
                    .collect();
                outline::of_steps(id, &lines)
            });
            (id, outline)
        })
    }
}

fn line_in<'h>(held: &'h BTreeMap<Hash, Parsed>, name: &Hash) -> Option<&'h Node> {
    held.get(name).and_then(Parsed::line)
}

/// `name` in `set` exactly when `is`.
fn place(set: &mut BTreeSet<Hash>, name: &Hash, is: bool) {
    if is {
        set.insert(*name);
    } else {
        set.remove(name);
    }
}

/// The keys `lines` retire, of those their own conversation names, given which keys `holds`: each
/// key an erasure names, and each key of a reseal of a slot it names; and each seal a reseal was
/// sealed again from, where the reseal's own key is held or a later reseal of it supersedes that
/// key in turn. The box's rule (`transcript::Retired`) read from the steps alone.
fn retired<'n>(
    lines: impl IntoIterator<Item = &'n Node>,
    holds: &dyn Fn(&KeyName) -> bool,
) -> BTreeSet<KeyName> {
    /// One conversation's keys: those it names, those its erasures name, and its reseals, each
    /// its slot's first key, the seal it was sealed from and its own keys.
    #[derive(Default)]
    struct Seen<'n> {
        named: BTreeSet<&'n KeyName>,
        erased: BTreeSet<&'n KeyName>,
        reseals: Vec<(&'n KeyName, &'n KeyName, &'n [KeyName])>,
    }
    let mut by: BTreeMap<&ConversationId, Seen<'n>> = BTreeMap::new();
    for line in lines {
        let seen = by.entry(&line.conversation).or_default();
        seen.named.extend(&line.keys);
        match &line.step {
            Step::Erased { keys } => seen.erased.extend(keys),
            Step::Resealed { of, from } => seen.reseals.push((of, from, &line.keys)),
            Step::Opened { .. }
            | Step::Asks
            | Step::Edits
            | Step::Noted
            | Step::Acts
            | Step::Answers
            | Step::Works
            | Step::Rewound { .. }
            | Step::Proposed
            | Step::Coding { .. }
            | Step::Titled
            | Step::Still
            | Step::Began { .. }
            | Step::Again { .. } => {}
        }
    }
    let mut out = BTreeSet::new();
    for seen in by.values() {
        let erased = seen.erased.iter().copied().chain(
            seen.reseals
                .iter()
                .filter(|(of, _, _)| seen.erased.contains(of))
                .flat_map(|(_, _, keys)| keys.iter()),
        );
        out.extend(erased.filter(|key| seen.named.contains(key)).cloned());
        let mut sealed_from: BTreeMap<&KeyName, Vec<&KeyName>> = BTreeMap::new();
        for (_, from, keys) in &seen.reseals {
            for key in *keys {
                sealed_from.entry(key).or_default().push(from);
            }
        }
        let mut walking: Vec<&KeyName> = seen
            .reseals
            .iter()
            .filter(|(_, _, keys)| keys.iter().any(holds))
            .map(|(_, from, _)| *from)
            .collect();
        let mut superseded = BTreeSet::new();
        while let Some(key) = walking.pop() {
            if superseded.insert(key) {
                walking.extend(sealed_from.get(key).into_iter().flatten());
            }
        }
        out.extend(
            superseded
                .into_iter()
                .filter(|key| seen.named.contains(key))
                .cloned(),
        );
    }
    out
}

fn naming<'n>(
    lines: impl IntoIterator<Item = &'n Node>,
    keys: &BTreeSet<KeyName>,
) -> BTreeSet<ConversationId> {
    lines
        .into_iter()
        .filter(|line| line.keys.iter().any(|key| keys.contains(key)))
        .map(|line| line.conversation.clone())
        .collect()
}
