//! The inbox: a prodrome of its own schema ([`InboxEvent`]), each proposal's state register a
//! machine that only climbs ([`crate::secretary::phase::Phase`]). Readings take no lock; only
//! writes ask a negation, under the inbox's one lock.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::Dag;
use prodrome_dag::registers::Node;
use prodrome_data::event::{Actor, Envelope, Hash, TodoId, mk_sealed, seal_hash};
use prodrome_data::instant::FplError;
use prodrome_data::literal::{Call, Datetime, ProdromeError, Value};
use prodrome_data::policy::Everything;
use prodrome_data::stamp::Stamp;
use prodrome_fpl::fpl::{self, Standing, link_term};
use prodrome_term::fpl::{Env, mk_absent};
use prodrome_term::term::{KernelF, Term, TermF};
use prodrome_todo::payload::spec_field;
use suzatary_todo::wire::todo::Fulfillment;

use crate::content_id::ContentId;
use crate::secretary::acts::Act;
use crate::secretary::inbox_event::{InboxEvent, Said};
use crate::secretary::inbox_reading::{Answer, Conflict, Reading};
use crate::secretary::inbox_registers::{
    ContentRegister, InboxRegisters, StateRegister, TapRegister,
};
use crate::secretary::proposal::{Proposal, Reasons, Remembering};
use crate::secretary::proposer::Proposer;
use crate::secretary::responded::{Done, Performed, ReadFields, Responded, Tried, Withdrawal};
use crate::secretary::tap_held::TapHeld;
use crate::secretary::tapped::Tapped;
use crate::secretary::turn::{Origin, Turn, Yes};
use prodrome_data::literal::codec::{Constructor, Fields, Literal, Sum};
use suzatary_base::reference::{ProposalRef, TodoRef};
use suzatary_base::refusal::Refusal;
use suzatary_health::health::plugin::PluginName;
use suzatary_services::plugin::Release;
use suzatary_signatures::chain_set::ChainSet;
use suzatary_store::store::Prodrome;

/// Its fulfillment at the set's instant, priced through `set`.
#[must_use]
pub fn value(
    object: &Object,
    set: &ChainSet<'_>,
) -> Option<suzatary_todo::wire::todo::Fulfillment> {
    let price = object.price.as_ref().ok()?;
    match link_term(price, &fpl::Prodrome::Legacy, set.stores())
        .fulfillment(set.instant(), &Env::new())
    {
        Standing::Term(value) => Some(Fulfillment::of_value(value)),
        Standing::OnLoop => Some(Fulfillment::of_value(None)),
        Standing::Unknown(_) => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub proposer: Proposer,
    /// The act, whole: what the card shows is what a submit performs.
    pub proposal: Proposal,
    pub reasons: Reasons,
    pub asked: ProposalRef,
    pub price: Price,
}

/// What prices a proposal: the todo it serves, or a spec of its own where it serves none.
#[derive(Debug, Clone, PartialEq)]
pub enum Price {
    /// Priced as this todo: stored `serves=<todo>, spec=None`.
    Serves(TodoRef),
    /// Its own spec: stored `serves=None, spec=<term>`, the empty term as `spec=None`.
    Own(Term),
}

impl Price {
    #[must_use]
    pub fn unpriced() -> Self {
        Price::Own(mk_absent())
    }

    #[must_use]
    pub fn serves(&self) -> Option<&TodoRef> {
        match self {
            Price::Serves(todo) => Some(todo),
            Price::Own(_) => None,
        }
    }

    /// Its term: `RefIn(<chain>, <todo>)` for a todo it serves, else its own spec.
    #[must_use]
    pub fn term(&self) -> Term {
        match self {
            Price::Serves(TodoRef { chain, id }) => Term::new(TermF::Ref {
                store: Some(chain.as_str().to_owned()),
                entity: id.as_str().to_owned(),
            }),
            Price::Own(spec) => spec.clone(),
        }
    }

    fn fields(&self) -> [Value; 2] {
        match self {
            Price::Serves(todo) => [todo.to_value(), Value::None],
            Price::Own(spec) if matches!(spec.out(), TermF::Kernel(KernelF::Absent)) => {
                [Value::None, Value::None]
            }
            Price::Own(spec) => [Value::None, spec.to_value()],
        }
    }

    fn of_fields(mut fields: Fields) -> Result<Self, ProdromeError> {
        match (
            fields.get::<Option<TodoRef>>("serves")?,
            spec_field(fields.call(), "spec")?,
        ) {
            (Some(todo), None) => Ok(Price::Serves(todo)),
            (None, spec) => Ok(spec.map_or_else(Price::unpriced, Price::Own)),
            (Some(todo), Some(_)) => Err(ProdromeError::invalid(format!(
                "{}: it serves {todo}, which prices it, so it carries no spec of its own",
                fields.name()
            ))),
        }
    }
}

impl Asked {
    /// Whether asking it again later is a new request; a box's proposal recurs only when episodic.
    #[must_use]
    pub fn recurs(&self) -> bool {
        self.proposal.recurs() && (self.proposer != Proposer::Box || self.proposal.episodic())
    }
}

/// By hand: it stores the proposer as the constructor's name, `reasons` as two fields and `price`
/// as two.
impl Literal for Asked {
    const CONSTRUCTORS: &'static [Constructor] = &[ASKED, NOTICED, TRIAGED, OFFERED];

    fn to_value(&self) -> Value {
        let (constructor, values) = self.arm();
        prodrome_data::literal::codec::record(constructor, values)
    }

    fn from_value(value: Value) -> Result<Self, ProdromeError> {
        Self::from_arm(&mut prodrome_data::literal::codec::call(value)?)
    }
}

impl Sum for Asked {
    fn arm(&self) -> (Constructor, Vec<Value>) {
        let [serves, spec] = self.price.fields();
        let asked = [
            self.proposal.to_value(),
            self.reasons.why().to_owned().to_value(),
            self.reasons.sources().to_vec().to_value(),
            self.asked.to_value(),
            serves,
            spec,
        ];
        match &self.proposer {
            Proposer::Secretary => (ASKED, asked.into()),
            Proposer::Box => (NOTICED, asked.into()),
            Proposer::Triage => (TRIAGED, asked.into()),
            Proposer::Plugin(name) => (
                OFFERED,
                std::iter::once(name.as_str().to_owned().to_value())
                    .chain(asked)
                    .collect(),
            ),
        }
    }

    fn position(&self) -> usize {
        match self.proposer {
            Proposer::Secretary => 0,
            Proposer::Box => 1,
            Proposer::Triage => 2,
            Proposer::Plugin(_) => 3,
        }
    }

    fn from_arm(call: &mut Call) -> Result<Self, ProdromeError> {
        let value = Value::Call(Call::new(
            call.name.clone(),
            std::mem::take(&mut call.fields),
        ));
        let mut fields = Fields::among(value, "Asked", Self::CONSTRUCTORS)?;
        let name = fields.name().to_owned();
        let invalid = |failed: String| ProdromeError::invalid(format!("{name}: {failed}"));
        let reasons = Reasons::new(fields.get::<String>("why")?, fields.get("sources")?)
            .map_err(|failed| invalid(failed.to_string()))?;
        let proposer = match name.as_str() {
            "Asked" => Proposer::Secretary,
            "Noticed" => Proposer::Box,
            "Triaged" => Proposer::Triage,
            "Offered" => Proposer::Plugin(
                PluginName::parse(&fields.get::<String>("plugin")?)
                    .map_err(|failed| invalid(failed.to_string()))?,
            ),
            other => return Err(prodrome_data::literal::codec::no_arm("Asked", other)),
        };
        Ok(Asked {
            proposer,
            proposal: fields.get("act")?,
            reasons,
            asked: fields.get("asked")?,
            price: Price::of_fields(fields)?,
        })
    }
}

pub const ASKED: Constructor = (
    "Asked",
    &["act", "why", "sources", "asked", "serves", "spec"],
);
pub(crate) const NOTICED: Constructor = (
    "Noticed",
    &["act", "why", "sources", "asked", "serves", "spec"],
);
pub(crate) const TRIAGED: Constructor = (
    "Triaged",
    &["act", "why", "sources", "asked", "serves", "spec"],
);
pub(crate) const OFFERED: Constructor = (
    "Offered",
    &["plugin", "act", "why", "sources", "asked", "serves", "spec"],
);

/// What a proposal's name hashes: its act, with the instant when the act recurs or the card takes
/// another's place. Never stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Identity {
    Once(Proposal),
    Recurring { at: Datetime, proposal: Proposal },
}

pub(crate) const RECURRING: prodrome_data::literal::codec::Constructor =
    ("Recurring", &["at", "act"]);

impl Identity {
    #[must_use]
    pub fn of(asked: &Asked, at: Datetime) -> Self {
        if asked.recurs() {
            Identity::Recurring {
                at,
                proposal: asked.proposal.clone(),
            }
        } else {
            Identity::Once(asked.proposal.clone())
        }
    }
}

// By hand: it prints as the proposal itself, or as a call around it.
impl Literal for Identity {
    fn to_value(&self) -> Value {
        match self {
            Identity::Once(proposal) => proposal.to_value(),
            Identity::Recurring { at, proposal } => prodrome_data::literal::codec::record(
                RECURRING,
                vec![at.to_value(), proposal.to_value()],
            ),
        }
    }

    fn from_value(value: Value) -> Result<Self, ProdromeError> {
        if prodrome_data::literal::codec::arm(&value)? == RECURRING.0 {
            let mut fields = prodrome_data::literal::codec::Fields::of(value, RECURRING)?;
            Ok(Identity::Recurring {
                at: fields.get("at")?,
                proposal: fields.get("act")?,
            })
        } else {
            Proposal::from_value(value).map(Identity::Once)
        }
    }
}

/// A proposal's name: `p` and the first 32 hex digits of its `Identity`'s content id.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    prodrome_data::literal::codec::Literal,
    prodrome_json::FromJson,
)]
#[literal(crate = prodrome_data)]
#[serde(try_from = "String", into = "String")]
pub struct ProposalId(TodoId);

impl TryFrom<String> for ProposalId {
    type Error = ProdromeError;
    fn try_from(text: String) -> Result<Self, ProdromeError> {
        Self::new(text)
    }
}

impl From<ProposalId> for String {
    fn from(id: ProposalId) -> String {
        id.0.as_str().to_owned()
    }
}

impl ProposalId {
    #[must_use]
    pub fn of(asked: &Asked, at: Datetime) -> Self {
        Self::named(&ContentId::of(&Identity::of(asked, at)))
    }

    /// The name of the card that takes `old`'s place: by the old card's instant, so the same
    /// replacement tried again is the same card.
    fn replacing(old: &Object, asked: &Asked) -> Self {
        Self::named(&ContentId::of(&Identity::Recurring {
            at: old.at,
            proposal: asked.proposal.clone(),
        }))
    }

    fn named(content: &ContentId<Identity>) -> Self {
        Self(TodoId::new(format!("p{}", &content.as_str()[..32])).expect("hex is a todo id"))
    }

    pub fn new(text: impl Into<String>) -> Result<Self, ProdromeError> {
        TodoId::new(text).map(Self)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The name every sink gives the effect this proposal asks for.
    #[must_use]
    pub fn effect(&self) -> suzatary_base::effect_name::EffectName {
        suzatary_base::effect_name::EffectName::of_proposal(self.as_str())
    }
}

impl AsRef<str> for ProposalId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl std::fmt::Display for ProposalId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub id: ProposalId,
    pub at: Datetime,
    pub asked: Asked,
    /// Every response, each after every one it descends from.
    pub responses: Vec<Responded>,
    /// The names of its writes that no other write of it descends from: what a tap on it rests on.
    pub heads: Vec<Hash>,
    /// The names of the box's writes that no later one of them descends from: what a drawing of it shows.
    pub said: Vec<Hash>,
    /// The names of the box's writes that a later one of them descends from.
    pub under: Vec<Hash>,
    pub reading: Reading,
    /// The taps of its tap register that no response answers: what the executor performs.
    pub taps: Vec<TapHeld>,
    /// The yes this content was given, once the box has answered it.
    pub yes: Option<Yes>,
    pub origin: Origin,
    /// Its askings' price (`Least` of each), unlinked; an error costs only this proposal.
    pub price: Result<Term, FplError>,
}

impl Object {
    /// Whether it still waits on its person and nothing they tapped is unanswered.
    #[must_use]
    pub fn untapped(&self) -> bool {
        self.reading.performs() && self.taps.is_empty()
    }

    /// Whether nobody has answered it, with a response or with a tap the executor has yet to perform.
    #[must_use]
    pub fn unanswered(&self) -> bool {
        matches!(self.reading, Reading::Standing) && self.taps.is_empty()
    }

    /// How many times a tap performed it; a flow and the response that ended it count once.
    #[must_use]
    pub fn tries(&self) -> usize {
        let before = std::iter::once(None).chain(self.responses.iter().map(Some));
        self.responses
            .iter()
            .zip(before)
            .filter(|(response, before)| {
                matches!(response, Responded::Tried { .. } | Responded::Done(_))
                    && !matches!(
                        before,
                        Some(Responded::Tried {
                            tried: Tried::Running { .. },
                            ..
                        })
                    )
            })
            .count()
    }
}

/// A check as the reading finds it, above a send that may have gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    reason: String,
}

impl Check {
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl ReadFields for Check {
    fn body(&self) -> (Constructor, Vec<Value>) {
        (("Checked", &["reason"]), vec![self.reason.to_value()])
    }
}

/// How a look ended, as one sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Looked {
    said: String,
}

impl Looked {
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// The end `response` is to a look; none for a response that says the same of every act.
    fn of(looked: &Act, response: &Responded) -> Option<Self> {
        let said = match response {
            Responded::Done(Done::Acted { what }) => what.clone(),
            Responded::Tried { tried, .. } => format!(
                "Could not {}: {}",
                looked.sentence(Release::none()),
                tried.said()?
            ),
            Responded::Done(
                Done::Sent { .. }
                | Done::Applied { .. }
                | Done::MayHaveGone { .. }
                | Done::Found { .. },
            )
            | Responded::Checked(())
            | Responded::Dismissed { .. }
            | Responded::Withdrawn(_) => return None,
            Responded::Looked(never) => match *never {},
        };
        Some(Self { said })
    }
}

impl ReadFields for Looked {
    fn body(&self) -> (Constructor, Vec<Value>) {
        (("Looked", &["said"]), vec![self.said.to_value()])
    }
}

/// A proposal's reading holds a check with no send that may have gone beneath it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("it checks a send that nothing says may have gone")]
pub struct Unchecked;

/// Every proposal, its registers read; one unreadable proposal costs only itself (law 44).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fold {
    objects: BTreeMap<ProposalId, Object>,
    unasked: BTreeSet<ProposalId>,
    /// Every settled proposal a migration removed, its kind no longer read: not a finding.
    removed: BTreeSet<ProposalId>,
    /// Each object's id by its content's name and by its act's name, the least on a tie.
    named: BTreeMap<ProposalId, ProposalId>,
}

fn responded(stamp: &Stamp<InboxEvent>) -> Option<&Responded> {
    match &stamp.event.said {
        Said::Responded(responded) => Some(responded),
        Said::Asked(_) | Said::Tapped(_) | Said::Removed => None,
    }
}

fn checked<'s>(stream: &'s [Stamp<InboxEvent>], check: &Stamp<InboxEvent>) -> Option<&'s str> {
    stream
        .iter()
        .rev()
        .filter(|earlier| check.descends(earlier))
        .find_map(|earlier| match responded(earlier) {
            Some(Responded::Done(Done::MayHaveGone { reason })) => Some(reason.as_str()),
            _ => None,
        })
}

/// A state write as the reading holds it; `None` for a check with no send beneath it.
fn answer(
    asked: &Proposal,
    stream: &[Stamp<InboxEvent>],
    stamp: &Stamp<InboxEvent>,
) -> Option<Answer> {
    let stored = responded(stamp)?;
    if let Some(looked) = asked.look().and_then(|act| Looked::of(act, stored)) {
        return Some(Answer {
            name: stamp.name,
            at: stamp.event.at,
            response: Responded::Looked(looked),
        });
    }
    let response = match stored {
        Responded::Looked(never) => match *never {},
        Responded::Tried { attempt, tried } => Responded::Tried {
            attempt: *attempt,
            tried: tried.clone(),
        },
        Responded::Done(done) => Responded::Done(done.clone()),
        Responded::Checked(()) => Responded::Checked(Check {
            reason: checked(stream, stamp)?.to_owned(),
        }),
        Responded::Dismissed { reason } => Responded::Dismissed {
            reason: reason.clone(),
        },
        Responded::Withdrawn(withdrawal) => Responded::Withdrawn(withdrawal.clone()),
    };
    Some(Answer {
        name: stamp.name,
        at: stamp.event.at,
        response,
    })
}

fn object(id: &ProposalId, stream: &[Stamp<InboxEvent>]) -> Option<Object> {
    let registers = prodrome_dag::fold::read(stream, None, &Everything);
    let (at, asked) = registers
        .content
        .reading::<ContentRegister>()
        .into_iter()
        .find_map(|stamp| match &stamp.event.said {
            Said::Asked(asked) => Some((stamp.event.at, asked.as_ref().clone())),
            Said::Responded(_) | Said::Tapped(_) | Said::Removed => None,
        })?;
    let price = prodrome_reading::fold::price::<InboxEvent>(&registers).and_then(|price| {
        price.ok_or_else(|| FplError("an asked proposal prices as nothing".to_owned()))
    });
    let answers = registers
        .state
        .reading::<StateRegister>()
        .into_iter()
        .map(|stamp| answer(&asked.proposal, stream, stamp))
        .collect::<Option<Vec<Answer>>>();
    let reading = answers.map_or(Reading::Unreadable(Unchecked), |answers| {
        let mut answers = answers.into_iter();
        match (answers.next(), answers.next()) {
            (None, _) => Reading::Standing,
            (Some(one), None) => Reading::One(one),
            (Some(first), Some(second)) => Reading::Conflict(Conflict {
                first,
                second,
                rest: answers.collect(),
            }),
        }
    });
    let (said, under) = said(stream);
    Some(Object {
        id: id.clone(),
        at,
        asked,
        responses: stream.iter().filter_map(responded).cloned().collect(),
        heads: prodrome_dag::registers::heads(stream),
        said,
        under,
        reading,
        taps: unanswered_taps(stream, &registers),
        yes: yes(stream, &registers),
        origin: Origin::New,
        price,
    })
}

/// The last tap that asked for what the card asks now and that a response descends from. A tap
/// under an earlier asking is a yes to that asking.
fn yes(stream: &[Stamp<InboxEvent>], registers: &InboxRegisters<'_>) -> Option<Yes> {
    let asked = registers.content.reading::<ContentRegister>();
    stream
        .iter()
        .rev()
        .filter(|tap| matches!(&tap.event.said, Said::Tapped(answer) if answer.performs()))
        .filter(|tap| asked.iter().all(|asked| tap.descends(asked)))
        .find_map(|tap| {
            let answered = stream
                .iter()
                .find(|later| responded(later).is_some() && later.descends(tap))?;
            Some(Yes {
                by: tap.event.actor.clone(),
                at: tap.event.at.min(answered.event.at),
            })
        })
}

/// The box's writes that no later write of the box descends from, and the others.
fn said(stream: &[Stamp<InboxEvent>]) -> (Vec<Hash>, Vec<Hash>) {
    let all: Vec<Stamp<InboxEvent>> = stream
        .iter()
        .filter(|stamp| !matches!(stamp.event.said, Said::Tapped(_)))
        .cloned()
        .collect();
    let newest = prodrome_dag::registers::heads(&all);
    let under = all
        .into_iter()
        .map(|stamp| stamp.name)
        .filter(|hash| !newest.contains(hash))
        .collect();
    (newest, under)
}

/// The taps no response descends from: a response written after a tap answers it, one written
/// beside it does not.
fn unanswered_taps(stream: &[Stamp<InboxEvent>], registers: &InboxRegisters<'_>) -> Vec<TapHeld> {
    registers
        .tap
        .reading::<TapRegister>()
        .into_iter()
        .filter(|tap| {
            !stream
                .iter()
                .any(|later| responded(later).is_some() && later.descends(tap))
        })
        .filter_map(|tap| match &tap.event.said {
            Said::Tapped(answer) => Some(TapHeld {
                name: tap.name,
                at: tap.event.at,
                actor: tap.event.actor.clone(),
                answer: answer.clone(),
            }),
            Said::Asked(_) | Said::Responded(_) | Said::Removed => None,
        })
        .collect()
}

impl Fold {
    #[must_use]
    pub fn of(nodes: &[Node<InboxEvent>]) -> Self {
        let folded = prodrome_dag::registers::fold(nodes);
        let mut fold = Self::default();
        for (id, stream) in folded.entities() {
            match object(id, stream) {
                Some(object) => {
                    let act = ContentId::of(&Identity::Once(object.asked.proposal.clone()));
                    for name in [
                        ProposalId::of(&object.asked, object.at),
                        ProposalId::named(&act),
                    ] {
                        fold.named.entry(name).or_insert_with(|| id.clone());
                    }
                    fold.objects.insert(id.clone(), object);
                }
                None if stream
                    .iter()
                    .any(|stamp| matches!(stamp.event.said, Said::Removed)) =>
                {
                    fold.removed.insert(id.clone());
                }
                None => {
                    fold.unasked.insert(id.clone());
                }
            }
        }
        for (again, origin) in fold.origins() {
            if let Some(object) = fold.objects.get_mut(&again) {
                object.origin = origin;
            }
        }
        fold
    }

    /// Where each card that a refused one was written again as comes from. A card that two were
    /// written as is the same as neither.
    fn origins(&self) -> BTreeMap<ProposalId, Origin> {
        let mut origins = BTreeMap::new();
        for refused in self.objects() {
            let Some(by) = refused.reading.written_again() else {
                continue;
            };
            let Some(again) = self.objects.get(by) else {
                continue;
            };
            origins
                .entry(by.clone())
                .and_modify(|origin| {
                    *origin = Origin::Other {
                        of: refused.id.clone(),
                    };
                })
                .or_insert_with(|| Origin::of(refused, again));
        }
        origins
    }

    /// The events as one chain, each sealed on the one before, for a test.
    #[must_use]
    pub fn of_chain(events: &[InboxEvent]) -> Self {
        let mut objects: Vec<(Hash, Envelope<InboxEvent>)> = Vec::new();
        for event in events {
            let object = mk_sealed(objects.last().map(|(name, _)| *name), event.clone());
            objects.push((seal_hash(&object), object));
        }
        let nodes = Dag::from_iter(objects).nodes().expect("a chain");
        Self::of(&nodes)
    }

    #[must_use]
    pub fn get(&self, id: &ProposalId) -> Option<&Object> {
        self.objects.get(id)
    }

    pub fn objects(&self) -> impl Iterator<Item = &Object> {
        self.objects.values()
    }

    /// Every proposal answered and never asked.
    #[must_use]
    pub fn unasked(&self) -> &BTreeSet<ProposalId> {
        &self.unasked
    }

    /// Every settled proposal a migration of the stored forms removed, because no build reads its
    /// kind: a line that names one reads as removed.
    #[must_use]
    pub fn removed(&self) -> &BTreeSet<ProposalId> {
        &self.removed
    }

    /// Every proposal this reading cannot read, and why: what `verify` reports.
    #[must_use]
    pub fn findings(&self) -> Vec<String> {
        let unasked = self
            .unasked
            .iter()
            .map(|id| format!("proposal {id} is answered and was never asked"));
        let unreadable = self.objects().filter_map(|object| match &object.reading {
            Reading::Unreadable(why) => {
                Some(format!("proposal {} cannot be read: {why}", object.id))
            }
            Reading::Standing | Reading::One(_) | Reading::Conflict(_) => None,
        });
        let unpriced = self.objects().filter_map(|object| {
            object
                .price
                .as_ref()
                .err()
                .map(|why| format!("proposal {} does not price: {why}", object.id))
        });
        unasked.chain(unreadable).chain(unpriced).collect()
    }

    /// The texts the remember cards name, live while a card is open.
    #[must_use]
    pub fn naming(
        &self,
    ) -> suzatary_memory::secretary::texts::Naming<suzatary_memory::secretary::memory::Fact> {
        use suzatary_memory::secretary::texts::Liveness;
        self.objects()
            .filter_map(|object| match &object.asked.proposal {
                Proposal::Remember(Remembering { text, .. }) => {
                    let liveness = if object.reading.open() {
                        Liveness::Live
                    } else {
                        Liveness::Past
                    };
                    Some((text.clone(), liveness))
                }
                Proposal::Email(_)
                | Proposal::Forward(_)
                | Proposal::Changes(_)
                | Proposal::Act(_)
                | Proposal::Decide(_) => None,
            })
            .collect()
    }

    /// The proposal holding `asked`'s content, whatever print named it and whoever asked it.
    #[must_use]
    pub fn holding(&self, asked: &Asked, at: Datetime) -> Option<&Object> {
        match asked.proposer {
            Proposer::Box => self.held(&asked.proposal, Some(at)),
            Proposer::Secretary | Proposer::Triage | Proposer::Plugin(_) => {
                self.get(self.named.get(&ProposalId::of(asked, at))?)
            }
        }
    }

    /// The card holding the box's asking of `proposal`: one need, one card.
    #[must_use]
    pub fn held(&self, proposal: &Proposal, since: Option<Datetime>) -> Option<&Object> {
        let open = self.objects.values().find(|object| {
            object.reading.open() && object.asked.proposal.need() == proposal.need()
        });
        open.or_else(|| {
            self.objects.values().find(|object| {
                object.asked.proposal == *proposal
                    && (!proposal.episodic() || since.is_none_or(|since| object.at >= since))
            })
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Response {
    /// Recorded by this call.
    Ran(Responded),
    /// What stood before; nothing performed or recorded.
    Recorded(Box<Reading>),
}

impl Fold {
    /// The proposal a write acts on; one in conflict is refused.
    pub fn one(&self, id: &ProposalId) -> Result<&Object, Refusal> {
        if self.unasked.contains(id) {
            return Err(Refusal::conflict(format!(
                "proposal {id} is answered and was never asked; nothing acts on it"
            )));
        }
        let object = self
            .get(id)
            .ok_or_else(|| Refusal::not_found(format!("the inbox holds no proposal {id}")))?;
        match &object.reading {
            Reading::Conflict(conflict) => Err(Refusal::conflict(format!(
                "proposal {id} reads {} responses at once, none descending from the others; \
                 nothing acts on it until one response settles them",
                conflict.sides()
            ))),
            Reading::Unreadable(why) => Err(Refusal::conflict(format!(
                "proposal {id} cannot be read: {why}; nothing acts on it"
            ))),
            Reading::Standing | Reading::One(_) => Ok(object),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Record(Responded),
    /// Record nothing, and answer the reading as it stands.
    Answer,
}

/// The one transition of one proposal, under the inbox's lock; only [`submit`]'s step performs.
pub(crate) fn transition<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    id: &ProposalId,
    by: &Actor,
    at: Datetime,
    step: impl FnOnce(&Object) -> Result<Step, Refusal>,
) -> Result<Response, Refusal> {
    let _held = caps.locked()?;
    transition_held(caps, id, by, at, step)
}

/// [`transition`], under the inbox's lock, which the caller has taken.
pub(crate) fn transition_held<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    id: &ProposalId,
    by: &Actor,
    at: Datetime,
    step: impl FnOnce(&Object) -> Result<Step, Refusal>,
) -> Result<Response, Refusal> {
    let fold = fold(caps)?;
    let object = fold.one(id)?;
    match step(object)? {
        Step::Answer => Ok(Response::Recorded(Box::new(object.reading.clone()))),
        Step::Record(responded) => {
            caps.append(InboxEvent {
                proposal: object.id.clone(),
                at,
                actor: by.clone(),
                said: Said::Responded(responded.clone()),
            })?;
            Ok(Response::Ran(responded))
        }
    }
}

pub fn fold<C: Prodrome<InboxEvent> + ?Sized>(caps: &C) -> Result<Fold, Refusal> {
    Ok(Fold::of(&caps.nodes()?))
}

/// What `verify` reports of the inbox: the store's findings, then the reading's.
#[must_use]
pub fn findings(store: &dyn Prodrome<InboxEvent>) -> Vec<String> {
    let mut found = store.verify();
    match fold(store) {
        Ok(fold) => found.extend(fold.findings()),
        Err(refused) => found.push(format!("the inbox does not read: {}", refused.message())),
    }
    found
}

/// File a proposal and answer its id; content already held ([`Fold::holding`]) writes nothing.
pub fn ask<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    asked: Asked,
    by: &Actor,
    at: Datetime,
) -> Result<ProposalId, Refusal> {
    let _held = caps.locked()?;
    ask_held(caps, asked, by, at)
}

/// [`ask`], under the inbox's lock, which the caller has taken.
pub fn ask_held<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    asked: Asked,
    by: &Actor,
    at: Datetime,
) -> Result<ProposalId, Refusal> {
    if let Some(held) = fold(caps)?.holding(&asked, at) {
        return Ok(held.id.clone());
    }
    let id = ProposalId::of(&asked, at);
    append_asked(caps, id, asked, by, at)
}

/// File `asked` as a card of this instant's own, under the inbox's lock, which the caller has
/// taken: the person asks again for what an ended card asked.
pub fn ask_again_held<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    asked: Asked,
    by: &Actor,
    at: Datetime,
) -> Result<ProposalId, Refusal> {
    let id = ProposalId::named(&ContentId::of(&Identity::Recurring {
        at,
        proposal: asked.proposal.clone(),
    }));
    append_asked(caps, id, asked, by, at)
}

/// File `asked` as the card that takes `old`'s place, under the inbox's lock, which the caller has
/// taken. It is another card than `old` even where both ask for the same act: a reason said again
/// asks for no other act. The caller ends the old card once the new one is drawn.
pub fn ask_replacing_held<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    old: &Object,
    asked: Asked,
    by: &Actor,
    at: Datetime,
) -> Result<ProposalId, Refusal> {
    let id = ProposalId::replacing(old, &asked);
    if fold(caps)?.get(&id).is_some() {
        return Ok(id);
    }
    append_asked(caps, id, asked, by, at)
}

fn append_asked<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    id: ProposalId,
    asked: Asked,
    by: &Actor,
    at: Datetime,
) -> Result<ProposalId, Refusal> {
    caps.append(InboxEvent {
        proposal: id.clone(),
        at,
        actor: by.clone(),
        said: Said::Asked(Box::new(asked)),
    })?;
    Ok(id)
}

/// Record what performing the proposal came to, while the tap's rule ([`Tapped`]) still holds.
/// The effect has run before this call and holds no lock; the lock covers this read and append alone.
pub fn submit<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    id: &ProposalId,
    by: &Actor,
    at: Datetime,
    performed: Performed,
) -> Result<Response, Refusal> {
    use suzatary_triage::rule::Rule as _;
    transition(caps, id, by, at, |object| {
        Ok(if (Tapped { now: at }).holds(object) {
            Responded::performed(performed, object.reading.next_attempt())
                .map_or(Step::Answer, Step::Record)
        } else {
            Step::Answer
        })
    })
}

/// Dismiss a proposal nothing completed, with `reason`.
pub fn dismiss<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    id: &ProposalId,
    by: &Actor,
    at: Datetime,
    reason: &str,
) -> Result<Response, Refusal> {
    transition(caps, id, by, at, |object| dismissing(object, reason))
}

/// Withdraw a proposal nothing completed, saying why: never the owner's no.
pub fn withdraw<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    id: &ProposalId,
    by: &Actor,
    at: Datetime,
    withdrawal: Withdrawal,
) -> Result<Response, Refusal> {
    transition(caps, id, by, at, |object| withdrawing(object, withdrawal))
}

/// [`withdraw`] a proposal nobody has answered.
pub fn withdraw_unanswered<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    id: &ProposalId,
    by: &Actor,
    at: Datetime,
    withdrawal: Withdrawal,
) -> Result<Response, Refusal> {
    transition(caps, id, by, at, |object| {
        if object.unanswered() {
            withdrawing(object, withdrawal)
        } else {
            Err(Refusal::conflict(format!(
                "proposal {} has been answered, so it is the owner's to settle",
                object.id
            )))
        }
    })
}

/// Hand a card the box refused back to its person: why it could not be made, and what they can
/// do. `false` where its turn is no longer the secretary's.
pub fn tell<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    id: &ProposalId,
    by: &Actor,
    at: Datetime,
    why: &str,
    instead: &str,
) -> Result<bool, Refusal> {
    transition(caps, id, by, at, |object| {
        Ok(if object.turn() == Turn::Secretary {
            Step::Record(Responded::Tried {
                attempt: object.reading.next_attempt(),
                tried: Tried::Told {
                    why: why.to_owned(),
                    instead: instead.to_owned(),
                },
            })
        } else {
            Step::Answer
        })
    })
    .map(|response| matches!(response, Response::Ran(_)))
}

/// [`withdraw`] a proposal that nothing has ended and no tap waits on, both read under the inbox's
/// lock; `false` where one has happened since the caller looked.
pub fn withdraw_untapped<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    id: &ProposalId,
    by: &Actor,
    at: Datetime,
    withdrawal: Withdrawal,
) -> Result<bool, Refusal> {
    transition(caps, id, by, at, |object| {
        if object.untapped() {
            withdrawing(object, withdrawal)
        } else {
            Ok(Step::Answer)
        }
    })
    .map(|response| matches!(response, Response::Ran(_)))
}

/// [`withdraw`], under the inbox's lock, which the caller has taken.
pub fn withdraw_held<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    id: &ProposalId,
    by: &Actor,
    at: Datetime,
    withdrawal: Withdrawal,
) -> Result<Response, Refusal> {
    transition_held(caps, id, by, at, |object| withdrawing(object, withdrawal))
}

/// End a running act with what its flow came to; `false` for one no longer running.
pub fn end<C: Prodrome<InboxEvent> + ?Sized>(
    caps: &C,
    id: &ProposalId,
    by: &Actor,
    at: Datetime,
    ended: Performed,
) -> Result<bool, Refusal> {
    transition(caps, id, by, at, |object| Ok(ending(object, ended)))
        .map(|response| matches!(response, Response::Ran(_)))
}

fn shown(object: &Object) -> Option<&Responded<Check, Looked>> {
    object.reading.shown().map(|answer| &answer.response)
}

fn dismissing(object: &Object, reason: &str) -> Result<Step, Refusal> {
    closing(
        object,
        Responded::Dismissed {
            reason: reason.to_owned(),
        },
    )
}

fn withdrawing(object: &Object, withdrawal: Withdrawal) -> Result<Step, Refusal> {
    closing(object, Responded::Withdrawn(withdrawal))
}

/// Record `closed` while nothing completed the proposal.
fn closing(object: &Object, closed: Responded) -> Result<Step, Refusal> {
    match shown(object) {
        None
        | Some(Responded::Tried {
            tried:
                Tried::NotSent { .. }
                | Tried::Lacks { .. }
                | Tried::Refused { .. }
                | Tried::Unfinished { .. }
                | Tried::Fault { .. }
                | Tried::Told { .. },
            ..
        }) => Ok(Step::Record(closed)),
        Some(Responded::Dismissed { .. } | Responded::Withdrawn(_)) => Ok(Step::Answer),
        Some(Responded::Tried {
            tried: Tried::Running { .. },
            ..
        }) => Err(Refusal::conflict(format!(
            "proposal {} is running and ends by itself",
            object.id
        ))),
        Some(Responded::Done(_) | Responded::Looked(_) | Responded::Checked(_)) => {
            Err(Refusal::conflict(format!(
                "proposal {} was already performed and cannot be answered no",
                object.id
            )))
        }
    }
}

fn ending(object: &Object, ended: Performed) -> Step {
    if object.reading.running() {
        Responded::performed(ended, object.reading.next_attempt())
            .map_or(Step::Answer, Step::Record)
    } else {
        Step::Answer
    }
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::Actor;

    use super::*;
    use crate::secretary::proposal::Draft;
    use crate::secretary::slot_consent::SlotConsent;

    fn draft(subject: &str) -> Proposal {
        Proposal::Email(Draft {
            account: "ada@example.com".to_owned(),
            to: vec!["mira@example.com".to_owned()],
            cc: Vec::new(),
            subject: subject.to_owned(),
            body: "Thursday works.".to_owned(),
            attachments: Vec::new(),
        })
    }

    fn asked(subject: &str) -> Asked {
        Asked {
            proposer: Proposer::Secretary,
            proposal: draft(subject),
            reasons: Reasons::new(
                "she asked for a day",
                vec!["mail:abcdef012345".parse().expect("a ref")],
            )
            .expect("reasons"),
            asked: "proposal:default/0".parse().expect("a ref"),
            price: Price::Serves("todo:life/reply".parse().expect("a ref")),
        }
    }

    fn at(minute: u32) -> Datetime {
        Datetime::new(2026, 9, 28, 9, minute, 0, 0).expect("an instant")
    }

    fn signing_in(asking: &str) -> Asked {
        Asked {
            proposer: Proposer::Secretary,
            proposal: Proposal::Act(crate::secretary::acts::Act::Consent(SlotConsent {
                slot: suzatary_mail::mail::slot::Slot::Imap,
                account: suzatary_mail::mail::address::EmailAddress::new("ada@example.com")
                    .expect("a shaped address"),
            })),
            reasons: Reasons::new(asking, vec!["mail:abcdef012345".parse().expect("a ref")])
                .expect("reasons"),
            asked: "proposal:default/1".parse().expect("a ref"),
            price: Price::unpriced(),
        }
    }

    /// An act is stored as its literal, every field printed, and its id is hashed from that.
    #[test]
    fn an_act_prints_as_its_literal_and_is_named_by_it() {
        let proposal = Proposal::Email(Draft {
            account: "her@example.test".to_owned(),
            to: vec!["counsel@example.test".to_owned()],
            cc: Vec::new(),
            subject: "Sent at once".to_owned(),
            body: "Sending the documents today.".to_owned(),
            attachments: Vec::new(),
        });
        assert_eq!(
            prodrome_data::literal::print_literal(&proposal.to_value()),
            "Email(account='her@example.test', to=('counsel@example.test',), cc=(), \
             subject='Sent at once', body='Sending the documents today.', attachments=())"
        );
        let asked = Asked {
            proposer: Proposer::Secretary,
            proposal,
            reasons: Reasons::new(
                "Counsel asked for the exhibits and the last scan is done.",
                vec!["mail:a1b2c3d4e5f6".parse().expect("a ref")],
            )
            .expect("reasons"),
            asked: "proposal:2026-09-20-1/0".parse().expect("a ref"),
            price: Price::unpriced(),
        };
        assert_eq!(
            ProposalId::of(&asked, at(0)).as_str(),
            "pcdc930db4292e3df4e89762218f0ef3f"
        );
    }

    #[test]
    fn an_attachment_is_part_of_the_act() {
        let plain = asked("a");
        let Proposal::Email(mut draft) = plain.proposal.clone() else {
            unreachable!("asked builds an email");
        };
        draft.attachments = vec![
            suzatary_held::secretary::attached::Attached::of(
                suzatary_held::secretary::attachment_source::AttachmentSource::Mail {
                    message: "m1@example.test".to_owned(),
                    name: "notice.pdf".to_owned(),
                },
                "notice.pdf",
                "application/pdf",
                b"%PDF-1.7",
            )
            .expect("records"),
        ];
        let text =
            prodrome_data::literal::print_literal(&Proposal::Email(draft.clone()).to_value());
        assert!(
            text.contains("attachments=(Attached(source=FromMail("),
            "{text}"
        );
        let attaching = Asked {
            proposal: Proposal::Email(draft),
            ..plain.clone()
        };
        assert_ne!(
            ProposalId::of(&attaching, at(0)),
            ProposalId::of(&plain, at(0))
        );
    }

    #[test]
    fn an_effect_that_must_not_repeat_is_its_content_alone() {
        let id = ProposalId::of(&asked("a"), at(0));
        assert_eq!(
            id,
            ProposalId::of(&asked("a"), at(1)),
            "a later round, the same email"
        );
        let mut elsewhere = asked("a");
        elsewhere.asked = "proposal:other/4".parse().expect("a ref");
        elsewhere.reasons =
            Reasons::new("reworded", vec!["thread:abc".parse().expect("a ref")]).expect("reasons");
        elsewhere.price = Price::unpriced();
        assert_eq!(
            id,
            ProposalId::of(&elsewhere, at(2)),
            "asked anywhere, for any reason"
        );
        assert_ne!(
            id,
            ProposalId::of(&asked("b"), at(0)),
            "another subject is another email"
        );
    }

    #[test]
    fn an_act_meant_to_recur_is_its_content_and_its_instant() {
        let id = ProposalId::of(&signing_in("the grant lapsed"), at(0));
        assert_eq!(id, ProposalId::of(&signing_in("reworded"), at(0)));
        assert_ne!(id, ProposalId::of(&signing_in("the grant lapsed"), at(1)));
    }

    fn asked_event(asked: Asked) -> InboxEvent {
        InboxEvent {
            proposal: ProposalId::of(&asked, at(0)),
            at: at(0),
            actor: Actor::new("assistant").expect("an actor"),
            said: Said::Asked(Box::new(asked)),
        }
    }

    /// A plugin's proposal is a kind of its own, `Offered`, naming the plugin in a field; who
    /// asked is not the act, so the same act is the same proposal whoever asked for it.
    #[test]
    fn a_plugins_proposal_is_offered_naming_it_and_reads_back() {
        let offered = Asked {
            proposer: Proposer::Plugin(PluginName::parse("dueday").expect("a name")),
            ..asked("a")
        };
        let event = asked_event(offered.clone());
        let printed = prodrome_data::event::canonical(&event);
        assert!(
            printed.starts_with("Offered(proposal=")
                && printed.contains("actor='assistant', plugin='dueday', act=Email("),
            "{printed}"
        );
        let back = prodrome_data::event::parse_event::<InboxEvent>(
            &crate::secretary::inbox_event::InboxVocabulary,
            &printed,
        )
        .expect("it parses");
        assert_eq!(back, event);
        assert!(
            prodrome_data::event::canonical(&asked_event(asked("a"))).starts_with("Asked("),
            "the secretary's print is unchanged"
        );
        assert_eq!(
            ProposalId::of(&offered, at(0)),
            ProposalId::of(&asked("a"), at(0))
        );
    }

    /// The box's own proposal prints `Noticed` and reads back, and the box asking again at
    /// another instant is the same proposal.
    #[test]
    fn the_boxs_proposal_is_noticed_and_named_by_its_content() {
        let act = Proposal::Act(crate::secretary::acts::Act::UnlockStore { after: None });
        let noticed = Asked {
            proposer: Proposer::Box,
            proposal: act.clone(),
            ..asked("a")
        };
        let event = asked_event(noticed.clone());
        let printed = prodrome_data::event::canonical(&event);
        assert!(printed.starts_with("Noticed(proposal="), "{printed}");
        let back = prodrome_data::event::parse_event::<InboxEvent>(
            &crate::secretary::inbox_event::InboxVocabulary,
            &printed,
        )
        .expect("it parses");
        assert_eq!(back, event);
        assert_eq!(
            ProposalId::of(&noticed, at(0)),
            ProposalId::of(&noticed, at(9))
        );
        let asked_by_the_secretary = Asked {
            proposal: act,
            ..asked("a")
        };
        assert_ne!(
            ProposalId::of(&asked_by_the_secretary, at(0)),
            ProposalId::of(&asked_by_the_secretary, at(9)),
            "the secretary's ask still recurs"
        );
    }

    /// Unpriced is `Absent` in memory and `spec=None` on disk, so the empty term has one spelling
    /// there; it reads back `Absent`, valued `∅`.
    #[test]
    fn an_unpriced_proposal_is_stored_as_none_and_reads_absent() {
        let unpriced = Asked {
            price: Price::unpriced(),
            ..asked("a")
        };
        let printed = prodrome_data::event::canonical(&asked_event(unpriced));
        assert!(printed.contains("serves=None, spec=None"), "{printed}");
        assert!(!printed.contains("Absent"), "{printed}");
        let InboxEvent {
            said: Said::Asked(back),
            ..
        } = prodrome_data::event::parse_event::<InboxEvent>(
            &crate::secretary::inbox_event::InboxVocabulary,
            &printed,
        )
        .expect("it parses")
        else {
            panic!("an asked event")
        };
        assert!(
            matches!(&back.price, Price::Own(spec) if matches!(spec.out(), TermF::Kernel(KernelF::Absent)))
        );
    }

    /// A check reads only above the send it checks; one over nothing is no inbox at all.
    #[test]
    fn a_check_reads_only_above_a_send_that_may_have_gone() {
        let id = ProposalId::of(&asked("a"), at(0));
        let response = |minute, said| InboxEvent {
            proposal: id.clone(),
            at: at(minute),
            actor: Actor::new("ada").expect("an actor"),
            said: Said::Responded(said),
        };
        let gone = response(
            1,
            Responded::Done(Done::MayHaveGone {
                reason: "no answer".to_owned(),
            }),
        );
        let check = response(2, Responded::Checked(()));
        let unchecked = Fold::of_chain(&[asked_event(asked("a")), check.clone()]);
        assert_eq!(
            unchecked.get(&id).map(|object| &object.reading),
            Some(&Reading::Unreadable(Unchecked))
        );
        let checked = Fold::of_chain(&[asked_event(asked("a")), gone, check]);
        assert!(checked.unasked().is_empty() && checked.get(&id).is_some());
    }

    /// Each transition's step is a function of the object alone, read off folds and never a
    /// store.
    #[test]
    fn every_step_is_a_function_of_the_object() {
        let id = ProposalId::of(&asked("a"), at(0));
        let object = |responses: &[Responded]| -> Object {
            let events: Vec<InboxEvent> = std::iter::once(asked_event(asked("a")))
                .chain(
                    responses
                        .iter()
                        .zip(1..)
                        .map(|(response, minute)| InboxEvent {
                            proposal: id.clone(),
                            at: at(minute),
                            actor: Actor::new("ada").expect("an actor"),
                            said: Said::Responded(response.clone()),
                        }),
                )
                .collect();
            Fold::of_chain(&events).get(&id).expect("held").clone()
        };
        let not_sent = Responded::Tried {
            attempt: 1,
            tried: Tried::NotSent {
                reason: "refused".to_owned(),
            },
        };
        let running = Responded::Tried {
            attempt: 1,
            tried: Tried::Running {
                began: "2026-09-28T09:01:00".to_owned(),
                expires_at: "2026-09-28T09:15:00".to_owned(),
            },
        };
        let sent = Responded::Done(Done::Sent {
            recipients: Vec::new(),
            message_id: "<1@box>".to_owned(),
        });
        let no = Responded::Dismissed {
            reason: "not now".to_owned(),
        };
        for answered in [&[][..], &[not_sent.clone()][..]] {
            assert!(matches!(
                dismissing(&object(answered), "not now"),
                Ok(Step::Record(Responded::Dismissed { .. }))
            ));
        }
        assert!(matches!(
            dismissing(&object(std::slice::from_ref(&no)), "again"),
            Ok(Step::Answer)
        ));
        assert!(dismissing(&object(std::slice::from_ref(&running)), "no").is_err());
        assert!(dismissing(&object(std::slice::from_ref(&sent)), "no").is_err());
        let replaced = || Withdrawal::Superseded;
        for answered in [&[][..], &[not_sent.clone()][..]] {
            assert_eq!(
                withdrawing(&object(answered), replaced()),
                Ok(Step::Record(Responded::Withdrawn(replaced())))
            );
        }
        let withdrawn = Responded::Withdrawn(Withdrawal::NoLongerNeeded {
            why: "she replied first".to_owned(),
        });
        for closed in [&withdrawn, &no] {
            assert_eq!(
                withdrawing(&object(std::slice::from_ref(closed)), replaced()),
                Ok(Step::Answer),
                "{closed}"
            );
            assert_eq!(
                dismissing(&object(std::slice::from_ref(closed)), "again"),
                Ok(Step::Answer)
            );
        }
        assert!(withdrawing(&object(std::slice::from_ref(&running)), replaced()).is_err());
        assert!(withdrawing(&object(std::slice::from_ref(&sent)), replaced()).is_err());
        let acted = Performed::Done(Done::Acted {
            what: "signed in".to_owned(),
        });
        assert!(matches!(
            ending(&object(&[running]), acted.clone()),
            Step::Record(Responded::Done(Done::Acted { .. }))
        ));
        assert_eq!(ending(&object(&[not_sent]), acted), Step::Answer);
    }

    /// What prices a proposal reads back as one of its two cases: a todo it serves, or a spec
    /// of its own, never both, and a `serves` that names no todo does not read.
    #[test]
    fn a_price_serves_a_todo_or_is_its_own() {
        use crate::secretary::inbox_event::InboxVocabulary;
        use prodrome_data::event::{canonical, parse_event};
        let printed = canonical(&asked_event(asked("a")));
        assert!(
            printed.contains("serves='todo:life/reply', spec=None"),
            "{printed}"
        );
        let both = printed.replace("spec=None", "spec=Flat(value=0.4)");
        assert!(parse_event::<InboxEvent>(&InboxVocabulary, &both).is_err());
        let mail = printed.replace("todo:life/reply", "mail:abcdef012345");
        assert!(parse_event::<InboxEvent>(&InboxVocabulary, &mail).is_err());
        let own = Asked {
            price: Price::Own(prodrome_term::fpl::mk_flat(0.4).expect("a flat")),
            ..asked("a")
        };
        let event = asked_event(own);
        let printed = canonical(&event);
        assert!(
            printed.contains("serves=None, spec=Flat(value=0.4)"),
            "{printed}"
        );
        assert_eq!(parse_event(&InboxVocabulary, &printed), Ok(event));
    }
}
