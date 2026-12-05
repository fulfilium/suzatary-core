//! The inbox as a device holds it: its skeleton, and the literals fetched by name. A reading is
//! of every object a fold reads, or it is [`Standing::Fetching`] what it waits for, never a
//! reading of part. What the headers say alone ([`InboxReplica::open`]) needs no literal.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;
use prodrome_data::fold::Order as _;
use suzatary_store::replica::prints::Prints;
use suzatary_store::replica::skeletal::{Header, Skeletal, Skeleton};

use crate::secretary::phase::Phase;
use crate::wire::skeleton::InboxHeader;

impl Header for InboxHeader {
    fn genesis(&self) -> bool {
        matches!(self, InboxHeader::Structure { kind } if kind == "Genesis")
    }
}

impl InboxHeader {
    /// Whether a fold of the inbox reads the object's literal: a signature asserts nothing it
    /// reads.
    #[must_use]
    pub fn read_by_a_fold(&self) -> bool {
        !matches!(self, InboxHeader::Structure { kind } if kind == "Signed")
    }
}

type Node = Skeletal<InboxHeader>;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct InboxReplica {
    pub skeleton: Skeleton<InboxHeader>,
    pub prints: Prints,
}

/// What a reading of the inbox answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing<'r> {
    /// Each object a fold reads, with its literal: what the box's whole pull holds at the same
    /// skeleton.
    Whole(Vec<(&'r Hash, &'r str)>),
    /// The objects a fold reads whose literals are not held.
    Fetching(Vec<&'r Node>),
}

impl InboxReplica {
    /// The nodes of the landed skeleton a fold reads, with the literal each has where it is held.
    fn read_by_a_fold(&self) -> impl Iterator<Item = (&Node, Option<&str>)> {
        self.skeleton
            .landed()
            .into_iter()
            .filter(|node| node.header().read_by_a_fold())
            .map(|node| (node, self.prints.get(node_name(node))))
    }

    #[must_use]
    pub fn standing(&self) -> Standing<'_> {
        let mut whole = Vec::new();
        let mut lacking = Vec::new();
        for (node, literal) in self.read_by_a_fold() {
            match literal {
                Some(literal) => whole.push((node_name(node), literal)),
                None => lacking.push(node),
            }
        }
        if lacking.is_empty() {
            Standing::Whole(whole)
        } else {
            Standing::Fetching(lacking)
        }
    }

    /// The nodes a fold reads whose literals are not held.
    #[must_use]
    pub fn lacking(&self) -> Vec<&Node> {
        match self.standing() {
            Standing::Whole(_) => Vec::new(),
            Standing::Fetching(lacking) => lacking,
        }
    }

    /// [`InboxReplica::lacking`] in two parts: the objects of the proposals that wait on the
    /// owner, and the objects no proposal names, which every reading needs, then all the others.
    #[must_use]
    pub fn lacking_first(&self) -> (Vec<&Node>, Vec<&Node>) {
        let open = self.open();
        self.lacking()
            .into_iter()
            .partition(|node| match node.header() {
                InboxHeader::Structure { .. } => true,
                InboxHeader::Asked { proposal } | InboxHeader::Responded { proposal, .. } => {
                    open.contains(proposal)
                }
            })
    }

    /// The proposals that wait on the owner or on their own flow, as a fold shows them: asked,
    /// and either answered by nothing, or by the least named of the responses no other response
    /// of the proposal rests on, a try or a send that may have gone. Read from headers alone.
    #[must_use]
    pub fn open(&self) -> BTreeSet<String> {
        let nodes: BTreeMap<&Hash, &Node> = self
            .skeleton
            .landed()
            .into_iter()
            .map(|node| (node_name(node), node))
            .collect();
        let mut asked = BTreeSet::new();
        let mut responses: BTreeMap<&str, Vec<(&Hash, Phase)>> = BTreeMap::new();
        for node in nodes.values() {
            match node.header() {
                InboxHeader::Asked { proposal } => {
                    asked.insert(proposal.as_str());
                }
                InboxHeader::Responded { proposal, phase } => responses
                    .entry(proposal)
                    .or_default()
                    .push((node_name(node), *phase)),
                InboxHeader::Structure { .. } => {}
            }
        }
        asked
            .into_iter()
            .filter(|proposal| {
                let answers = responses.get(proposal).map_or(&[][..], Vec::as_slice);
                let shown = frontier(&nodes, answers)
                    .into_iter()
                    .min_by_key(|(name, _)| *name);
                shown.is_none_or(|(_, phase)| {
                    matches!(phase, Phase::Trying { .. } | Phase::MayHaveGone)
                })
            })
            .map(str::to_owned)
            .collect()
    }
}

fn node_name(node: &Node) -> &Hash {
    suzatary_store::replica::held::Node::name(node)
}

/// The responses that stand: none of the others rests on one, through whatever objects lie
/// between, and none is below another's phase, which is how an inflationary register reads.
fn frontier<'a>(
    nodes: &BTreeMap<&Hash, &Node>,
    answers: &[(&'a Hash, Phase)],
) -> Vec<(&'a Hash, Phase)> {
    let named: BTreeSet<&Hash> = answers.iter().map(|(name, _)| *name).collect();
    let mut below: BTreeSet<&Hash> = BTreeSet::new();
    for (name, _) in answers {
        let mut seen: BTreeSet<&Hash> = BTreeSet::new();
        let mut left: Vec<&Hash> = nodes
            .get(name)
            .into_iter()
            .flat_map(|node| suzatary_store::replica::held::Node::rests_on(*node))
            .collect();
        while let Some(at) = left.pop() {
            if !seen.insert(at) {
                continue;
            }
            if named.contains(at) {
                below.insert(at);
            }
            left.extend(
                nodes
                    .get(at)
                    .into_iter()
                    .flat_map(|node| suzatary_store::replica::held::Node::rests_on(*node)),
            );
        }
    }
    let tops: Vec<(&Hash, Phase)> = answers
        .iter()
        .filter(|(name, _)| !below.contains(name))
        .copied()
        .collect();
    tops.iter()
        .filter(|(_, phase)| {
            !tops
                .iter()
                .any(|(_, other)| phase.le(other) && !other.le(phase))
        })
        .copied()
        .collect()
}
