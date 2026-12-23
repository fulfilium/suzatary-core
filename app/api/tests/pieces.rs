//! A store's pull by pieces (`routes::store_objects_since`, `routes::lines_skeleton`): asked
//! again and again from what the last piece left, while the store moves between the asks, each
//! piece joined to what the caller holds holds everything it rests on (its parents and the
//! genesis of its prodrome), forks and the merges after them included; the pieces together are
//! what one answer of the whole would send; and no piece of the lines carries a key an erasure
//! anywhere in the store names.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::Dag;
use prodrome_data::event::{Actor, Envelope, Hash, parents_of};
use prodrome_data::literal::Datetime;
use proptest::prelude::*;

use prodrome_store::store::frontier::{Frontiers, Since, Token};
use suzatary_api::routes::{self, Books, Cut};
use suzatary_base::conversation_id::ConversationId;
use suzatary_conversations::secretary::store::{Entry, Kind};
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_lines::secretary::prune;
use suzatary_lines::secretary::spoken::Plain;
use suzatary_lines::secretary::spoken::Spoken;
use suzatary_lines::secretary::spoken::widened;
use suzatary_lines::secretary::transcript;
use suzatary_lines::wire::lines::Content;
use suzatary_memory::secretary::erasure::Erasure;
use suzatary_memory::secretary::words::Words;
use suzatary_store::store::Reads as _;
use suzatary_store::store::{Doc as _, Prodrome as _};
use suzatary_stores::stores::conversations::InMemory;
use suzatary_topics::wire::topics::Counted;

use crate::scene::{Ledgers, skeleton_at, take_piece};

fn at(n: u32) -> Datetime {
    Datetime::new(2026, 9, 30, 9, n / 60, n % 60, 0).expect("an instant")
}

fn now() -> Datetime {
    Datetime::new(2026, 9, 30, 12, 0, 0, 0).expect("an instant")
}

fn id(n: usize) -> ConversationId {
    ConversationId::new(format!("2026-09-30-{n}")).expect("a slug")
}

/// One write to one of a few conversations: a turn of some length, the erasure of the words of
/// its latest line that has any, a fork: two replicas each writing a turn from the same lines,
/// joined, so the next line of that conversation rests on both; or a turn sealed under the rules
/// from before lines recorded them, and every such slot of the store sealed again.
#[derive(Debug, Clone)]
enum Write {
    Said { conversation: usize, words: usize },
    Erased { conversation: usize },
    Fork { conversation: usize, words: usize },
    Resealed { conversation: usize },
}

fn write() -> impl Strategy<Value = Write> {
    prop_oneof![
        4 => (0..3usize, 1..600usize).prop_map(|(conversation, words)| Write::Said { conversation, words }),
        1 => (0..3usize).prop_map(|conversation| Write::Erased { conversation }),
        1 => (0..3usize, 1..600usize).prop_map(|(conversation, words)| Write::Fork { conversation, words }),
        1 => (0..3usize).prop_map(|conversation| Write::Resealed { conversation }),
    ]
}

/// A store the writes move, as the box writes it: every line a `Change` over its conversation's
/// heads, its keys kept first. An erasure's keys are kept, as a sweep that could not destroy them
/// leaves them, so only the pull's own reading keeps them out.
struct Writer {
    lines: InMemory,
    written: BTreeMap<usize, u32>,
    second: u32,
}

impl Writer {
    fn new() -> Self {
        Self {
            lines: InMemory::default(),
            written: BTreeMap::new(),
            second: 0,
        }
    }

    fn line(&mut self, conversation: usize, entry: &Plain) -> LineEvent {
        let held = self.next(conversation);
        let (line, keys) = LineEvent::write(
            id(conversation),
            Actor::new("assistant").expect("an actor"),
            held,
            entry,
            &self.lines.entropy,
        )
        .expect("a line");
        self.keep(&keys);
        line
    }

    /// A line of `conversation`, its words scrubbed under the rules from before lines recorded
    /// them.
    fn stale(&mut self, conversation: usize, entry: &Plain) -> LineEvent {
        let held = self.next(conversation);
        let (line, keys) = LineEvent::written_under(
            &suzatary_memory::secretary::scrubbed_under::ScrubbedUnder::Unversioned,
            id(conversation),
            Actor::new("assistant").expect("an actor"),
            held,
            &widened(entry.clone()),
            &self.lines.entropy,
        )
        .expect("a line");
        self.keep(&keys);
        line
    }

    /// How many lines `conversation` holds, one more counted.
    fn next(&mut self, conversation: usize) -> u32 {
        let held = self.written.entry(conversation).or_insert(0);
        *held += 1;
        *held - 1
    }

    fn keep(&self, keys: &[suzatary_memory::secretary::locked_text::TextKey]) {
        for key in keys {
            self.lines.keys.set(&key.name(), key).expect("kept");
        }
    }

    fn said(&mut self, conversation: usize, words: usize) -> Plain {
        self.second += 1;
        if !self.written.contains_key(&conversation) {
            let opened = Entry::Opened {
                at: at(self.second),
                title: Words::kept(format!("Topic {conversation}")),
                model: "a-cli/small".to_owned(),
                kind: Kind::Topic,
            };
            let line = self.line(conversation, &opened);
            self.lines.lines.append(line).expect("opened");
        }
        let turn = Spoken::person("a".repeat(words), Vec::new(), Vec::new());
        Entry::Said {
            at: at(self.second),
            turn,
            by: None,
        }
    }

    fn apply(&mut self, write: &Write) {
        match write {
            Write::Said {
                conversation,
                words,
            } => {
                let said = self.said(*conversation, *words);
                let line = self.line(*conversation, &said);
                self.lines.lines.append(line).expect("said");
            }
            Write::Fork {
                conversation,
                words,
            } => {
                let said = self.said(*conversation, *words);
                // The other replica holds what this one does, and each writes a line from it.
                let other = suzatary_stores::stores::InMemory::<LineEvent>::default();
                let held: Vec<(Hash, String)> = self
                    .lines
                    .lines
                    .objects()
                    .expect("reads")
                    .iter()
                    .map(|(name, object)| (*name, prodrome_data::event::canonical_envelope(object)))
                    .collect();
                other.accept(&held).expect("copied");
                let theirs = self.line(*conversation, &said);
                self.written.entry(*conversation).and_modify(|n| *n -= 1);
                let ours = self.line(*conversation, &said);
                other.append(theirs).expect("theirs");
                self.lines.lines.append(ours).expect("ours");
                let forked: Vec<(Hash, String)> = other
                    .objects()
                    .expect("reads")
                    .iter()
                    .map(|(name, object)| (*name, prodrome_data::event::canonical_envelope(object)))
                    .collect();
                self.lines.lines.accept(&forked).expect("joined");
            }
            Write::Resealed { conversation } => {
                let said = self.said(*conversation, 40);
                let line = self.stale(*conversation, &said);
                self.lines.lines.append(line).expect("said");
                self.second += 1;
                suzatary_lines::secretary::rescrub::reseal(
                    self.lines.conversations(),
                    at(self.second),
                )
                .expect("reseals");
            }
            Write::Erased { conversation } => {
                let objects = self.lines.lines.objects().expect("reads");
                let Some(keys) = objects
                    .iter()
                    .rev()
                    .filter_map(|(_, object)| object.event())
                    .filter(|line| *line.conversation() == id(*conversation))
                    .map(|line| line.keys().cloned().collect::<BTreeSet<_>>())
                    .find(|keys| !keys.is_empty())
                else {
                    return;
                };
                self.second += 1;
                let erased = Entry::Erased {
                    at: at(self.second),
                    keys,
                    erasure: Erasure::Asked {
                        by: Actor::new("ada").expect("an actor"),
                    },
                };
                let line = self.line(*conversation, &erased);
                self.lines.lines.append(line).expect("erased");
            }
        }
    }
}

/// The conversation a piece holds whole or not at all.
fn group_of(object: &Envelope<LineEvent>) -> Option<ConversationId> {
    object.event().map(|line| line.conversation().clone())
}

/// Everything an object rests on, as named in it: its parents, and a change's genesis.
fn rests_on(object: &Envelope<LineEvent>) -> Vec<Hash> {
    let mut on = parents_of(object);
    if let Envelope::Change(change) = object {
        on.push(change.genesis);
    }
    on
}

/// The frontier of `held`, a down-set of `objects`, recorded as the receipt of a post of `held`
/// records one, as the `since` that names it.
fn since_of(
    frontiers: &Frontiers,
    objects: &[(Hash, Envelope<LineEvent>)],
    held: &BTreeSet<Hash>,
) -> Since {
    let dag: Dag<LineEvent> = objects.iter().cloned().collect();
    let recorded = frontiers
        .answer("store/lines", &Since::Nothing, &dag)
        .expect("answered")
        .record_with(held.iter().copied())
        .expect("recorded");
    Since::Frontier(recorded.token)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Pieces asked one after another from what the last left, the store moving between them:
    /// each holds nothing already held, fits the budget unless it is one object, and holds with
    /// what came before everything it rests on; the pull ends holding the store as it is then,
    /// and, where nothing moved, the pieces are the whole answer.
    #[test]
    fn law_the_pieces_union_is_the_whole_and_each_is_ancestor_closed(
        script in prop::collection::vec(write(), 1..24),
        moves in prop::collection::vec(prop::option::of(write()), 0..6),
        held_first in 0..64usize,
        budget in 1..3000usize,
    ) {
        let mut store = Writer::new();
        for write in &script {
            store.apply(write);
        }
        let ledgers = Ledgers::new();
    let books = ledgers.books();
        let first = store.lines.lines.objects().expect("reads");
        // A replica holds a down-set: a prefix of the store's order.
        let mut held: BTreeSet<Hash> =
            first.iter().take(held_first).map(|(name, _)| *name).collect();
        let mut since = since_of(&ledgers.frontiers, &first, &held);
        let whole = routes::store_objects_since(&store.lines.lines, &since, books, now(), Cut::Whole).expect("the whole");
        prop_assert_eq!(whole.rest, 0);
        let mut sent = BTreeSet::new();
        let mut moved = false;
        for asked in 0usize.. {
            prop_assert!(asked <= first.len() + moves.len() * 4 + 1, "the pull ends");
            let objects = store.lines.lines.objects().expect("reads");
            let by_name: BTreeMap<&Hash, &Envelope<LineEvent>> = objects.iter().map(|(n, o)| (n, o)).collect();
            let piece = routes::store_objects_since(&store.lines.lines, &since, books, now(), crate::scene::cut_of(budget)).expect("a piece");
            prop_assert_eq!(piece.objects.since, suzatary_store::wire::store::SinceRead::Known);
            let lacked = objects.len() - held.len();
            prop_assert_eq!(piece.objects.objects.is_empty(), lacked == 0);
            prop_assert_eq!(piece.rest, lacked - piece.objects.objects.len());
            // It ends a conversation, and every run of whole ones in it but the last is under the
            // budget.
            let mut runs: Vec<(Option<ConversationId>, usize)> = Vec::new();
            for object in &piece.objects.objects {
                let group = group_of(by_name[&Hash::new(object.hash.clone()).expect("a name")]);
                match runs.last_mut() {
                    Some((last, bytes)) if group.is_some() && *last == group => *bytes += object.literal.len(),
                    _ => runs.push((group, object.literal.len())),
                }
            }
            let under: usize = runs.iter().rev().skip(1).map(|(_, bytes)| bytes).sum();
            prop_assert!(under < budget, "{} bytes before the last group, budget {}", under, budget);
            for object in &piece.objects.objects {
                let name = Hash::new(object.hash.clone()).expect("a name");
                prop_assert!(held.insert(name), "{} sent again", object.hash);
                sent.insert(object.hash.clone());
            }
            for object in &piece.objects.objects {
                let name = Hash::new(object.hash.clone()).expect("a name");
                for on in rests_on(by_name[&name]) {
                    prop_assert!(held.contains(&on), "{} came before {} it rests on", object.hash, on.to_hex());
                }
            }
            prop_assert_eq!(piece.objects.frontier.count, held.len(), "the frontier is what the replica holds");
            since = Since::Frontier(Token::parse(&piece.objects.frontier.digest).expect("a digest"));
            if piece.rest == 0 {
                break;
            }
            if let Some(Some(write)) = moves.get(asked) {
                store.apply(write);
                moved = true;
            }
        }
        prop_assert_eq!(held.len(), store.lines.lines.objects().expect("reads").len());
        if !moved {
            let all: BTreeSet<String> = whole.objects.objects.iter().map(|o| o.hash.clone()).collect();
            prop_assert_eq!(sent, all);
        }
    }
}

/// The writes make what the law needs: a fork leaves a conversation two heads, and the next line
/// rests on both.
#[test]
fn a_fork_then_a_line_is_a_merge() {
    let mut store = Writer::new();
    for write in [
        Write::Said {
            conversation: 0,
            words: 3,
        },
        Write::Fork {
            conversation: 0,
            words: 3,
        },
        Write::Said {
            conversation: 0,
            words: 3,
        },
    ] {
        store.apply(&write);
    }
    let objects = store.lines.lines.objects().expect("reads");
    let merges = objects
        .iter()
        .filter(|(_, object)| matches!(object, Envelope::Change(change) if change.deps.len() > 1))
        .count();
    assert_eq!(merges, 1);
}

/// The writes make what the law needs: a stale turn is sealed again, by a line of its own.
#[test]
fn a_stale_turn_is_resealed() {
    let mut store = Writer::new();
    store.apply(&Write::Resealed { conversation: 0 });
    let objects = store.lines.lines.objects().expect("reads");
    let reseals = objects
        .iter()
        .filter_map(|(_, object)| object.event())
        .filter(|line| {
            matches!(
                line.shape(),
                suzatary_lines::secretary::line_shape::LineShape::Resealed { .. }
            )
        })
        .count();
    assert_eq!(reseals, 1);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Newest first: in a pull from nothing, a line comes before a line of a conversation whose
    /// latest line is later only where it is that line's ancestor. So the newest conversation's
    /// lines lead the first piece, and a device that lands each piece draws it from the first.
    #[test]
    fn law_the_skeleton_sends_the_newest_conversation_first(
        script in prop::collection::vec(write(), 1..24),
        budget in 200..4000usize,
    ) {
        let mut store = Writer::new();
        for write in &script {
            store.apply(write);
        }
        let ledgers = Ledgers::new();
    let books = ledgers.books();
        let mut since = Since::Nothing;
        let mut nodes: Vec<suzatary_lines::wire::lines::SkeletonNode> = Vec::new();
        loop {
            let piece = skeleton_at(books, store.lines.conversations(), &since, now(), crate::scene::cut_of(budget));
            nodes.extend(piece.nodes.clone());
            if piece.rest == 0 {
                break;
            }
            since = Since::Frontier(Token::parse(&piece.frontier.digest).expect("a digest"));
        }
        let line = |node: &suzatary_lines::wire::lines::SkeletonNode| match &node.header {
            suzatary_lines::wire::lines::NodeHeader::Line { conversation, at, .. } => Some((conversation.clone(), at.clone())),
            suzatary_lines::wire::lines::NodeHeader::Structure { .. } => None,
        };
        let mut latest: BTreeMap<String, String> = BTreeMap::new();
        for (conversation, at) in nodes.iter().filter_map(line) {
            let was = latest.entry(conversation).or_default();
            if at > *was {
                *was = at;
            }
        }
        let parents: BTreeMap<&str, &[String]> = nodes.iter().map(|node| (node.hash.as_str(), node.parents.as_slice())).collect();
        let ancestors = |of: &str| -> BTreeSet<String> {
            let mut found = BTreeSet::new();
            let mut pending: Vec<String> = parents.get(of).map(|p| p.to_vec()).unwrap_or_default();
            while let Some(next) = pending.pop() {
                if found.insert(next.clone()) {
                    pending.extend(parents.get(next.as_str()).map(|p| p.to_vec()).unwrap_or_default());
                }
            }
            found
        };
        for (later_at, later) in nodes.iter().enumerate() {
            let Some((conversation, _)) = line(later) else { continue };
            let newest = &latest[&conversation];
            let under = ancestors(&later.hash);
            for earlier in &nodes[..later_at] {
                if let Some((other, _)) = line(earlier) {
                    prop_assert!(
                        latest[&other] >= *newest || under.contains(&earlier.hash),
                        "{} of {} came before {} of the newer {}", earlier.hash, other, later.hash, conversation
                    );
                }
            }
        }
    }
}

/// A replica of the lines pulled piece by piece at `budget` bytes a piece, landing each piece as
/// it is kept when `each`, else once at the end; after each landing, `landed` is told the names
/// the landed row reads, whether it reads as behind the box's heads, and each conversation it
/// reads whose frontier is open (`Outlines::frontier`).
fn landed_by_pieces(
    store: &Writer,
    books: Books<'_>,
    budget: usize,
    each: bool,
    mut landed: impl FnMut(&BTreeSet<Hash>, &BTreeMap<Hash, Vec<Hash>>, bool, &[ConversationId]),
) -> suzatary_lines::secretary::held_replica::HeldReplica {
    use suzatary_store::replica::held::Node as _;
    let mut replica = suzatary_lines::secretary::held_replica::HeldReplica::default();
    loop {
        let since = match replica.rows().holding().replica().frontier().digest() {
            Some(digest) => Since::Frontier(Token::parse(&digest.to_hex()).expect("a digest")),
            None => Since::Nothing,
        };
        let piece = skeleton_at(
            books,
            store.lines.conversations(),
            &since,
            now(),
            crate::scene::cut_of(budget),
        );
        let heads: BTreeSet<Hash> = match &piece.heads {
            suzatary_lines::wire::lines::Heads::These { heads } => heads
                .iter()
                .map(|h| Hash::new(h.clone()).expect("a name"))
                .collect(),
            suzatary_lines::wire::lines::Heads::Held => BTreeSet::new(),
        };
        let rest = piece.rest;
        take_piece(&mut replica, piece, 1);
        if rest == 0 || each {
            let _ = replica.land();
            let read = replica.rows().landed().replica().read();
            let names: BTreeSet<Hash> = read.nodes().map(|node| *node.name()).collect();
            let parents = read
                .nodes()
                .map(|node| (*node.name(), node.rests_on().to_vec()))
                .collect();
            let open: Vec<ConversationId> = replica
                .outlines()
                .outlines()
                .map(|(id, _)| id.clone())
                .filter(|id| {
                    matches!(
                        replica.outlines().frontier(id),
                        Some(suzatary_lines::secretary::outlines::Frontier::Open(_))
                    )
                })
                .collect();
            landed(&names, &parents, read.behind(&heads), &open);
        }
        if rest == 0 {
            return replica;
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// Landing each piece as it comes reads as landing once: every landed row is closed under
    /// parents, reads as behind the box's heads until the last piece lands, and the last landed
    /// row holds the nodes, the keys and the heads that one landing at the end holds. After every
    /// landing, every conversation the device reads has a closed frontier, so a seal over it is
    /// never refused for a line the box did not serve.
    #[test]
    fn law_landing_each_piece_reads_as_landing_once(
        script in prop::collection::vec(write(), 1..24),
        budget in 200..4000usize,
    ) {
        let mut store = Writer::new();
        for write in &script {
            store.apply(write);
        }
        let ledgers = Ledgers::new();
    let books = ledgers.books();
        let mut landings: Vec<(bool, bool)> = Vec::new();
        let mut open_ever: Vec<ConversationId> = Vec::new();
        let each = landed_by_pieces(&store, books, budget, true, |names, parents, behind, open| {
            let closed = parents.values().flatten().all(|parent| names.contains(parent));
            landings.push((closed, behind));
            open_ever.extend(open.iter().cloned());
        });
        let once = landed_by_pieces(&store, books, budget, false, |_, _, _, open| {
            open_ever.extend(open.iter().cloned());
        });
        prop_assert!(open_ever.is_empty(), "a conversation read with an open frontier: {:?}", open_ever);
        prop_assert!(landings.iter().all(|(closed, _)| *closed), "every landed row is closed under parents");
        let (last, before) = landings.split_last().expect("a landing");
        prop_assert!(!last.1, "the last landing reads as the box's heads");
        prop_assert!(before.iter().all(|(_, behind)| *behind), "each landing before the last reads as behind");
        let read = |replica: &suzatary_lines::secretary::held_replica::HeldReplica| {
            let row = replica.rows().landed();
            let read = row.replica().read();
            let names: BTreeSet<Hash> = read.nodes().map(|node| *node.name()).collect();
            let keys: BTreeSet<String> = row.keys().iter().map(|(name, _)| name.as_str().to_owned()).collect();
            (names, keys, read.heads())
        };
        prop_assert_eq!(read(&each), read(&once));
    }
}

/// The content of `hashes`, asked of the lines by hash as a tab would ask: in ascending order, in
/// answers of at most `query::MOST_HASHES` names and `routes::MOST_CONTENT_BYTES` bytes by the
/// sizes the skeleton gave, an object larger than that asked for alone.
pub(crate) fn fetched(
    lines: suzatary_lines::secretary::conversations::Conversations<'_>,
    nodes: &BTreeMap<String, usize>,
) -> BTreeMap<String, Content> {
    routes::asks(nodes.iter().map(|(hash, size)| (hash.as_str(), *size)))
        .into_iter()
        .flat_map(|ask| {
            let hashes = suzatary_api::query::Hashes::parse(Some(&ask.join(","))).expect("a set");
            routes::lines_content(lines, &hashes).expect("held").objects
        })
        .map(|object| match &object {
            Content::Literal { hash, .. } | Content::Husk { hash, .. } => (hash.clone(), object),
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// The skeleton's pieces, asked one after another from what the last left while the store
    /// moves, and then each node's content asked for by hash, rebuild what the objects' pull
    /// sends: each piece holds with what came before everything it rests on, as its parents say,
    /// and each node's parents are its literal's; the heads, prodromes and epoch are the pull's;
    /// the keys are the whole skeleton's, no erased key among them. A literal is sent only where
    /// a key sent opens a word of it, and a husk only where none does, each sized as the node
    /// says. Where nothing moved, the objects are the pull's, each its literal, in the skeleton's
    /// own order, which the parents' check above holds to be a linear extension.
    #[test]
    fn law_the_skeleton_and_the_content_by_hash_are_the_whole_pull(
        script in prop::collection::vec(write(), 1..24),
        moves in prop::collection::vec(prop::option::of(write()), 0..6),
        held_first in 0..64usize,
        budget in 200..4000usize,
    ) {
        let mut store = Writer::new();
        for write in &script {
            store.apply(write);
        }
        let ledgers = Ledgers::new();
    let books = ledgers.books();
        let first = store.lines.lines.objects().expect("reads");
        let mut held: BTreeSet<Hash> =
            first.iter().take(held_first).map(|(name, _)| *name).collect();
        let since = since_of(&ledgers.frontiers, &first, &held);
        let mut since_now = since.clone();
        let mut nodes: Vec<suzatary_lines::wire::lines::SkeletonNode> = Vec::new();
        let mut keys = BTreeMap::new();
        let mut moved = false;
        let mut asked = 0usize;
        let last = loop {
            let piece = skeleton_at(books, store.lines.conversations(), &since_now, now(), crate::scene::cut_of(budget));
            for node in &piece.nodes {
                for parent in &node.parents {
                    let parent = Hash::new(parent.clone()).expect("a name");
                    prop_assert!(held.contains(&parent), "{} came before {} it rests on", node.hash, parent.to_hex());
                }
                prop_assert!(held.insert(Hash::new(node.hash.clone()).expect("a name")), "{} sent again", node.hash);
            }
            let objects = store.lines.lines.objects().expect("reads");
            let erased = transcript::erased(&objects);
            for name in piece.keys.keys() {
                prop_assert!(!erased.keys().any(|key| key.as_str() == name), "the erased key {} was sent", name);
            }
            prop_assert_eq!(piece.frontier.count, held.len(), "the frontier is what the replica holds");
            since_now = Since::Frontier(Token::parse(&piece.frontier.digest).expect("a digest"));
            keys.extend(piece.keys.clone());
            nodes.extend(piece.nodes.clone());
            if piece.rest == 0 {
                break piece;
            }
            if let Some(Some(write)) = moves.get(asked) {
                store.apply(write);
                moved = true;
            }
            asked += 1;
            prop_assert!(asked <= first.len() + moves.len() * 4 + 1, "the pull ends");
        };
        let whole = routes::store_objects_since(&store.lines.lines, &since, books, now(), Cut::Whole).expect("the whole");
        let whole_keys = skeleton_at(books, store.lines.conversations(), &since, now(), Cut::Whole).keys;
        match &last.heads {
            suzatary_lines::wire::lines::Heads::These { heads } => prop_assert_eq!(heads, &whole.objects.heads),
            suzatary_lines::wire::lines::Heads::Held => prop_assert!(last.nodes.is_empty(), "the heads go unsaid only to a replica that lacks nothing"),
        }
        prop_assert_eq!(&last.geneses, &whole.objects.geneses);
        prop_assert_eq!(last.epoch, whole.objects.epoch);
        let sizes: BTreeMap<String, usize> = nodes.iter().map(|node| (node.hash.clone(), node.size)).collect();
        let shipped = fetched(store.lines.conversations(), &sizes);
        let objects = store.lines.lines.objects().expect("reads");
        let by_name: BTreeMap<&Hash, &Envelope<LineEvent>> = objects.iter().map(|(n, o)| (n, o)).collect();
        let live: BTreeSet<&str> = whole_keys.keys().map(String::as_str).collect();
        let mut literals = BTreeMap::new();
        for node in &nodes {
            let name = Hash::new(node.hash.clone()).expect("a name");
            let print = prodrome_data::event::canonical_envelope(by_name[&name]);
            let line = by_name[&name].event();
            let opens = line.is_none_or(|line| line.keys().next().is_none() || line.keys().any(|key| live.contains(key.as_str())));
            match &shipped[&node.hash] {
                Content::Literal { literal, .. } => {
                    prop_assert!(opens, "{}: words no key the pull sends opens left the box", node.hash);
                    prop_assert_eq!(node.size, literal.len());
                    prop_assert_eq!(literal, &print);
                }
                Content::Husk { husk, .. } => {
                    prop_assert!(!opens, "{}: husked though a key the pull sends opens it", node.hash);
                    // A node sized before an erasure the store moved by is sized as its literal.
                    prop_assert!(node.size == husk.len() || (moved && node.size == print.len()));
                    prop_assert_eq!(Some(husk.clone()), line.and_then(prodrome_data::husk::Husk::of).map(|h| h.print()));
                }
            }
            literals.insert(node.hash.clone(), print);
            let mut parents: Vec<String> = rests_on(by_name[&name]).iter().map(|h| h.to_hex()).collect();
            parents.sort();
            parents.dedup();
            prop_assert_eq!(&node.parents, &parents);
        }
        let rebuilt: Vec<suzatary_lines::wire::lines::StoredObject> = nodes
            .iter()
            .map(|node| suzatary_lines::wire::lines::StoredObject { hash: node.hash.clone(), literal: literals[&node.hash].clone() })
            .collect();
        if moved {
            let sent: BTreeSet<&str> = rebuilt.iter().map(|o| o.hash.as_str()).collect();
            let all: BTreeSet<&str> = whole.objects.objects.iter().map(|o| o.hash.as_str()).collect();
            prop_assert_eq!(sent, all);
            for (name, key) in &whole_keys {
                prop_assert_eq!(keys.get(name), Some(key));
            }
        } else {
            let by_hash = |objects: &[suzatary_lines::wire::lines::StoredObject]| -> BTreeMap<String, String> {
                objects.iter().map(|o| (o.hash.clone(), o.literal.clone())).collect()
            };
            prop_assert_eq!(rebuilt.len(), whole.objects.objects.len());
            prop_assert_eq!(by_hash(&rebuilt), by_hash(&whole.objects.objects));
            prop_assert_eq!(&keys, &whole_keys);
        }
    }
}

/// A content answer is a function of the hashes asked: the same question asked again after the
/// store moved, an erasure of those very words included, answers the same bytes.
#[test]
fn a_content_answer_never_changes() {
    let mut store = Writer::new();
    store.apply(&Write::Said {
        conversation: 0,
        words: 40,
    });
    let objects = store.lines.lines.objects().expect("reads");
    let asked = objects
        .iter()
        .map(|(name, _)| name.to_hex())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(",");
    let hashes = suzatary_api::query::Hashes::parse(Some(&asked)).expect("a set");
    let before = routes::content(&store.lines.lines, &hashes).expect("held");
    for write in [
        Write::Said {
            conversation: 1,
            words: 9,
        },
        Write::Erased { conversation: 0 },
        Write::Fork {
            conversation: 0,
            words: 3,
        },
    ] {
        store.apply(&write);
    }
    let after = routes::content(&store.lines.lines, &hashes).expect("held");
    assert_eq!(
        serde_json::to_vec(&before).expect("prints"),
        serde_json::to_vec(&after).expect("prints")
    );
}

/// A hash another store holds is refused by this one in the very words a hash no store holds
/// is: a store's content route reads that store alone, and says nothing of the others.
#[test]
fn another_store_s_hash_is_refused_as_an_unknown_one_is() {
    let (mut ours, mut theirs) = (Writer::new(), Writer::new());
    ours.apply(&Write::Said {
        conversation: 0,
        words: 5,
    });
    theirs.apply(&Write::Said {
        conversation: 2,
        words: 7,
    });
    let elsewhere = theirs.lines.lines.tips().expect("reads");
    let elsewhere = elsewhere.first().expect("a head").to_hex();
    let nowhere = "0".repeat(64);
    let refused = |hash: &str| {
        let hashes = suzatary_api::query::Hashes::parse(Some(hash)).expect("a set");
        let refusal = routes::content(&ours.lines.lines, &hashes).expect_err("not ours");
        (refusal.status(), refusal.message().replace(hash, "<hash>"))
    };
    assert_eq!(refused(&elsewhere), refused(&nowhere));
    assert_eq!(
        refused(&nowhere).0,
        suzatary_base::refusal::Status::NotFound
    );
}

/// The bound holds: a set whose literals pass the bytes one answer carries is refused whole,
/// and one object is answered whatever its size.
#[test]
fn the_content_bound_holds() {
    let mut store = Writer::new();
    for conversation in 0..3 {
        store.apply(&Write::Said {
            conversation,
            words: 500,
        });
    }
    let objects = store.lines.lines.objects().expect("reads");
    let mut names: Vec<String> = objects.iter().map(|(name, _)| name.to_hex()).collect();
    names.sort_unstable();
    let total: usize = objects
        .iter()
        .map(|(_, object)| prodrome_data::event::canonical_envelope(object).len())
        .sum();
    assert!(
        total < routes::MOST_CONTENT_BYTES,
        "the store fits one answer"
    );
    let all = suzatary_api::query::Hashes::parse(Some(&names.join(","))).expect("a set");
    assert_eq!(
        routes::content(&store.lines.lines, &all)
            .expect("under the bound")
            .objects
            .len(),
        names.len()
    );
    // A turn past the bound on its own: answered alone, refused beside another.
    store.apply(&Write::Said {
        conversation: 0,
        words: routes::MOST_CONTENT_BYTES + 10,
    });
    let objects = store.lines.lines.objects().expect("reads");
    let (large, _) = objects
        .iter()
        .find(|(_, object)| {
            prodrome_data::event::canonical_envelope(object).len() > routes::MOST_CONTENT_BYTES
        })
        .expect("the large line");
    let alone = suzatary_api::query::Hashes::parse(Some(&large.to_hex())).expect("a set");
    assert_eq!(
        routes::content(&store.lines.lines, &alone)
            .expect("one object is answered")
            .objects
            .len(),
        1
    );
    let mut two = [large.to_hex(), names[0].clone()];
    two.sort_unstable();
    let two = suzatary_api::query::Hashes::parse(Some(&two.join(","))).expect("a set");
    assert_eq!(
        routes::content(&store.lines.lines, &two)
            .expect_err("past the bound")
            .status(),
        suzatary_base::refusal::Status::BadRequest
    );
}

/// A store whose prints are its objects' reprints and more, as a file written by an older printer
/// is: what a content answer sends of each is longer than its reprint.
struct Padded<'a>(&'a dyn suzatary_store::store::Prodrome<LineEvent>);

const PAD: usize = 40_000;

impl suzatary_store::store::Reads<LineEvent> for Padded<'_> {
    fn objects(
        &self,
    ) -> Result<Vec<(Hash, Envelope<LineEvent>)>, suzatary_store::store::StoreError> {
        self.0.objects()
    }
    fn literals(
        &self,
        names: &[Hash],
    ) -> Result<Vec<Option<String>>, suzatary_store::store::StoreError> {
        Ok(self
            .0
            .literals(names)?
            .into_iter()
            .map(|l| l.map(|l| format!("{l}{}", " ".repeat(PAD))))
            .collect())
    }
    fn excluded(&self) -> Result<BTreeSet<Hash>, suzatary_store::store::StoreError> {
        self.0.excluded()
    }
    fn tips(&self) -> Result<Vec<Hash>, suzatary_store::store::StoreError> {
        self.0.tips()
    }
    fn verify(&self) -> Vec<String> {
        self.0.verify()
    }
}

impl suzatary_store::store::Prodrome<LineEvent> for Padded<'_> {
    fn append(&self, event: LineEvent) -> Result<Hash, suzatary_store::store::StoreError> {
        self.0.append(event)
    }
    fn accept(
        &self,
        objects: &[(Hash, String)],
    ) -> Result<Vec<Hash>, suzatary_store::store::StoreError> {
        self.0.accept(objects)
    }
    fn locked(
        &self,
    ) -> Result<Box<dyn suzatary_store::store::WriteLock + '_>, suzatary_store::store::StoreError>
    {
        self.0.locked()
    }
}

/// A node's size is what the content answer sends of it, the store's own print, never its
/// reprint: a store whose prints are longer than their reprints still answers every ask a tab
/// makes by those sizes, where asks sized by the reprint would pass the bound and be refused.
#[test]
fn a_node_is_sized_by_the_bytes_its_content_answer_sends() {
    let mut store = Writer::new();
    for n in 0..30 {
        store.apply(&Write::Said {
            conversation: n % 3,
            words: 10,
        });
    }
    let padded = Padded(&store.lines.lines);
    let conversations = suzatary_lines::secretary::conversations::Conversations {
        lines: &padded,
        ..store.lines.conversations()
    };
    let ledgers = Ledgers::new();
    let books = ledgers.books();
    let skeleton = skeleton_at(books, conversations, &Since::Nothing, now(), Cut::Whole);
    let names: Vec<Hash> = skeleton
        .nodes
        .iter()
        .map(|n| Hash::new(n.hash.clone()).expect("a name"))
        .collect();
    let sent = padded.literals(&names).expect("reads");
    for (node, literal) in skeleton.nodes.iter().zip(&sent) {
        assert_eq!(
            Some(node.size),
            literal.as_ref().map(String::len),
            "{} is sized by what is sent",
            node.hash
        );
    }
    let reprinted: usize = store
        .lines
        .lines
        .literals(&names)
        .expect("reads")
        .iter()
        .flatten()
        .map(String::len)
        .sum();
    assert!(
        reprinted < routes::MOST_CONTENT_BYTES,
        "sized by reprint, every line would go in one ask"
    );
    let sizes: BTreeMap<String, usize> = skeleton
        .nodes
        .iter()
        .map(|n| (n.hash.clone(), n.size))
        .collect();
    assert!(
        sizes.values().sum::<usize>() > routes::MOST_CONTENT_BYTES,
        "and that ask would pass the bound"
    );
    assert_eq!(
        fetched(conversations, &sizes).len(),
        names.len(),
        "every ask by the skeleton's sizes is answered"
    );
}

/// What a replica holds of the lines' content as a tab takes it: the skeleton pulled whole and
/// landed, then each node's content, a literal held as a print and a husk taken in its place;
/// and where the content was every literal, a purge of every dead key, as a tab that fetched a
/// line's words before its key died husks them.
fn replica_of(
    store: &Writer,
    content: impl Fn(&BTreeMap<String, usize>) -> BTreeMap<String, Content>,
    purge: bool,
) -> suzatary_lines::secretary::held_replica::HeldReplica {
    let ledgers = Ledgers::new();
    let books = ledgers.books();
    let skeleton = skeleton_at(
        books,
        store.lines.conversations(),
        &Since::Nothing,
        now(),
        Cut::Whole,
    );
    let sizes = skeleton
        .nodes
        .iter()
        .map(|n| (n.hash.clone(), n.size))
        .collect();
    let mut replica = suzatary_lines::secretary::held_replica::HeldReplica::default();
    take_piece(&mut replica, skeleton, 1);
    let _ = replica.land();
    let (mut prints, mut husks) = (Vec::new(), Vec::new());
    for (hash, object) in content(&sizes) {
        let name = Hash::new(hash).expect("a name");
        match object {
            Content::Literal { literal, .. } => prints.push((name, literal.into_bytes())),
            Content::Husk { husk, .. } => husks.push((name, husk)),
        }
    }
    replica.lines.hold(prints, &[]);
    replica
        .take_husks(husks)
        .expect("every husk is its node's line, opened by no key held");
    if purge {
        let owed = replica.owed(&BTreeSet::new());
        let _ = replica.forget(owed);
    }
    replica
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// A DEVICE HOLDING HUSKS READS WHAT ONE HOLDING EVERY LITERAL READS: a replica that took
    /// the husks the box answered for lines no key it sends opens reads every conversation as a
    /// replica that took every literal and purged the dead keys, and holds as husks the same
    /// lines; so a superseded or erased slot's words need never leave the box.
    #[test]
    fn law_a_replica_of_husks_reads_as_one_of_every_literal(
        script in prop::collection::vec(write(), 1..24),
    ) {
        let mut store = Writer::new();
        for write in &script {
            store.apply(write);
        }
        let mut husked = replica_of(&store, |sizes| fetched(store.lines.conversations(), sizes), false);
        let mut whole = replica_of(
            &store,
            |sizes| {
                let names: Vec<Hash> = sizes.keys().map(|h| Hash::new(h.clone()).expect("a name")).collect();
                names
                    .iter()
                    .zip(store.lines.lines.literals(&names).expect("reads"))
                    .map(|(name, literal)| {
                        let (hash, literal) = (name.to_hex(), literal.expect("held"));
                        (hash.clone(), Content::Literal { hash, literal })
                    })
                    .collect()
            },
            true,
        );
        let read = |replica: &mut suzatary_lines::secretary::held_replica::HeldReplica| {
            format!("{:?}", replica.lines.read().0.expect("reads"))
        };
        prop_assert_eq!(read(&mut husked), read(&mut whole));
        prop_assert_eq!(husked.bare(), whole.bare());
        let husks = |replica: &suzatary_lines::secretary::held_replica::HeldReplica| {
            replica.kept().husks.keys().copied().collect::<BTreeSet<_>>()
        };
        prop_assert_eq!(husks(&husked), husks(&whole));
    }
}

/// An erased line's words are not in what the box answers for it: its content is its husk.
#[test]
fn an_erased_line_is_answered_as_its_husk() {
    let mut store = Writer::new();
    store.apply(&Write::Said {
        conversation: 0,
        words: 400,
    });
    store.apply(&Write::Erased { conversation: 0 });
    let husked = replica_of(
        &store,
        |sizes| fetched(store.lines.conversations(), sizes),
        false,
    );
    assert!(
        !husked.kept().husks.is_empty(),
        "the erased line came as its husk"
    );
}

/// The prune's dry run counts as dead exactly the husked lines every key of which is retired and
/// destroyed, the rest of the husked lines as waiting on the sweep, and writes nothing.
#[test]
fn the_prune_census_counts_the_dead_lines_and_writes_nothing() {
    use suzatary_store::store::Doc as _;
    let mut store = Writer::new();
    store.apply(&Write::Said {
        conversation: 0,
        words: 400,
    });
    store.apply(&Write::Said {
        conversation: 1,
        words: 400,
    });
    store.apply(&Write::Erased { conversation: 0 });
    let before = store.lines.lines.objects().expect("reads");
    let graph = store.lines.lines.graph().expect("reads");
    let names: Vec<Hash> = before.iter().map(|(name, _)| *name).collect();
    let husked =
        suzatary_lines::secretary::husks::husks(store.lines.conversations(), &graph, &names)
            .expect("husks");
    let census = prune::census(store.lines.conversations(), 0).expect("a census");
    assert_eq!(census.all.objects, before.len());
    assert!(
        census.dead.is_empty(),
        "an erased key is still held: {census:?}"
    );
    assert_eq!(census.retired.objects, husked.len(), "{census:?}");

    for name in husked.keys() {
        let line = graph
            .dag()
            .get(name)
            .and_then(|object| object.event())
            .expect("a line");
        for key in line.keys() {
            store.lines.keys.remove(key).expect("destroyed");
        }
    }
    let census = prune::census(store.lines.conversations(), 0).expect("a census");
    assert_eq!(census.dead, husked.keys().copied().collect::<BTreeSet<_>>());
    assert!(
        census.retired.objects == 0 && census.husks < census.dead_bytes,
        "{census:?}"
    );
    assert_eq!(
        store.lines.lines.objects().expect("reads"),
        before,
        "a dry run writes nothing"
    );
}

/// A replica's pull, piece by piece from its frontier, landed.
fn pulled_again(
    store: &Writer,
    mut replica: suzatary_lines::secretary::held_replica::HeldReplica,
    books: Books<'_>,
) -> suzatary_lines::secretary::held_replica::HeldReplica {
    loop {
        let since = match replica.rows().holding().replica().frontier().digest() {
            Some(digest) => Since::Frontier(Token::parse(&digest.to_hex()).expect("a digest")),
            None => Since::Nothing,
        };
        let piece = skeleton_at(
            books,
            store.lines.conversations(),
            &since,
            now(),
            Cut::Whole,
        );
        let rest = piece.rest;
        take_piece(&mut replica, piece, 1);
        if rest == 0 {
            let _ = replica.land();
            return replica;
        }
    }
}

/// A replica that held a key the box then retired, and none of the lines it opened, takes the
/// husks of those lines when its purge asks for them before it forgets the key: a husk is
/// refused only where a live key held opens it. The purge then forgets the key, and the replica
/// holds the keys the box sends and no other (the browser scene `rescrub`'s law).
#[test]
fn a_purge_takes_the_husks_of_the_lines_whose_keys_it_owes() {
    use suzatary_lines::secretary::held_replica::{HeldReplica, NotAnAnswer};
    use suzatary_lines::secretary::outlines::{Nodes, Scope};
    let mut store = Writer::new();
    store.apply(&Write::Said {
        conversation: 0,
        words: 300,
    });
    store.apply(&Write::Said {
        conversation: 1,
        words: 300,
    });
    let ledgers = Ledgers::new();
    let books = ledgers.books();
    let replica = HeldReplica::pulled(|_| -> Result<_, NotAnAnswer> {
        Ok(skeleton_at(
            books,
            store.lines.conversations(),
            &Since::Nothing,
            now(),
            Cut::Whole,
        ))
    })
    .expect("pulled");
    let held_before = replica.rows().holding().keys().iter().count();
    assert!(
        held_before > 0,
        "the replica holds the keys of the lines it read"
    );
    store.apply(&Write::Erased { conversation: 0 });
    let mut replica = pulled_again(&store, replica, books);
    let owed: BTreeSet<_> = replica.owed(&BTreeSet::new());
    assert!(!owed.is_empty(), "the erasure leaves keys owed");
    let sizes = replica
        .lacking(&Scope::Nodes(Nodes::Naming(owed.clone())))
        .into_iter()
        .map(|node| (node.hash, node.size))
        .collect();
    let content = fetched(store.lines.conversations(), &sizes);
    assert!(
        content.values().any(|c| matches!(c, Content::Husk { .. })),
        "the purge asks for husks"
    );
    replica
        .take(content.into_values().collect())
        .expect("a husk of a line whose only keys are owed is taken");
    let _ = replica.forget(owed);
    let sent = skeleton_at(
        books,
        store.lines.conversations(),
        &Since::Nothing,
        now(),
        Cut::Whole,
    )
    .keys;
    let held: BTreeSet<String> = replica
        .rows()
        .holding()
        .keys()
        .iter()
        .map(|(name, _)| name.as_str().to_owned())
        .collect();
    assert_eq!(
        held,
        sent.keys().cloned().collect::<BTreeSet<_>>(),
        "the replica holds the box's keys and no other"
    );
}

/// What a pull says it brings is what it brings: the first piece's `size`, the weight of every
/// object it lacks (each weighed once for the store's heads), is the sum of the weights the
/// pieces then send, for the skeleton as for the objects' pull.
#[test]
fn a_pull_s_size_is_the_weight_its_pieces_send() {
    let mut store = Writer::new();
    for n in 0..40 {
        store.apply(&Write::Said {
            conversation: n % 3,
            words: 40 + n,
        });
    }
    store.apply(&Write::Erased { conversation: 1 });
    let ledgers = Ledgers::new();
    let books = ledgers.books();
    let (mut since, mut sent, mut said) = (Since::Nothing, 0usize, None);
    loop {
        let piece = skeleton_at(
            books,
            store.lines.conversations(),
            &since,
            now(),
            crate::scene::cut_of(2000),
        );
        said.get_or_insert(piece.size);
        sent += piece.weight;
        if piece.rest == 0 {
            break;
        }
        since = Since::Frontier(Token::parse(&piece.frontier.digest).expect("a digest"));
    }
    assert_eq!(said, Some(sent), "the skeleton");
    let (mut since, mut sent, mut said) = (Since::Nothing, 0usize, None);
    loop {
        let piece = routes::store_objects_since(
            &store.lines.lines,
            &since,
            books,
            now(),
            crate::scene::cut_of(2000),
        )
        .expect("a piece");
        said.get_or_insert(piece.size);
        sent += piece.weight;
        if piece.rest == 0 {
            break;
        }
        since = Since::Frontier(Token::parse(&piece.objects.frontier.digest).expect("a digest"));
    }
    assert_eq!(said, Some(sent), "the objects' pull");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// A pull from what a replica holds sends the skeleton in the order a pull from nothing
    /// sends it, less what is held: the order is one per head set, and a piece's is its
    /// restriction, wherever the replica's down-set ends.
    #[test]
    fn law_a_piece_is_sent_in_the_whole_order_less_what_is_held(
        script in prop::collection::vec(write(), 1..24),
        held_first in 0..64usize,
    ) {
        let mut store = Writer::new();
        for write in &script {
            store.apply(write);
        }
        let ledgers = Ledgers::new();
    let books = ledgers.books();
        let hashes = |since: &Since| -> Vec<String> {
            skeleton_at(books, store.lines.conversations(), since, now(), Cut::Whole)
                .nodes
                .iter()
                .map(|node| node.hash.clone())
                .collect()
        };
        let whole = hashes(&Since::Nothing);
        let objects = store.lines.lines.objects().expect("reads");
        // A replica holds a down-set: a prefix of the store's order.
        let held: BTreeSet<Hash> = objects.iter().take(held_first).map(|(name, _)| *name).collect();
        let since = since_of(&ledgers.frontiers, &objects, &held);
        let less: Vec<String> = whole.into_iter().filter(|hash| !held.iter().any(|name| name.to_hex() == *hash)).collect();
        prop_assert_eq!(hashes(&since), less);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// A CONVERSATION IS READ WHOLE OR NOT AT ALL: the order of its turns, what is queued and the
    /// claim are readings of every line its skeleton names. A tab holding all of it but one line
    /// reads nothing and says what it lacks; holding all of it, it reads them as the box does.
    #[test]
    fn law_a_tab_reads_a_conversation_only_whole(
        script in prop::collection::vec(write(), 1..24),
    ) {
        use suzatary_lines::secretary::held_replica::Whole;
        let mut store = Writer::new();
        for write in &script {
            store.apply(write);
        }
        let conversations = store.lines.conversations();
        let mut whole = replica_of(&store, |sizes| fetched(conversations, sizes), false);
        for id in transcript::keys(conversations).expect("keys") {
            let boxed = transcript::read(conversations, &id).expect("the box reads it");
            let Some(Whole::Read(Ok(tab))) = whole.transcript(&id) else {
                panic!("a tab holding every line reads {id}");
            };
            prop_assert_eq!(tab.turn_lines(), boxed.turn_lines());
            prop_assert_eq!(tab.queued(), boxed.queued());
            prop_assert_eq!(tab.state(), boxed.state());

            let last = boxed.lines().last().expect("a line").name.to_hex();
            let mut window = replica_of(
                &store,
                |sizes| {
                    let mut fetched = fetched(conversations, sizes);
                    fetched.remove(&last);
                    fetched
                },
                false,
            );
            prop_assert!(
                matches!(window.transcript(&id), Some(Whole::Lacking(1))),
                "a window of {} reads nothing",
                id
            );
        }
    }
}

/// The fixture's store of the box's size (`known_pull::store`, half of it reseals), pulled by
/// pieces of the route's own size: every conversation the device then reads has a closed frontier.
#[test]
fn every_conversation_of_the_known_store_pulled_has_a_closed_frontier() {
    let lines = crate::known_pull::store();
    let ledgers = Ledgers::new();
    let books = ledgers.books();
    let replica = suzatary_lines::secretary::held_replica::HeldReplica::pulled(|since| {
        let since = if since.is_empty() {
            Since::Nothing
        } else {
            Since::Frontier(Token::parse(since).expect("a digest"))
        };
        Ok::<_, suzatary_lines::secretary::held_replica::NotAnAnswer>(skeleton_at(
            books,
            lines.conversations(),
            &since,
            now(),
            Cut::piece(),
        ))
    })
    .expect("pulled");
    let outlines = replica.outlines();
    let open: Vec<&ConversationId> = outlines
        .outlines()
        .map(|(id, _)| id)
        .filter(|id| {
            matches!(
                outlines.frontier(id),
                Some(suzatary_lines::secretary::outlines::Frontier::Open(_))
            )
        })
        .collect();
    assert!(
        outlines.outlines().count() > 1,
        "the store's conversations read"
    );
    assert_eq!(open, Vec::<&ConversationId>::new());
}

/// The stream a device draws from what `replica` holds, every page of it, after fetching the
/// content of the lines it chooses.
fn drawn(
    store: &Writer,
    replica: &mut suzatary_lines::secretary::held_replica::HeldReplica,
) -> Option<Vec<suzatary_topics::wire::topics::StreamRound>> {
    use suzatary_lines::secretary::held_lines::Part;
    use suzatary_topics::secretary::stream;
    let counted = if replica.holds_all_said() {
        Counted::Every
    } else {
        Counted::SoFar
    };
    let topics = suzatary_topics::secretary::topics::reading::Reading::default();
    let chosen = BTreeSet::new();
    let names = stream::choose(
        replica.outlines().outlines(),
        counted,
        &topics,
        &chosen,
        100,
    )
    .expect("chooses")
    .objects();
    let sizes: BTreeMap<String, usize> = names
        .iter()
        .filter_map(|name| replica.outlines().node(name))
        .map(|node| (node.hash.clone(), node.size))
        .collect();
    replica
        .take(
            fetched(store.lines.conversations(), &sizes)
                .into_values()
                .collect(),
        )
        .expect("taken");
    let (outlines, held) = replica.reading();
    stream::stream(
        outlines.outlines(),
        |id, turn, objects| held.part(id, Part::Round(turn), objects),
        counted,
        &topics,
        &chosen,
        100,
        &suzatary_topics::secretary::readings::Dress::BARE,
    )
    .expect("drawn")
    .map(|stream| stream.rounds)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Over a store delivered piece by piece, what the stream draws after each landing is the
    /// newest rounds of the whole, each drawn as the whole draws it: no round is older than one
    /// left out, and none calls words lost that a later piece holds.
    #[test]
    fn law_each_piece_draws_the_newest_rounds_of_the_whole(
        script in prop::collection::vec(write(), 1..24),
        budget in 200..4000usize,
    ) {
        let mut store = Writer::new();
        for write in &script {
            store.apply(write);
        }
        let ledgers = Ledgers::new();
        let books = ledgers.books();
        let mut replica = suzatary_lines::secretary::held_replica::HeldReplica::default();
        let mut since = Since::Nothing;
        let mut readings = Vec::new();
        loop {
            let piece = skeleton_at(books, store.lines.conversations(), &since, now(), crate::scene::cut_of(budget));
            let rest = piece.rest;
            since = Since::Frontier(Token::parse(&piece.frontier.digest).expect("a digest"));
            take_piece(&mut replica, piece, 1);
            let _ = replica.land();
            prop_assert_eq!(replica.holds_all_said(), rest == 0);
            readings.push(drawn(&store, &mut replica));
            if rest == 0 {
                break;
            }
        }
        let whole = readings.pop().flatten().expect("the whole says its rounds");
        for reading in readings.iter().flatten() {
            prop_assert!(!reading.is_empty(), "a part said there is no round");
            prop_assert!(
                whole.ends_with(reading),
                "drew {:#?}\nnot the newest of {:#?}", reading, whole
            );
        }
    }
}
