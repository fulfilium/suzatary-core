//! A replica of a store whose nodes are its objects: the rows of its pull beside what this
//! replica wrote. Every [`Move`] is a join, so two tabs' moves in any order hold the same replica.

use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use prodrome_data::event::{Envelope, Hash, parents_of, parse_envelope};
use prodrome_data::schema::Schema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::replica::form::{self, DeltaForm, Name, RowForm, hash};
use crate::replica::frontier::Frontier;
use crate::replica::held::{Node, Said};
use crate::replica::journal::Seen;
use crate::replica::pulling::{Delta, Lands, Pulling};
use crate::replica::row::{Keys, Row};
use crate::replica::writes::{Answer, AnswerForm, Kept, Own, Role, Standing, Turned, Writes};
use crate::snapshot::{self, NotASnapshot, Unprinted};
use crate::wire::store::SinceRead;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    name: Hash,
    rests_on: Vec<Hash>,
    prodrome: Option<Hash>,
    literal: String,
}

impl Object {
    /// A print that does not parse rests on nothing, so the reading leaves it out (SPEC law 44).
    #[must_use]
    pub fn read<E: Schema>(schema: &E::Vocabulary, literal: String) -> Self {
        let name = Hash::of_digest(Sha256::digest(literal.as_bytes()).into());
        let (rests_on, prodrome) = match parse_envelope::<E>(schema, &literal) {
            Ok(envelope) => {
                let prodrome = match &envelope {
                    Envelope::Genesis(_) => Some(name),
                    other => other.genesis().copied(),
                };
                (parents_of(&envelope), prodrome)
            }
            Err(_) => (Vec::new(), None),
        };
        Object {
            name,
            rests_on,
            prodrome,
            literal,
        }
    }

    #[must_use]
    pub fn literal(&self) -> &str {
        &self.literal
    }

    /// Read without a parse: a signature's print begins `Signed(` and rests on one object.
    #[must_use]
    pub fn is_signature(&self) -> bool {
        self.rests_on.len() == 1 && self.literal.starts_with("Signed(")
    }
}

impl Node for Object {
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

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NoKeys;

impl Keys for NoKeys {
    type Name = Infallible;

    fn union(self, _: &Self) -> Self {
        self
    }

    fn without(self, _: &BTreeSet<Infallible>) -> Self {
        self
    }

    fn is_empty(&self) -> bool {
        true
    }
}

/// A node of the rows of a store of objects, and how a device prints it. `FORM` is the form of an
/// [`Objects`] of this node; move it on any change to `Form`.
pub trait Printed: Node {
    const FORM: u32;
    type Form: Serialize + DeserializeOwned;
    fn form(&self) -> Self::Form;
    /// # Errors
    /// The print names no node.
    fn of_form(form: Self::Form) -> Result<Self, String>;
}

type ObjectRows<N = Object> = Pulling<N, NoKeys>;

type ObjectDelta<N = Object> = Delta<N, NoKeys>;

/// Who the box does not believe, and the root key a device key's signatures count under; `None`
/// for a store the box alone writes.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Policy {
    pub untrusted: BTreeSet<String>,
    pub root: Option<String>,
}

/// The policy the box read a piece under, at the frontier it named, in the generation of the rows
/// asked. Joined by the later generation, then the later frontier, never by a device's clock; two
/// tabs' answers at one frontier hold the union of who is not believed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    pub generation: u64,
    pub frontier: Frontier,
    pub policy: Policy,
}

impl Heard {
    #[must_use]
    pub fn join(self, other: &Heard) -> Heard {
        match (self.generation, &self.frontier).cmp(&(other.generation, &other.frontier)) {
            std::cmp::Ordering::Less => other.clone(),
            std::cmp::Ordering::Greater => self,
            std::cmp::Ordering::Equal => Heard {
                policy: Policy {
                    untrusted: self
                        .policy
                        .untrusted
                        .union(&other.policy.untrusted)
                        .cloned()
                        .collect(),
                    root: self.policy.root.max(other.policy.root.clone()),
                },
                ..self
            },
        }
    }

    /// The answer to a pull of `asked`, heard after `held`: an era later where `held` joined in
    /// would change what the box just said.
    fn next<N: Node>(
        held: Option<&Heard>,
        asked: &Row<N, NoKeys>,
        said: &Said<N>,
        policy: Policy,
    ) -> Heard {
        let generation = asked.generation();
        let held = held.filter(|h| h.generation == generation);
        let stood = held
            .into_iter()
            .fold(asked.replica().frontier().clone(), |rows, h| {
                rows.later(h.frontier.clone())
            });
        let heard = Heard {
            generation,
            frontier: stood.answered(said.since, said.digest, said.count),
            policy,
        };
        if held.is_some_and(|h| heard.clone().join(h) != heard) {
            let frontier = stood.answered(SinceRead::Unknown, said.digest, said.count);
            return Heard { frontier, ..heard };
        }
        heard
    }
}

/// The rows of a pull beside what this replica wrote, always whole objects.
#[derive(Debug, Clone, PartialEq)]
pub struct Objects<N = Object> {
    rows: ObjectRows<N>,
    own: Writes<Object>,
    heard: Option<Heard>,
}

impl<N: Node> Default for Objects<N> {
    fn default() -> Self {
        Objects {
            rows: Pulling::default(),
            own: Writes::default(),
            heard: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Move<N = Object> {
    Rows(ObjectDelta<N>),
    /// Every row let go, and each write of this replica they held, taken by the box: an answer that
    /// was lost is learnt here, before the rows that prove it go.
    StartedOver {
        delta: ObjectDelta<N>,
        taken: Vec<Own<Object>>,
    },
    /// A piece the box answered, with the policy it was read under.
    Piece {
        delta: ObjectDelta<N>,
        heard: Heard,
    },
    Own(Vec<Own<Object>>),
}

impl<N: Node> Objects<N> {
    #[must_use]
    pub fn rows(&self) -> &ObjectRows<N> {
        &self.rows
    }

    pub fn piece(&mut self, said: Said<N>, policy: Policy, fetched_at: u64) -> Move<N> {
        let heard = Heard::next(self.heard.as_ref(), &self.rows.holding(), &said, policy);
        let delta = self.rows.piece(said, NoKeys, fetched_at);
        self.hear(&heard);
        Move::Piece { delta, heard }
    }

    /// The policy the box last served the landed rows' generation under; none before it spoke in it.
    #[must_use]
    pub fn policy(&self) -> Option<&Policy> {
        self.heard
            .as_ref()
            .filter(|h| h.generation == self.rows.landed().generation())
            .map(|h| &h.policy)
    }

    fn hear(&mut self, heard: &Heard) {
        self.heard = Some(match self.heard.take() {
            None => heard.clone(),
            Some(h) => h.join(heard),
        });
    }

    pub fn land(&mut self) -> Move<N> {
        Move::Rows(self.rows.land())
    }

    /// What this replica wrote stays: a write the box took until rows of a later epoch land, and one
    /// it never took for good.
    pub fn start_over(&mut self) -> Move<N> {
        let holding = self.rows.holding();
        let reading = holding.replica().read();
        let epoch = holding.replica().epoch();
        let taken = self
            .own
            .answered(self.own.proven(|name| reading.holds(name), epoch));
        Move::StartedOver {
            delta: self.rows.start_over(),
            taken,
        }
    }

    pub fn write(&mut self, objects: Vec<Object>) -> Move<N> {
        Move::Own(self.own.write(objects))
    }

    pub fn answered(&mut self, answers: impl IntoIterator<Item = (Hash, Answer)>) -> Move<N> {
        Move::Own(self.own.answered(answers))
    }

    /// [`Writes::answered_post`].
    pub fn answered_post(
        &mut self,
        posted: &BTreeMap<Hash, u32>,
        answers: impl IntoIterator<Item = (Hash, Answer)>,
    ) -> Move<N> {
        Move::Own(self.own.answered_post(posted, answers))
    }

    /// [`Writes::turn`].
    #[must_use]
    pub fn turn(&self, name: &Hash) -> u32 {
        self.own.turn(name)
    }

    pub fn refused(
        &mut self,
        refused: BTreeMap<Hash, (crate::receipt::Grounds, String)>,
    ) -> Move<N> {
        Move::Own(self.own.refused(refused))
    }

    pub fn let_go(&mut self, names: &BTreeSet<Hash>) -> Move<N> {
        Move::Own(self.own.let_go(names))
    }

    /// Every write this replica made and holds the words of, with the box's answer.
    pub fn own(&self) -> impl Iterator<Item = &Own<Object>> {
        self.own.iter()
    }

    /// The name of each write this replica made that a reading of it still reads.
    pub fn wrote(&self) -> impl Iterator<Item = &Hash> {
        let landed = self.rows.landed().replica();
        let reading = landed.read();
        self.own
            .names(move |name| reading.holds(name), landed.epoch())
    }

    /// The move of [`Objects::write`], made and not taken.
    #[must_use]
    pub fn writing(&self, objects: Vec<Object>) -> Move<N> {
        Move::Own(self.own.writing(objects))
    }

    #[must_use]
    pub fn letting_go(&self, names: &BTreeSet<Hash>) -> Move<N> {
        Move::Own(self.own.letting_go(names))
    }

    /// Runs `ask` with a function that says whether the rows hold a name. Its first call reads the
    /// rows, so a replica with no write of its own never reads them.
    fn beside_rows<R>(&self, ask: impl FnOnce(&dyn Fn(&Hash) -> bool) -> R) -> R {
        let holding = LazyCell::new(|| self.rows.holding());
        let reading = LazyCell::new(|| holding.replica().read());
        ask(&|name| reading.holds(name))
    }

    /// Every write the box has not taken and the rows do not hold, signatures included, each with
    /// its answer: what letting go loses.
    #[must_use]
    pub fn untaken(&self) -> Vec<&Own<Object>> {
        self.beside_rows(|held| {
            self.own
                .untaken()
                .filter(|own| !held(own.node.name()))
                .collect()
        })
    }

    /// [`Writes::held`], less what the rows hold.
    #[must_use]
    pub fn held(&self) -> Vec<(&Object, Standing)> {
        self.beside_rows(|held| {
            self.own
                .held()
                .into_iter()
                .filter(|(node, _)| !held(node.name()))
                .collect()
        })
    }

    /// What this replica says of the object `name`, the one that spells a decision's event: held
    /// back from the box, taken by it, or landed: the box's rows hold it, or are the box's later word
    /// on it.
    #[must_use]
    pub fn seen(&self, name: &Hash) -> Seen {
        let landed = self.rows.landed().replica();
        let over = |own: &Own<Object>| own.node.name() == name && own.answer.over(landed.epoch());
        if landed.read().holds(name) || self.own.forgot(name) || self.own().any(over) {
            return Seen::Landed;
        }
        if let Some((_, standing)) = self.held().into_iter().find(|(o, _)| o.name() == name) {
            return Seen::Unsent { standing };
        }
        if self
            .own()
            .any(|o| o.node.name() == name && o.answer != Answer::LetGo)
        {
            Seen::Taken
        } else {
            Seen::Nowhere
        }
    }

    /// [`Writes::stranded`] beside the landed rows; none before the box spoke of them, since a
    /// replica that starts over holds nothing until its rows land whole.
    #[must_use]
    pub fn stranded(&self) -> Vec<&Object> {
        let landed = self.rows.landed().replica();
        let reading = landed.read();
        match reading.word() {
            None => Vec::new(),
            Some(_) => self
                .own
                .stranded(|name| reading.holds(name), landed.epoch()),
        }
    }

    /// What `other` holds joined in, so a write made meanwhile is never lost.
    pub fn join(&mut self, other: &Objects<N>) {
        self.rows.join(&other.rows);
        self.own.join(&other.own);
        if let Some(h) = &other.heard {
            self.hear(h);
        }
    }

    /// Whether the landed rows hold all they say they hold ([`Pulling::closed`]).
    #[must_use]
    pub fn closed(&self) -> bool {
        self.rows.closed(Lands::Whole)
    }

    pub fn apply(&mut self, m: &Move<N>) {
        match m {
            Move::Rows(delta) => self.rows.apply(delta),
            Move::StartedOver { delta, taken } => {
                self.rows.apply(delta);
                self.own.apply(taken);
            }
            Move::Piece { delta, heard } => {
                self.rows.apply(delta);
                self.hear(heard);
            }
            Move::Own(owned) => self.own.apply(owned),
        }
    }

    #[must_use]
    pub fn standing_own(&self) -> Vec<&Own<Object>> {
        let landed = self.rows.landed().replica();
        let reading = landed.read();
        self.own
            .standing(|name| reading.holds(name), landed.epoch(), reading.gone())
    }

    #[must_use]
    pub fn unsent(&self) -> Vec<&Object> {
        self.beside_rows(|held| self.own.unsent(held))
    }

    #[must_use]
    pub fn waiting(&self) -> Vec<(&Object, String)> {
        self.own.waiting()
    }

    #[must_use]
    pub fn refusals(&self) -> Vec<(&Object, crate::replica::writes::Refusal, String)> {
        self.own.refusals()
    }

    /// The unsent changes no signature of this replica covers; a refused signature covers none.
    #[must_use]
    pub fn unsigned<E: Schema>(&self, schema: &E::Vocabulary) -> Vec<&Object> {
        self.beside_rows(|held| self.own.unsigned(held, |o| role::<E>(schema, o)))
    }

    /// [`Objects::unsent`] in posts that each fit `fit`, each change beside its signatures.
    #[must_use]
    pub fn unsent_pieces<E: Schema>(
        &self,
        schema: &E::Vocabulary,
        fit: crate::replica::writes::Fit,
        weight: impl Fn(&Object) -> usize,
    ) -> Vec<Vec<&Object>> {
        self.beside_rows(|held| self.own.pieces(held, |o| role::<E>(schema, o), fit, weight))
    }
}

impl Objects {
    #[must_use]
    pub fn standing(&self) -> Vec<&Object> {
        let reading = self.rows.landed().replica().read();
        reading
            .nodes()
            .chain(self.standing_own().into_iter().map(|own| &own.node))
            .collect()
    }
}

fn role<E: Schema>(schema: &E::Vocabulary, o: &Object) -> Role {
    match parse_envelope::<E>(schema, &o.literal) {
        Ok(Envelope::Change(_)) => Role::Change,
        Ok(Envelope::Signed(signature)) => Role::Signs(signature.object),
        Ok(_) | Err(_) => Role::Other,
    }
}

#[derive(Serialize, Deserialize)]
pub struct ObjectForm {
    name: Name,
    rests_on: Vec<Name>,
    prodrome: Option<Name>,
    literal: String,
}

type RowFormOf<N> = RowForm<<N as Printed>::Form, ()>;

/// A write that is over prints its object as its name alone.
#[derive(Serialize, Deserialize)]
struct OwnForm {
    object: ObjectForm,
    answer: AnswerForm,
}

#[derive(Serialize, Deserialize)]
struct HeardForm {
    generation: u64,
    era: u64,
    count: u64,
    digest: Name,
    untrusted: Vec<String>,
    root: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(bound = "")]
pub struct Given<N: Printed> {
    landed: RowFormOf<N>,
    landings: u64,
    pending: RowFormOf<N>,
    own: Vec<OwnForm>,
    heard: Option<HeardForm>,
}

#[derive(Serialize, Deserialize)]
#[serde(bound = "")]
enum MoveForm<N: Printed> {
    Rows(DeltaForm<RowFormOf<N>, ()>),
    Piece(DeltaForm<RowFormOf<N>, ()>, HeardForm),
    Own(Vec<OwnForm>),
    StartedOver(DeltaForm<RowFormOf<N>, ()>, Vec<OwnForm>),
}

impl<N: Printed> snapshot::Held for Objects<N> {
    type Given = Given<N>;
    /// The landed and pending rows, the own objects (one the landed rows are the box's word on by its
    /// name alone), every name as its 32 bytes, and the policy heard; the form is the node's.
    const FORM: u32 = N::FORM;

    fn given(&self) -> Given<N> {
        Given {
            landed: row_form(self.rows.landed()),
            landings: self.rows.landings(),
            pending: row_form(self.rows.pending()),
            own: self
                .own
                .kept(self.rows.landed().replica().epoch())
                .map(kept_form)
                .collect(),
            heard: self.heard.as_ref().map(heard_form),
        }
    }

    fn of_given(given: Given<N>) -> Result<Self, String> {
        Ok(Objects {
            rows: Pulling::of(
                row_of(given.landed)?,
                given.landings,
                row_of(given.pending)?,
            ),
            own: given
                .own
                .into_iter()
                .map(kept_of)
                .collect::<Result<_, _>>()?,
            heard: given.heard.map(heard_of),
        })
    }
}

/// `m` as a frame of the log: the snapshot's form, then the move in postcard.
pub fn frame<N: Printed>(m: &Move<N>) -> Result<Vec<u8>, Unprinted> {
    let delta = |delta| form::delta_form(delta, row_form, |n| match *n {});
    let form: MoveForm<N> = match m {
        Move::Rows(d) => MoveForm::Rows(delta(d)),
        Move::Piece { delta: d, heard } => MoveForm::Piece(delta(d), heard_form(heard)),
        Move::Own(owned) => MoveForm::Own(owned.iter().map(own_form).collect()),
        Move::StartedOver { delta: d, taken } => {
            MoveForm::StartedOver(delta(d), taken.iter().map(own_form).collect())
        }
    };
    snapshot::print(N::FORM, &form)
}

/// The move `bytes` print. A frame of another form is [`NotASnapshot::Form`].
pub fn unframe<N: Printed>(bytes: &[u8]) -> Result<Move<N>, NotASnapshot> {
    let form: MoveForm<N> = snapshot::read(N::FORM, bytes)?;
    let delta = |delta| {
        form::delta_of(delta, row_of, |(): &()| {
            Err("a store of objects holds no key to let go".to_owned())
        })
        .map_err(NotASnapshot::Refused)
    };
    let owned = |forms: Vec<OwnForm>| {
        let owned: Result<_, _> = forms.into_iter().map(own_of).collect();
        owned.map_err(NotASnapshot::Refused)
    };
    let m = match form {
        MoveForm::Rows(d) => Move::Rows(delta(d)?),
        MoveForm::Piece(d, heard) => Move::Piece {
            delta: delta(d)?,
            heard: heard_of(heard),
        },
        MoveForm::Own(forms) => Move::Own(owned(forms)?),
        MoveForm::StartedOver(d, forms) => Move::StartedOver {
            delta: delta(d)?,
            taken: owned(forms)?,
        },
    };
    Ok(m)
}

fn heard_form(heard: &Heard) -> HeardForm {
    let (era, count, digest) = match &heard.frontier {
        Frontier::Nothing => (0, 0, [0; 32]),
        Frontier::Named { era, count, digest } => (*era, *count, digest.to_digest()),
    };
    HeardForm {
        generation: heard.generation,
        era,
        count,
        digest,
        untrusted: heard.policy.untrusted.iter().cloned().collect(),
        root: heard.policy.root.clone(),
    }
}

/// A frontier named by an answer is never `Nothing`, so a print names one.
fn heard_of(form: HeardForm) -> Heard {
    Heard {
        generation: form.generation,
        frontier: Frontier::Named {
            era: form.era,
            count: form.count,
            digest: hash(&form.digest),
        },
        policy: Policy {
            untrusted: form.untrusted.into_iter().collect(),
            root: form.root,
        },
    }
}

fn row_form<N: Printed>(row: &Row<N, NoKeys>) -> RowFormOf<N> {
    form::row_form(row, N::form, |_| ())
}

fn row_of<N: Printed>(form: RowFormOf<N>) -> Result<Row<N, NoKeys>, String> {
    form::row_of(form, N::of_form, |()| Ok(NoKeys))
}

impl Printed for Object {
    /// 2: the landed and pending rows hold whole objects.
    const FORM: u32 = 2;
    type Form = ObjectForm;

    fn form(&self) -> ObjectForm {
        object_form(self)
    }

    fn of_form(form: ObjectForm) -> Result<Self, String> {
        Ok(object_of(form))
    }
}

fn object_form(o: &Object) -> ObjectForm {
    ObjectForm {
        name: o.name.to_digest(),
        rests_on: o.rests_on.iter().map(|p| p.to_digest()).collect(),
        prodrome: o.prodrome.as_ref().map(|p| p.to_digest()),
        literal: o.literal.clone(),
    }
}

fn object_of(form: ObjectForm) -> Object {
    Object {
        name: hash(&form.name),
        rests_on: form.rests_on.iter().map(hash).collect(),
        prodrome: form.prodrome.as_ref().map(hash),
        literal: form.literal,
    }
}

fn own_form(own: &Own<Object>) -> OwnForm {
    OwnForm {
        object: object_form(&own.node),
        answer: Turned {
            turn: own.turn,
            answer: own.answer.clone(),
        }
        .into(),
    }
}

fn own_of(form: OwnForm) -> Result<Own<Object>, String> {
    let Turned { turn, answer } = form.answer.try_into()?;
    Ok(Own {
        node: object_of(form.object),
        turn,
        answer,
    })
}

fn kept_form(kept: Kept<Object>) -> OwnForm {
    match kept {
        Kept::Whole(own) => own_form(&own),
        Kept::Over { name, epoch } => OwnForm {
            object: ObjectForm {
                name: name.to_digest(),
                rests_on: Vec::new(),
                prodrome: None,
                literal: String::new(),
            },
            answer: AnswerForm::Over { epoch },
        },
    }
}

fn kept_of(form: OwnForm) -> Result<Kept<Object>, String> {
    match form.answer {
        AnswerForm::Over { epoch } => Ok(Kept::Over {
            name: hash(&form.object.name),
            epoch,
        }),
        AnswerForm::Unsent
        | AnswerForm::Refused { .. }
        | AnswerForm::Taken
        | AnswerForm::LetGo
        | AnswerForm::TakenAt { .. }
        | AnswerForm::Again { .. } => own_of(form).map(Kept::Whole),
    }
}
