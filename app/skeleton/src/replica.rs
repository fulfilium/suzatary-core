//! A device's replica of a store pulled as a skeleton: each node is an object's name, what it
//! rests on, its size and a header, and its literal is content held beside it (`prints`). A store
//! gives its header ([`Header`]); nothing here names a Suzatary store.

use std::collections::BTreeSet;

use prodrome_data::event::Hash;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use suzatary_store::replica::form::{self, DeltaForm, Name, RowForm, hash};
use suzatary_store::replica::held::{Node, Said};
use suzatary_store::replica::objects::{NoKeys, Printed};
use suzatary_store::replica::pulling::{Delta, Pulling};
use suzatary_store::replica::row::Row;
use suzatary_store::snapshot::{self, NotASnapshot, Unprinted};

use crate::node::Parts;
use crate::wire::{Frontier, Heads, SinceRead};

/// What a store's fold reads of an object without its literal.
pub trait Header: Clone + Serialize + DeserializeOwned {
    /// Whether the object is a prodrome's genesis, which every other object of it rests on.
    fn genesis(&self) -> bool;
}

/// A name in an answer that is no name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0} is no name")]
pub struct NotAnAnswer(String);

/// An object without its literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skeletal<H> {
    name: Hash,
    rests_on: Vec<Hash>,
    prodrome: Option<Hash>,
    size: usize,
    header: H,
}

impl<H: Header> Skeletal<H> {
    /// # Errors
    /// [`NotAnAnswer`] for a name or a parent that is no name.
    pub fn read(parts: Parts<H>) -> Result<Self, NotAnAnswer> {
        let name = Hash::new(parts.hash.clone()).map_err(|_| NotAnAnswer(parts.hash))?;
        let rests_on = parts
            .parents
            .into_iter()
            .map(|p| Hash::new(p.clone()).map_err(|_| NotAnAnswer(p)))
            .collect::<Result<_, _>>()?;
        Ok(Skeletal {
            prodrome: parts.header.genesis().then_some(name),
            name,
            rests_on,
            size: parts.size,
            header: parts.header,
        })
    }
}

impl<H> Skeletal<H> {
    /// The bytes of its literal as the box prints it.
    #[must_use]
    pub fn size(&self) -> usize {
        self.size
    }

    #[must_use]
    pub fn header(&self) -> &H {
        &self.header
    }
}

impl<H: Clone> Node for Skeletal<H> {
    fn name(&self) -> &Hash {
        &self.name
    }

    fn rests_on(&self) -> &[Hash] {
        &self.rests_on
    }

    fn prodrome(&self) -> Option<&Hash> {
        self.prodrome.as_ref()
    }
}

/// One piece of a skeleton pull, as the box answers it.
#[derive(Debug, Clone)]
pub struct Answer<H> {
    pub heads: Heads,
    pub geneses: Vec<String>,
    pub epoch: u64,
    pub nodes: Vec<Parts<H>>,
    pub since: SinceRead,
    pub frontier: Frontier,
}

impl Heads {
    /// The heads named; `held` where the answer names none.
    ///
    /// # Errors
    /// [`NotAnAnswer`] for a name that is no name.
    pub fn read(
        &self,
        held: impl FnOnce() -> BTreeSet<Hash>,
    ) -> Result<BTreeSet<Hash>, NotAnAnswer> {
        match self {
            Heads::Held => Ok(held()),
            Heads::These { heads } => heads
                .iter()
                .map(|h| Hash::new(h.clone()).map_err(|_| NotAnAnswer(h.clone())))
                .collect(),
        }
    }
}

/// What `answer` says, its names read once. `held` is the heads of the replica it is asked of,
/// which an answer that names none (`Heads::Held`) means.
///
/// # Errors
/// [`NotAnAnswer`] for a name in the answer that is no name.
pub fn said<H: Header>(
    answer: Answer<H>,
    held: impl FnOnce() -> BTreeSet<Hash>,
) -> Result<Said<Skeletal<H>>, NotAnAnswer> {
    let name = |text: String| Hash::new(text.clone()).map_err(|_| NotAnAnswer(text));
    let Answer {
        heads,
        geneses,
        epoch,
        nodes,
        since,
        frontier,
    } = answer;
    Ok(Said {
        heads: heads.read(held)?,
        geneses: geneses.into_iter().map(name).collect::<Result<_, _>>()?,
        epoch,
        nodes: nodes
            .into_iter()
            .map(Skeletal::read)
            .collect::<Result<_, _>>()?,
        since,
        digest: name(frontier.digest)?,
        count: u64::try_from(frontier.count).unwrap_or(u64::MAX),
    })
}

/// The rows of a skeleton pull.
pub type SkeletonRows<H> = Pulling<Skeletal<H>, NoKeys>;

/// One move of the rows.
pub type SkeletonDelta<H> = Delta<Skeletal<H>, NoKeys>;

/// A replica of a skeleton: each pull lands whole.
#[derive(Debug, Clone, PartialEq)]
pub struct Skeleton<H> {
    rows: SkeletonRows<H>,
}

impl<H: Clone> Default for Skeleton<H> {
    fn default() -> Self {
        Skeleton {
            rows: Pulling::default(),
        }
    }
}

impl<H: Header> Skeleton<H> {
    #[must_use]
    pub fn rows(&self) -> &SkeletonRows<H> {
        &self.rows
    }

    /// The answer kept as a piece beside the landed row, heard at `fetched_at`.
    ///
    /// # Errors
    /// [`NotAnAnswer`] for a name in the answer that is no name; the replica holds what it held.
    pub fn piece(
        &mut self,
        answer: Answer<H>,
        fetched_at: u64,
    ) -> Result<SkeletonDelta<H>, NotAnAnswer> {
        let said = said(answer, || self.rows.holding().replica().read().heads())?;
        Ok(self.rows.piece(said, NoKeys, fetched_at))
    }

    pub fn land(&mut self) -> SkeletonDelta<H> {
        self.rows.land()
    }

    pub fn start_over(&mut self) -> SkeletonDelta<H> {
        self.rows.start_over()
    }

    pub fn apply(&mut self, delta: &SkeletonDelta<H>) {
        self.rows.apply(delta);
    }

    /// What `other` holds joined in.
    pub fn join(&mut self, other: &Self) {
        self.rows.join(&other.rows);
    }

    /// Every node the landed row holds and the box still serves.
    #[must_use]
    pub fn landed(&self) -> Vec<&Skeletal<H>> {
        self.rows.landed().replica().read().nodes().collect()
    }
}

/// A skeleton node as the device prints it.
#[derive(Serialize, Deserialize)]
pub struct NodeForm {
    name: Name,
    rests_on: Vec<Name>,
    prodrome: Option<Name>,
    size: usize,
    /// The header in JSON: the store's own wire form.
    header: String,
}

type RowFormOf = RowForm<NodeForm, ()>;

/// What a snapshot of a skeleton replica prints.
#[derive(Serialize, Deserialize)]
pub struct Given {
    landed: RowFormOf,
    landings: u64,
    pending: RowFormOf,
}

impl<H: Header> snapshot::Held for Skeleton<H> {
    type Given = Given;
    /// 3: the landed and pending rows, each node with its size and header, every name as its 32
    /// bytes.
    const FORM: u32 = 3;

    fn given(&self) -> Given {
        Given {
            landed: row_form(self.rows.landed()),
            landings: self.rows.landings(),
            pending: row_form(self.rows.pending()),
        }
    }

    fn of_given(given: Given) -> Result<Self, String> {
        Ok(Skeleton {
            rows: Pulling::of(
                row_of(given.landed)?,
                given.landings,
                row_of(given.pending)?,
            ),
        })
    }
}

/// `delta` as a frame of the log: the snapshot's form, then the delta in postcard.
///
/// # Errors
/// [`Unprinted`] where the delta does not print.
pub fn frame<H: Header>(delta: &SkeletonDelta<H>) -> Result<Vec<u8>, Unprinted> {
    let form: DeltaForm<RowFormOf, ()> = form::delta_form(delta, row_form, |n| match *n {});
    snapshot::print(<Skeleton<H> as snapshot::Held>::FORM, &form)
}

/// The delta `bytes` print. A frame of another form is [`NotASnapshot::Form`], as a snapshot of
/// another form is.
///
/// # Errors
/// [`NotASnapshot`] where `bytes` hold no frame of this form.
pub fn unframe<H: Header>(bytes: &[u8]) -> Result<SkeletonDelta<H>, NotASnapshot> {
    let form: DeltaForm<RowFormOf, ()> =
        snapshot::read(<Skeleton<H> as snapshot::Held>::FORM, bytes)?;
    form::delta_of(form, row_of, |(): &()| {
        Err("a skeleton holds no key to let go".to_owned())
    })
    .map_err(NotASnapshot::Refused)
}

impl<H: Header> Printed for Skeletal<H> {
    /// 4: the rows of a store that also holds what this replica wrote, with the policy heard.
    const FORM: u32 = 4;
    type Form = NodeForm;

    fn form(&self) -> NodeForm {
        node_form(self)
    }

    fn of_form(form: NodeForm) -> Result<Self, String> {
        node_of(&form)
    }
}

fn row_form<H: Header>(row: &Row<Skeletal<H>, NoKeys>) -> RowFormOf {
    form::row_form(row, node_form, |_| ())
}

fn row_of<H: Header>(form: RowFormOf) -> Result<Row<Skeletal<H>, NoKeys>, String> {
    form::row_of(form, |node| node_of(&node), |()| Ok(NoKeys))
}

fn node_form<H: Header>(node: &Skeletal<H>) -> NodeForm {
    NodeForm {
        name: node.name.to_digest(),
        rests_on: node.rests_on.iter().map(|p| p.to_digest()).collect(),
        prodrome: node.prodrome.as_ref().map(|p| p.to_digest()),
        size: node.size,
        header: serde_json::to_string(&node.header)
            .unwrap_or_else(|_| unreachable!("a header prints as JSON")),
    }
}

fn node_of<H: Header>(form: &NodeForm) -> Result<Skeletal<H>, String> {
    Ok(Skeletal {
        name: hash(&form.name),
        rests_on: form.rests_on.iter().map(hash).collect(),
        prodrome: form.prodrome.as_ref().map(hash),
        size: form.size,
        header: serde_json::from_str(&form.header).map_err(|e| e.to_string())?,
    })
}
