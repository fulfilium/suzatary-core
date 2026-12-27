//! What a replica wrote, each node with the box's answer. Every move is a join, so two tabs' moves
//! in any order hold the same writes. A write climbs from one turn to the next: a node written again
//! after its writing ended (let go, or refused for good) is unsent in the next turn, above every
//! answer of the turn before.
//!
//! THE ROLLBACK LAW (`app/store/tests/writes.rs`): with any set F of the writes refused for good,
//! what is believed is what would stand had the replica never written F or anything resting on F,
//! and the refusals name F exactly; `standing` keeps F.
//!
//! A write is here to bridge the time until the box's rows hold it. Rows that landed at a later epoch
//! than the box took it in are the box's word on it, whatever they hold: the write is over, it is
//! believed no longer, and a print keeps its name and drops its words ([`Writes::kept`]). At the
//! epoch it was taken in, or an earlier one, its row has only not landed, so it stands.
//!
//! A write resting on one refused for good or let go is held back by derivation, never by a stored
//! answer: it is held back exactly while something under it is refused or let go, so the box
//! taking what it rests on frees it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;
use prodrome_data::topo::{linear, reach};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::replica::held::Node;
use crate::replica::journal::Seen;

/// Why the box refused a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub enum Refusal {
    /// Posted again once its device is trusted.
    Trust,
    /// Posted again, and said once.
    Later,
    /// Held back, with everything resting on it.
    Final,
    /// Sealed under rules the box no longer seals by: held back as a final refusal is.
    Outdated,
}

impl Refusal {
    fn holds_back(self) -> bool {
        match self {
            Refusal::Final | Refusal::Outdated => true,
            Refusal::Trust | Refusal::Later => false,
        }
    }
}

/// How the box answered a node this replica wrote, or that the owner let it go. The order is the
/// join's within one turn: a refusal stands over the post it answered, letting a write go over every
/// refusal, and the box taking it over everything, in every turn, since a write the box holds must
/// never be hidden.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "AnswerForm", into = "AnswerForm")]
pub enum Answer {
    Unsent,
    Refused {
        kind: Refusal,
        /// The box's sentence.
        reason: String,
    },
    /// `epoch` is the latest of the box's store in which the box is known to have held it. Within
    /// one epoch the box holds all it held.
    Taken {
        epoch: u64,
    },
    /// The owner let it go after being shown it, while the box had not taken it: it stands nowhere
    /// and is not posted, and what rests on it is held back with it, named. Writing the node again
    /// starts its next turn.
    LetGo,
}

/// How a device prints an [`Answer`], and a write that is over. The arms are numbered as declared, so
/// a new one goes last and every earlier print reads the same.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum AnswerForm {
    Unsent,
    Refused {
        kind: Refusal,
        reason: String,
    },
    /// Taken in an epoch no print named: before every epoch. Read and never written; it goes with
    /// the next `FORM`, which no change may move while a device can hold an unsent write in this one.
    Taken,
    LetGo,
    TakenAt {
        epoch: u64,
    },
    /// The words are gone: only the name beside it is read.
    Over {
        epoch: u64,
    },
    /// `answer` in a turn after the first: the node was written again after its writing had ended.
    /// The first turn
    /// prints its answer alone.
    Again {
        turn: u32,
        answer: Box<AnswerForm>,
    },
}

impl From<Answer> for AnswerForm {
    fn from(answer: Answer) -> Self {
        match answer {
            Answer::Unsent => AnswerForm::Unsent,
            Answer::Refused { kind, reason } => AnswerForm::Refused { kind, reason },
            Answer::Taken { epoch } => AnswerForm::TakenAt { epoch },
            Answer::LetGo => AnswerForm::LetGo,
        }
    }
}

/// An answer beside the turn of the writing it answers: what a device keeps of a write, ordered as
/// the join orders it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "AnswerForm", into = "AnswerForm")]
pub struct Turned {
    pub turn: u32,
    pub answer: Answer,
}

impl Ord for Turned {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        place(self.turn, &self.answer).cmp(&place(other.turn, &other.answer))
    }
}

impl PartialOrd for Turned {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl From<Turned> for AnswerForm {
    fn from(Turned { turn, answer }: Turned) -> Self {
        match turn {
            0 => answer.into(),
            turn => AnswerForm::Again {
                turn,
                answer: Box::new(answer.into()),
            },
        }
    }
}

impl TryFrom<AnswerForm> for Turned {
    type Error = &'static str;

    fn try_from(form: AnswerForm) -> Result<Self, Self::Error> {
        let (turn, form) = match form {
            AnswerForm::Again { turn, answer } => (turn, *answer),
            form @ (AnswerForm::Unsent
            | AnswerForm::Refused { .. }
            | AnswerForm::Taken
            | AnswerForm::LetGo
            | AnswerForm::TakenAt { .. }
            | AnswerForm::Over { .. }) => (0, form),
        };
        Ok(Turned {
            turn,
            answer: form.try_into()?,
        })
    }
}

impl TryFrom<AnswerForm> for Answer {
    type Error = &'static str;

    fn try_from(form: AnswerForm) -> Result<Self, Self::Error> {
        match form {
            AnswerForm::Unsent => Ok(Answer::Unsent),
            AnswerForm::Refused { kind, reason } => Ok(Answer::Refused { kind, reason }),
            AnswerForm::Taken => Ok(Answer::Taken { epoch: 0 }),
            AnswerForm::LetGo => Ok(Answer::LetGo),
            AnswerForm::TakenAt { epoch } => Ok(Answer::Taken { epoch }),
            AnswerForm::Over { .. } => Err("a write that is over holds no words to answer"),
            AnswerForm::Again { .. } => Err("an answer names no turn"),
        }
    }
}

impl Answer {
    fn rank(&self) -> u8 {
        match self {
            Answer::Unsent => 0,
            Answer::Refused { .. } => 1,
            Answer::LetGo => 2,
            Answer::Taken { .. } => 3,
        }
    }
}

impl Ord for Answer {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (Answer::Refused { kind, reason }, Answer::Refused { kind: k, reason: r }) => {
                (kind, reason).cmp(&(k, r))
            }
            (Answer::Taken { epoch }, Answer::Taken { epoch: e }) => epoch.cmp(e),
            (a, b) => a.rank().cmp(&b.rank()),
        }
    }
}

impl PartialOrd for Answer {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Answer {
    fn is_final(&self) -> bool {
        match self {
            Answer::Refused { kind, .. } => kind.holds_back(),
            Answer::Unsent | Answer::Taken { .. } | Answer::LetGo => false,
        }
    }

    fn may_post(&self) -> bool {
        match self {
            Answer::Unsent => true,
            Answer::Refused { kind, .. } => !kind.holds_back(),
            Answer::Taken { .. } | Answer::LetGo => false,
        }
    }

    #[must_use]
    pub fn refusal(&self) -> Option<&str> {
        match self {
            Answer::Refused { kind, reason } if kind.holds_back() => Some(reason),
            Answer::Unsent | Answer::Refused { .. } | Answer::Taken { .. } | Answer::LetGo => None,
        }
    }

    /// Whether rows that landed at the epoch `landed` are the box's word on the write.
    #[must_use]
    pub fn over(&self, landed: u64) -> bool {
        match self {
            Answer::Taken { epoch } => *epoch < landed,
            Answer::Unsent | Answer::Refused { .. } | Answer::LetGo => false,
        }
    }

    /// Held back from every post, with what rests on it.
    fn holds_back(&self) -> bool {
        self.is_final() || *self == Answer::LetGo
    }
}

/// Where a held write stands; `Refused` is for good, in the box's words or those of what it rests on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "WriteStanding")]
pub enum Standing {
    Sending,
    AwaitingTrust,
    Refused { why: String },
}

/// When a write refused for now as dated ahead of the box's clock may be posted again, on this
/// device's clock, in milliseconds: the earliest instant of `dated` the box's clock has not reached,
/// `ahead` being how far this device's clock reads ahead of the box's. A write whose instant the
/// box's clock has passed waits for something else, so none such is due.
#[must_use]
pub fn due(dated: impl IntoIterator<Item = i64>, ahead: i64, now: i64) -> Option<i64> {
    dated
        .into_iter()
        .map(|at| at.saturating_add(ahead))
        .filter(|on| *on > now)
        .min()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Own<N> {
    pub node: N,
    /// How many times the node was written again after its writing had ended.
    pub turn: u32,
    pub answer: Answer,
}

/// What a replica keeps of a write: the whole of it, or the name alone of one that is over, so a tab
/// that slept through the taking does not post it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept<N> {
    Whole(Own<N>),
    Over { name: Hash, epoch: u64 },
}

impl<N: Node> Kept<N> {
    fn name(&self) -> &Hash {
        match self {
            Kept::Whole(own) => own.node.name(),
            Kept::Over { name, .. } => name,
        }
    }

    fn place(&self) -> Place<'_> {
        match self {
            Kept::Whole(own) => place(own.turn, &own.answer),
            Kept::Over { epoch, .. } => Place::Taken(*epoch, Words::Gone),
        }
    }
}

fn place(turn: u32, answer: &Answer) -> Place<'_> {
    match answer {
        Answer::Taken { epoch } => Place::Taken(*epoch, Words::Here(turn)),
        Answer::Unsent | Answer::Refused { .. } | Answer::LetGo => Place::Untaken(turn, answer),
    }
}

/// The join's order of what is kept of one write: the box's taking over every turn, then the later
/// turn, then the answer.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Place<'a> {
    Untaken(u32, &'a Answer),
    Taken(u64, Words),
}

/// At one epoch the write that is over stands above the one still taken.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Words {
    Here(u32),
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    Change,
    Signs(Hash),
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fit {
    pub most: usize,
    /// Bytes of the posted objects, as the post's body prints them.
    pub bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Writes<N>(BTreeMap<Hash, Kept<N>>);

impl<N> Default for Writes<N> {
    fn default() -> Self {
        Writes(BTreeMap::new())
    }
}

impl<N: Node> FromIterator<Kept<N>> for Writes<N> {
    fn from_iter<I: IntoIterator<Item = Kept<N>>>(kept: I) -> Self {
        let mut writes = Writes::default();
        for kept in kept {
            writes.take(kept);
        }
        writes
    }
}

impl<N: Node> Writes<N> {
    #[must_use]
    pub fn of(owned: &[Own<N>]) -> Self {
        let mut writes = Writes::default();
        writes.apply(owned);
        writes
    }

    pub fn iter(&self) -> impl Iterator<Item = &Own<N>> {
        self.0.values().filter_map(|kept| match kept {
            Kept::Whole(own) => Some(own),
            Kept::Over { .. } => None,
        })
    }

    fn get(&self, name: &Hash) -> Option<&Own<N>> {
        match self.0.get(name)? {
            Kept::Whole(own) => Some(own),
            Kept::Over { .. } => None,
        }
    }

    /// What a print keeps beside rows that landed at the epoch `landed`: a write that is over by its
    /// name alone.
    pub fn kept(&self, landed: u64) -> impl Iterator<Item = Kept<N>> {
        self.0.values().map(move |kept| match kept {
            Kept::Whole(own) => match own.answer {
                Answer::Taken { epoch } if own.answer.over(landed) => Kept::Over {
                    name: *own.node.name(),
                    epoch,
                },
                Answer::Unsent | Answer::Refused { .. } | Answer::Taken { .. } | Answer::LetGo => {
                    kept.clone()
                }
            },
            Kept::Over { .. } => kept.clone(),
        })
    }

    /// The name of each write not let go that rows landed at the epoch `landed` hold or that still
    /// bridges to them, its words here or gone.
    pub fn names<'w>(
        &'w self,
        held: impl Fn(&Hash) -> bool + 'w,
        landed: u64,
    ) -> impl Iterator<Item = &'w Hash> {
        self.0.values().filter_map(move |kept| {
            let (name, stands) = match kept {
                Kept::Whole(own) => (
                    own.node.name(),
                    own.answer != Answer::LetGo && !own.answer.over(landed),
                ),
                Kept::Over { name, .. } => (name, false),
            };
            (stands || held(name)).then_some(name)
        })
    }

    /// Whether `name` is a write whose words are gone.
    #[must_use]
    pub fn forgot(&self, name: &Hash) -> bool {
        matches!(self.0.get(name), Some(Kept::Over { .. }))
    }

    pub fn join(&mut self, other: &Self) {
        for kept in other.0.values() {
            self.take(kept.clone());
        }
    }

    fn lacks(&self, kept: &Kept<N>) -> bool {
        self.0
            .get(kept.name())
            .is_none_or(|held| kept.place() > held.place())
    }

    fn take(&mut self, kept: Kept<N>) {
        if self.lacks(&kept) {
            self.0.insert(*kept.name(), kept);
        }
    }

    pub fn write(&mut self, nodes: Vec<N>) -> Vec<Own<N>> {
        let owned = self.writing(nodes);
        self.apply(&owned);
        owned
    }

    /// The box's word on each write held, in the turn it is in. An answer for a node not written
    /// here is passed over.
    pub fn answered(&mut self, answers: impl IntoIterator<Item = (Hash, Answer)>) -> Vec<Own<N>> {
        self.answered_in(answers, |own| Some(own.turn))
    }

    /// The box's answers to a post that carried each node of `posted` in the turn named there, so
    /// one that comes after its node was written again stays with the turn it answers. An answer for
    /// a node not posted is passed over.
    pub fn answered_post(
        &mut self,
        posted: &BTreeMap<Hash, u32>,
        answers: impl IntoIterator<Item = (Hash, Answer)>,
    ) -> Vec<Own<N>> {
        self.answered_in(answers, |own| posted.get(own.node.name()).copied())
    }

    fn answered_in(
        &mut self,
        answers: impl IntoIterator<Item = (Hash, Answer)>,
        turn: impl Fn(&Own<N>) -> Option<u32>,
    ) -> Vec<Own<N>> {
        let owned: Vec<Own<N>> = answers
            .into_iter()
            .filter_map(|(name, answer)| {
                let own = self.get(&name)?;
                Some(Own {
                    node: own.node.clone(),
                    turn: turn(own)?,
                    answer,
                })
            })
            .collect();
        self.apply(&owned);
        owned
    }

    /// The turn `name` is held in: the first for one not held.
    #[must_use]
    pub fn turn(&self, name: &Hash) -> u32 {
        self.get(name).map_or(0, |own| own.turn)
    }

    /// What the box's record of refusals says of the writes held. It names a write by its bytes
    /// alone, so it speaks of the first writing; a later one hears from its own post.
    pub fn refused(
        &mut self,
        refused: BTreeMap<Hash, (crate::receipt::Grounds, String)>,
    ) -> Vec<Own<N>> {
        let answers: Vec<(Hash, Answer)> = refused
            .into_iter()
            .filter(|(name, _)| {
                self.get(name)
                    .is_some_and(|own| own.turn == 0 && !own.answer.is_final())
            })
            .map(|(name, (grounds, reason))| {
                let kind = grounds.kind();
                (name, Answer::Refused { kind, reason })
            })
            .collect();
        self.answered(answers)
    }

    /// The moves of writing `nodes`, read, not taken: what [`Writes::write`] applies. A node whose
    /// writing has ended (let go, or refused for good) is unsent in its next turn; any other keeps
    /// its turn, where a write of it again moves nothing.
    #[must_use]
    pub fn writing(&self, nodes: Vec<N>) -> Vec<Own<N>> {
        nodes
            .into_iter()
            .map(|node| {
                let turn = self.get(node.name()).map_or(0, |own| {
                    own.turn.saturating_add(u32::from(own.answer.holds_back()))
                });
                Own {
                    node,
                    turn,
                    answer: Answer::Unsent,
                }
            })
            .collect()
    }

    /// Each write named that the box has not taken, let go, with every untaken write resting on
    /// one (a signature rests on what it signs).
    pub fn let_go(&mut self, names: &BTreeSet<Hash>) -> Vec<Own<N>> {
        let owned = self.letting_go(names);
        self.apply(&owned);
        owned
    }

    /// The moves of [`Writes::let_go`], read, not taken.
    #[must_use]
    pub fn letting_go(&self, names: &BTreeSet<Hash>) -> Vec<Own<N>> {
        self.untaken_over(|own| names.contains(own.node.name()))
            .into_iter()
            .map(|own| Own {
                node: own.node.clone(),
                turn: own.turn,
                answer: Answer::LetGo,
            })
            .collect()
    }

    /// The untaken writes that are `first`, and every untaken write resting on one, each after those
    /// it rests on.
    fn untaken_over(&self, first: impl Fn(&Own<N>) -> bool) -> Vec<&Own<N>> {
        let mut above: BTreeMap<&Hash, Vec<&Hash>> = BTreeMap::new();
        for own in self.untaken() {
            for parent in own.node.rests_on() {
                above.entry(parent).or_default().push(own.node.name());
            }
        }
        let over: BTreeMap<&Hash, Vec<&Hash>> = reach(
            self.untaken()
                .filter(|own| first(own))
                .map(|own| own.node.name()),
            |&name| above.get(name).into_iter().flatten().copied(),
        )
        .into_iter()
        .filter_map(|name| Some((name, self.get(name)?.node.rests_on().iter().collect())))
        .collect();
        linear(&over)
            .expect("a name is the hash of its node, so no node rests on itself")
            .into_iter()
            .filter_map(|name| self.get(name))
            .collect()
    }

    /// The writes the box can never take as they are, beside rows that landed at the epoch `landed`
    /// and hold what `held` says: each rests on a name that neither the rows nor a write standing
    /// here supplies, or on such a write.
    pub fn stranded(&self, held: impl Fn(&Hash) -> bool, landed: u64) -> Vec<&N> {
        let supplied =
            |name: &Hash| held(name) || self.get(name).is_some_and(|own| !own.answer.over(landed));
        self.untaken_over(|own| !held(own.node.name()) && !own.node.rests_on().iter().all(supplied))
            .into_iter()
            .map(|own| &own.node)
            .collect()
    }

    /// What is known of the write `name` that spells a decision's event, beside rows that landed at
    /// the epoch `landed` and hold what `held` says: held back from the box, taken by it, or landed:
    /// the rows hold it, or are the box's later word on it.
    #[must_use]
    pub fn seen(&self, name: &Hash, held: impl Fn(&Hash) -> bool, landed: u64) -> Seen {
        let own = self.get(name);
        if held(name) || self.forgot(name) || own.is_some_and(|own| own.answer.over(landed)) {
            return Seen::Landed;
        }
        let unsent = self
            .held()
            .into_iter()
            .find(|(node, _)| node.name() == name);
        match (unsent, own.map(|own| &own.answer)) {
            (Some((_, standing)), _) => Seen::Unsent { standing },
            (None, Some(Answer::Taken { .. })) => Seen::Taken,
            (None, None | Some(Answer::Unsent | Answer::Refused { .. } | Answer::LetGo)) => {
                Seen::Nowhere
            }
        }
    }

    /// The answer of each untaken write that rows of the epoch `epoch` hold, as `held` says: the box
    /// took it, though its receipt was lost.
    #[must_use]
    pub fn proven(&self, held: impl Fn(&Hash) -> bool, epoch: u64) -> Vec<(Hash, Answer)> {
        self.untaken()
            .map(|own| *own.node.name())
            .filter(held)
            .map(|name| (name, Answer::Taken { epoch }))
            .collect()
    }

    /// The writes the box has not taken and the owner has not let go, signatures included: what
    /// letting every write go loses.
    pub fn untaken(&self) -> impl Iterator<Item = &Own<N>> {
        self.iter()
            .filter(|own| matches!(own.answer, Answer::Unsent | Answer::Refused { .. }))
    }

    /// THE HELD SET: exactly [`Writes::untaken`], each with where it stands.
    #[must_use]
    pub fn held(&self) -> Vec<(&N, Standing)> {
        let back: BTreeMap<&Hash, String> = self
            .refusals()
            .into_iter()
            .map(|(own, _, why)| (own.name(), why))
            .collect();
        self.iter()
            .filter_map(|own| {
                let standing = match (&own.answer, back.get(own.node.name())) {
                    (Answer::Taken { .. } | Answer::LetGo, _) => return None,
                    (_, Some(why)) => Standing::Refused { why: why.clone() },
                    (Answer::Unsent, None) => Standing::Sending,
                    (Answer::Refused { kind, reason }, None) => match kind {
                        Refusal::Trust => Standing::AwaitingTrust,
                        Refusal::Later => Standing::Sending,
                        Refusal::Final | Refusal::Outdated => Standing::Refused {
                            why: reason.clone(),
                        },
                    },
                };
                Some((&own.node, standing))
            })
            .collect()
    }

    /// How many of `owned` [`Writes::apply`] would move.
    #[must_use]
    pub fn moves(&self, owned: &[Own<N>]) -> usize {
        owned
            .iter()
            .filter(|own| self.lacks(&Kept::Whole((*own).clone())))
            .count()
    }

    pub fn apply(&mut self, owned: &[Own<N>]) {
        for own in owned {
            self.take(Kept::Whole(own.clone()));
        }
    }

    /// The writes not `held` by rows that landed at the epoch `landed` nor over there, less those of
    /// a prodrome in `gone`, let go, or resting on either.
    pub fn standing(
        &self,
        held: impl Fn(&Hash) -> bool,
        landed: u64,
        gone: &BTreeSet<Hash>,
    ) -> Vec<&Own<N>> {
        let mine = self.bridging(held, landed);
        let blocked = self.blocked(&mine, gone, |answer| *answer == Answer::LetGo);
        mine.into_iter()
            .filter(|n| !blocked.contains(n.name()))
            .filter_map(|n| self.get(n.name()))
            .collect()
    }

    pub fn believed(
        &self,
        held: impl Fn(&Hash) -> bool,
        landed: u64,
        gone: &BTreeSet<Hash>,
    ) -> Vec<&N> {
        let mine = self.bridging(held, landed);
        let blocked = self.blocked(&mine, gone, Answer::holds_back);
        mine.into_iter()
            .filter(|n| !blocked.contains(n.name()))
            .collect()
    }

    /// The writes not `held` that the box may still take.
    pub fn unsent(&self, held: impl Fn(&Hash) -> bool) -> Vec<&N> {
        let mine = self.mine(held);
        let blocked = self.blocked(&mine, &BTreeSet::new(), Answer::holds_back);
        mine.into_iter()
            .filter(|n| {
                !blocked.contains(n.name())
                    && self.get(n.name()).is_some_and(|own| own.answer.may_post())
            })
            .collect()
    }

    /// Every write a refusal for good holds back, including each untaken write resting on one or
    /// on a write the owner let go, so no write is held back unsaid.
    #[must_use]
    pub fn refusals(&self) -> Vec<(&N, Refusal, String)> {
        let let_go: BTreeSet<&Hash> = self
            .iter()
            .filter(|own| own.answer == Answer::LetGo)
            .map(|own| own.node.name())
            .collect();
        let mut back: BTreeMap<&Hash, (&N, Refusal, String)> = self
            .iter()
            .filter_map(|own| match &own.answer {
                Answer::Refused { kind, reason } if kind.holds_back() => {
                    Some((own.node.name(), (&own.node, *kind, reason.clone())))
                }
                Answer::Unsent | Answer::Refused { .. } | Answer::Taken { .. } | Answer::LetGo => {
                    None
                }
            })
            .collect();
        loop {
            let more: Vec<(&Hash, (&N, Refusal, String))> = self
                .untaken()
                .filter(|own| !back.contains_key(own.node.name()))
                .filter_map(|own| {
                    let rests_on = own.node.rests_on();
                    let held = |p: &&Hash| back.contains_key(p) || let_go.contains(p);
                    let parent = rests_on.iter().find(held)?;
                    let (kind, why) = match back.get(parent) {
                        Some((_, kind, reason)) => (*kind, format!("the box refused: {reason}")),
                        None => (Refusal::Final, "was let go".to_owned()),
                    };
                    Some((
                        own.node.name(),
                        (
                            &own.node,
                            kind,
                            format!("it rests on {parent}, which {why}"),
                        ),
                    ))
                })
                .collect();
            if more.is_empty() {
                return back.into_values().collect();
            }
            back.extend(more);
        }
    }

    /// Every write refused as [`Refusal::Later`], with its sentence.
    #[must_use]
    pub fn waiting(&self) -> Vec<(&N, String)> {
        self.iter()
            .filter_map(|own| match &own.answer {
                Answer::Refused {
                    kind: Refusal::Later,
                    reason,
                } => Some((&own.node, reason.clone())),
                Answer::Unsent | Answer::Refused { .. } | Answer::Taken { .. } | Answer::LetGo => {
                    None
                }
            })
            .collect()
    }

    /// The unsent changes no signature written here covers; a signature refused for good covers
    /// nothing.
    pub fn unsigned(&self, held: impl Fn(&Hash) -> bool, role: impl Fn(&N) -> Role) -> Vec<&N> {
        let signed: BTreeSet<Hash> = self
            .iter()
            .filter(|own| !own.answer.holds_back())
            .filter_map(|own| match role(&own.node) {
                Role::Signs(node) => Some(node),
                Role::Change | Role::Other => None,
            })
            .collect();
        self.unsent(held)
            .into_iter()
            .filter(|n| !signed.contains(n.name()) && role(n) == Role::Change)
            .collect()
    }

    /// [`Writes::unsent`] in posts that each fit `fit`, each node beside its signatures. A node
    /// posted before its parent's post waits for the next exchange. A heavier group goes alone.
    pub fn pieces(
        &self,
        held: impl Fn(&Hash) -> bool,
        role: impl Fn(&N) -> Role,
        fit: Fit,
        weight: impl Fn(&N) -> usize,
    ) -> Vec<Vec<&N>> {
        let unsent = self.unsent(held);
        let names: BTreeSet<&Hash> = unsent.iter().map(|n| n.name()).collect();
        let mut signatures: BTreeMap<Hash, Vec<&N>> = BTreeMap::new();
        let mut rest: Vec<&N> = Vec::new();
        for n in unsent {
            match role(n) {
                Role::Signs(node) if names.contains(&node) => {
                    signatures.entry(node).or_default().push(n);
                }
                Role::Signs(_) | Role::Change | Role::Other => rest.push(n),
            }
        }
        let mut pieces: Vec<(Vec<&N>, usize)> = Vec::new();
        for n in rest {
            let mut group = vec![n];
            group.extend(signatures.remove(n.name()).unwrap_or_default());
            let heavy: usize = group.iter().map(|n| weight(n)).sum();
            match pieces.last_mut() {
                Some((piece, bytes))
                    if piece.len() + group.len() <= fit.most && *bytes + heavy <= fit.bytes =>
                {
                    piece.extend(group);
                    *bytes += heavy;
                }
                Some(_) | None => pieces.push((group, heavy)),
            }
        }
        pieces.into_iter().map(|(piece, _)| piece).collect()
    }

    fn bridging(&self, held: impl Fn(&Hash) -> bool, landed: u64) -> Vec<&N> {
        let over = |name: &Hash| self.get(name).is_some_and(|own| own.answer.over(landed));
        self.mine(|name| held(name) || over(name))
    }

    fn mine(&self, held: impl Fn(&Hash) -> bool) -> Vec<&N> {
        self.iter()
            .map(|own| &own.node)
            .filter(|n| !held(n.name()))
            .collect()
    }

    fn blocked<'n>(
        &self,
        mine: &[&'n N],
        gone: &BTreeSet<Hash>,
        stops: impl Fn(&Answer) -> bool,
    ) -> BTreeSet<&'n Hash> {
        let mut blocked: BTreeSet<&Hash> = mine
            .iter()
            .filter(|n| {
                n.prodrome().is_some_and(|p| gone.contains(p))
                    || self.get(n.name()).is_some_and(|own| stops(&own.answer))
            })
            .map(|n| n.name())
            .collect();
        // A write the box took is never hidden, whatever it rests on.
        let taken = |n: &N| {
            self.get(n.name())
                .is_some_and(|own| matches!(own.answer, Answer::Taken { .. }))
        };
        loop {
            let more: Vec<&Hash> = mine
                .iter()
                .filter(|n| {
                    !blocked.contains(n.name())
                        && !taken(n)
                        && n.rests_on().iter().any(|p| blocked.contains(p))
                })
                .map(|n| n.name())
                .collect();
            if more.is_empty() {
                return blocked;
            }
            blocked.extend(more);
        }
    }
}
