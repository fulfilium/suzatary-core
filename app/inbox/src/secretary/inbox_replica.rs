//! The inbox as a device holds it: its skeleton, and the literals fetched by name. A reading is
//! of every object a fold reads, or it is [`Standing::Fetching`] what it waits for, never a
//! reading of part. What the headers say alone ([`InboxReplica::open`]) needs no literal.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;
use prodrome_data::fold::Order as _;
use suzatary_skeleton::prints::Prints;
use suzatary_skeleton::reading;
use suzatary_skeleton::replica::{Header, Skeletal, Skeleton};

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
pub type Standing<'r> = reading::Standing<'r, InboxHeader>;

impl InboxReplica {
    #[must_use]
    pub fn standing(&self) -> Standing<'_> {
        reading::standing(
            self.skeleton.landed(),
            &self.prints,
            InboxHeader::read_by_a_fold,
        )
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
                InboxHeader::Asked { proposal }
                | InboxHeader::Responded { proposal, .. }
                | InboxHeader::Tapped { proposal } => open.contains(proposal),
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
                InboxHeader::Structure { .. } | InboxHeader::Tapped { .. } => {}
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
    let above = reading::above(nodes, &named);
    let tops: Vec<(&Hash, Phase)> = answers
        .iter()
        .filter(|(name, _)| above.contains(name))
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
