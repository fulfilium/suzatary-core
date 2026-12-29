//! The stores of objects as the tab's worker drives them, each at its own schema. Every move
//! answers its frame; a reading is made once per move, and an append extends it in place.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use prodrome_data::event::{Envelope, Hash, parse_envelope};
use prodrome_data::schema::Schema;
use prodrome_wasm_exports::{Opening, Replica};
use suzatary_lines::secretary::object_stores;
use suzatary_lines::wire::lines::ReceiptPayload;
use suzatary_signatures::chain_skeleton::ChainHeader;
use suzatary_skeleton::prints::Prints;
use suzatary_skeleton::replica::Skeletal;
use suzatary_store::replica::held::Node as _;
use suzatary_store::replica::objects::Printed;
use suzatary_store::replica::objects::{self, Move, Object, Objects};
use suzatary_store::replica::writes::{Answer, Refusal};
use suzatary_store::snapshot;
use suzatary_stores::asks::{AskEvent, AskVocabulary};
use ts_rs::TS;
use wasm_bindgen::JsError;

use suzatary_store::replica::pull::Shape;
use suzatary_store::replica::pulled::{Pulled, Since};
use suzatary_store::replica::pulling::Lands;

use crate::line_rows::{Step, hash_list, hashes, prints, whole};
use crate::pulls::{Puller, Stepped};
use crate::rows::{Lack, Rows};
use crate::{json, parsed, refused};

/// The vocabulary a store the tab holds reads its objects at: each `objects_store!` row says it.
pub(crate) trait Opened: Schema {
    /// What a reading is folded into, kept until the next move; `()` where nothing folds it.
    type Folded;
    fn vocabulary() -> Self::Vocabulary;
}

/// Why the standing objects make no reading.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Unread {
    /// This many objects are not on this device yet: nothing is wrong, and a fetch brings them.
    #[error("this store waits for {0} objects not on this device yet")]
    Waiting(usize),
    #[error("{0}")]
    Damaged(String),
}

/// A standing object as a reading takes it: its name, its literal, and the box's words where the
/// box refused it.
pub(crate) type Standing<'s> = (&'s Hash, &'s str, Option<&'s str>);

/// `N` is the node of the rows of its pull: a whole object, or a skeleton node whose literal is
/// held in `prints`. `SIGNATURES`: whether a signature is read with what it signs. A todo chain's
/// are, since who is trusted is read off them; a store's are not, so a signing keeps its reading.
pub(crate) struct Store<E: Opened, N = Object, const SIGNATURES: bool = false> {
    replica: Objects<N>,
    prints: Prints,
    read: OnceCell<Result<Replica<E>, Unread>>,
    pub(crate) folded: OnceCell<E::Folded>,
    version: u32,
    /// The version a move last said moved: a piece that moves the policy alone is said by the
    /// landing after it.
    told: u32,
    pull: Puller,
}

/// A store of objects lands each pull whole, and runs its own work around a landing only where
/// its rows say so (`Rows::SETTLES`).
fn shape<E: Opened, N: Rows<E>>() -> Shape {
    Shape {
        lands: Lands::Whole,
        settles: N::SETTLES,
    }
}

impl<E: Opened, N: Rows<E>, const SIGNATURES: bool> Default for Store<E, N, SIGNATURES> {
    fn default() -> Self {
        Store {
            replica: Objects::default(),
            prints: Prints::default(),
            read: OnceCell::new(),
            folded: OnceCell::new(),
            version: 0,
            told: 0,
            pull: Puller::new(shape::<E, N>()),
        }
    }
}

fn said_of(moved: bool) -> &'static str {
    if moved { "\"All\"" } else { "[]" }
}

impl<E: Opened, N: Rows<E>, const SIGNATURES: bool> Store<E, N, SIGNATURES> {
    /// The frontier a pull names as `since`, `""` for none.
    pub fn since(&self) -> String {
        self.replica
            .rows()
            .holding()
            .replica()
            .frontier()
            .digest()
            .map_or_else(String::new, |d| d.to_hex())
    }

    pub fn heads(&self) -> Result<String, JsError> {
        let heads = self.replica.rows().holding().replica().read().heads();
        json(&heads.iter().map(|name| name.to_hex()).collect::<Vec<_>>())
    }

    pub fn heard(&self) -> bool {
        self.replica.rows().landed().replica().spoken().is_some()
    }

    pub fn behind(&self, heads: &str) -> Result<bool, JsError> {
        let heads = hashes(heads, "heads")?;
        Ok(self
            .replica
            .rows()
            .holding()
            .replica()
            .read()
            .behind(&heads))
    }

    /// The box's answer kept as a piece beside the landed row: the frame.
    pub fn piece(&mut self, answer: &str, fetched_at: f64) -> Result<Vec<u8>, JsError> {
        let answer: N::Answer = parsed("answer", answer)?;
        let fetched_at = whole(fetched_at, "fetched_at")?;
        let m = self.took(answer, fetched_at).map_err(refused)?;
        framed(&m)
    }

    /// The pull's effects for the event `kind` with `arg` (`pulls`), the box's answer in `text`.
    pub fn pull(&mut self, kind: &str, arg: &str, text: &str, at: f64) -> Result<String, JsError> {
        let mut puller = std::mem::replace(&mut self.pull, Puller::new(shape::<E, N>()));
        let replica: &mut dyn Pulled<Answer = N::Answer, Step = Stepped, Refused = String> = self;
        let stepped = crate::pulls::step(&mut puller, replica, (kind, arg, text), at, N::piece);
        self.pull = puller;
        stepped
    }

    /// The frame the last pull's effect names by `index`.
    pub fn frame(&self, index: usize) -> Result<Vec<u8>, JsError> {
        self.pull.frame(index)
    }

    /// Whether a reading has asked for the store.
    pub fn wanted(&self) -> bool {
        self.pull.pull().wanted()
    }

    /// Whether a pull has ended whole since the store last started over.
    pub fn ever_whole(&self) -> bool {
        self.pull.pull().ever_whole()
    }

    /// `{untrusted, root}` as the latest word heard said them, or `null` before the box spoke.
    pub fn policy(&self) -> Result<String, JsError> {
        json(&self.replica.policy())
    }

    /// The frame of letting `names` go, each unsent write named with what rests on it, made and
    /// not taken: the replica takes it only through [`Store::apply`], once the caller kept the frame.
    pub fn let_go(&self, names: &str) -> Result<Vec<u8>, JsError> {
        let names = hashes(names, "names")?;
        framed(&self.replica.letting_go(&names))
    }

    /// `[<name>, …]`: the writes the box can never take as they are, each beside what rests on it
    /// (`ObjectReplica::stranded`).
    pub fn stranded(&self) -> Result<String, JsError> {
        let names = self
            .replica
            .stranded()
            .into_iter()
            .map(|o| o.name().to_hex());
        json(&names.collect::<Vec<_>>())
    }

    /// The frame of `literals`, a JSON array, written as the tab's own, made and not taken, as
    /// [`Store::let_go`]'s is: what [`Store::append`] made beside its signatures. A write that was let go or refused for good is
    /// written again, in its next turn; any other this replica already holds keeps its answer.
    pub fn writing(&self, literals: &str) -> Result<Vec<u8>, JsError> {
        let literals: Vec<String> = parsed("literals", literals)?;
        let schema = E::vocabulary();
        let objects = literals
            .into_iter()
            .map(|l| Object::read::<E>(&schema, l))
            .collect();
        framed(&self.replica.writing(objects))
    }

    /// Whether the landed rows hold all they say they hold: a log that lost its early frames does
    /// not, and is taken again.
    #[must_use]
    pub fn closed(&self) -> bool {
        self.replica.closed()
    }

    /// Whether the box holds all this replica holds and the landed row holds all the box said
    /// it holds: nothing is this tab's alone, and the box's heads are the landed row's.
    pub fn settled(&self) -> bool {
        let landed = self.replica.rows().landed();
        let reading = landed.replica().read();
        self.replica.untaken().is_empty()
            && reading.word().is_some_and(|w| w.heads == reading.heads())
    }

    /// The heads the box last said, as a JSON array, or `null` before it spoke.
    pub fn box_heads(&self) -> Result<String, JsError> {
        let landed = self.replica.rows().landed();
        let reading = landed.replica().read();
        json(
            &reading
                .word()
                .map(|w| w.heads.iter().map(|name| name.to_hex()).collect::<Vec<_>>()),
        )
    }

    /// The answer kept as a piece beside the landed row, with the policy it was read under.
    fn took(&mut self, answer: N::Answer, fetched_at: u64) -> Result<Move<N>, String> {
        let (said, policy) = N::said(&E::vocabulary(), answer, || {
            self.replica.rows().holding().replica().read().heads()
        })?;
        Ok(self.moved(|r| r.piece(said, policy, fetched_at)))
    }

    pub(crate) fn replica(&self) -> &Objects<N> {
        &self.replica
    }

    pub(crate) fn texts(&self) -> &Prints {
        &self.prints
    }

    pub fn land(&mut self) -> Result<Step, JsError> {
        self.step(Objects::<N>::land)
    }

    /// Every row reset. What the tab wrote stays: what the box took until rows of a later epoch land.
    pub fn start_over(&mut self) -> Result<Step, JsError> {
        self.step(Objects::<N>::start_over)
    }

    /// `{names, made: [{hash, literal}]}`: `events`, a JSON array of prints, each sealed as a
    /// `Change` over the kept reading and the changes before it, made and not taken. `names` holds
    /// the name of each event's object, in the events' order, a twin's too. `made` leaves a twin
    /// out, unless it is held refused for good: that object is handed back, so that
    /// [`Store::writing`] starts its next turn. The replica takes them only through [`Store::writing`] and
    /// [`Store::apply`], once the caller kept the frame, so a move the device could not keep is
    /// not held either. A failed append leaves no reading kept, so the next question makes one
    /// afresh.
    pub fn append(&mut self, events: &str) -> Result<String, JsError> {
        let events: Vec<String> = parsed("events", events)?;
        let mut read = match self.read.take() {
            Some(read) => read.map_err(|e| refused(e.to_string()))?,
            None => self.fresh().map_err(|e| refused(e.to_string()))?,
        };
        let mut changes = Vec::new();
        let mut names = Vec::new();
        for event in &events {
            let appended =
                prodrome_wasm_exports::append(&mut read, event, None).map_err(refused)?;
            let appended: Appended = parsed("append", &appended)?;
            names.push(appended.hash.clone());
            changes.extend(appended.objects);
            changes.extend(
                self.replica
                    .refusals()
                    .into_iter()
                    .filter(|(o, ..)| o.name().to_hex() == appended.hash)
                    .map(|(o, ..)| Text {
                        hash: appended.hash.clone(),
                        text: o.literal().to_owned(),
                    }),
            );
        }
        if changes.is_empty() {
            self.read = OnceCell::from(Ok(read));
        }
        json(&Written {
            names,
            made: changes
                .into_iter()
                .map(|o| WrittenObject {
                    hash: o.hash,
                    literal: o.text,
                })
                .collect(),
        })
    }

    /// `[[Posted]]`: the unsent, in posts the box takes whole; an object of a store
    /// that locks no words travels with no keys, and only a line names uploads.
    pub fn unsent(&self) -> Result<String, JsError> {
        json(
            &self
                .replica
                .unsent_pieces::<E>(&E::vocabulary(), crate::seal::POST_FITS, |o| {
                    serde_json::to_string(o.literal()).map_or(usize::MAX, |s| s.len() + 1)
                })
                .iter()
                .map(|piece| {
                    piece
                        .iter()
                        .map(|o| Posted {
                            hash: o.name().to_hex(),
                            turn: self.replica.turn(o.name()),
                            literal: o.literal().to_owned(),
                            keys: Vec::new(),
                            uploads: Vec::new(),
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>(),
        )
    }

    /// `[HeldWrite]`: each change the box has not taken or has refused, a signature counted
    /// with what it signs and never beside it (`Writes::held`).
    pub fn held_writes(&self) -> Result<String, JsError> {
        held_json(self.replica.held(), |o| !o.is_signature())
    }

    /// `[Seen]`: what this replica says of each object of `names`, a JSON array of hashes, in its
    /// order. It reads no register of the store, so it answers where a reading throws.
    pub fn seen(&self, names: &str) -> Result<String, JsError> {
        json(
            &hash_list(names, "names")?
                .iter()
                .map(|name| self.replica.seen(name))
                .collect::<Vec<_>>(),
        )
    }

    /// The box's answer to the post of `posted`, `[[<name>, <turn>], …]`.
    pub fn answered(&mut self, receipt: &str, posted: &str) -> Result<Step, JsError> {
        let receipt: ReceiptPayload = parsed("receipt", receipt)?;
        let posted = turns(posted)?;
        self.step(|r| r.answered_post(&posted, object_stores::answers(&receipt)))
    }

    /// The name of each write of this device a reading still reads, read off no object: with none, no
    /// question about its writes has anything to read.
    pub(crate) fn own_names(&self) -> impl Iterator<Item = String> {
        self.replica.wrote().map(|name| name.to_hex())
    }

    /// The name of each standing change this device wrote whose event `keep` takes: what a page was
    /// told it wrote.
    pub(crate) fn own_changes(&self, keep: impl Fn(&E) -> bool) -> Result<Vec<String>, Unread> {
        let schema = E::vocabulary();
        let own: std::collections::BTreeSet<&Hash> = self.replica.wrote().collect();
        let kept = |text: &str| match parse_envelope::<E>(&schema, text) {
            Ok(Envelope::Change(change)) => keep(change.event.as_ref()),
            Ok(_) | Err(_) => false,
        };
        let mut names: Vec<String> = self
            .standing_rows()?
            .into_iter()
            .filter(|(name, text, _)| own.contains(name) && kept(text))
            .map(|(name, _, _)| name.to_hex())
            .collect();
        names.sort_unstable();
        names.dedup();
        Ok(names)
    }

    /// `[<name>, …]`: the tab's unsent changes no signature it wrote covers.
    pub fn unsigned(&self) -> Result<String, JsError> {
        json(
            &self
                .replica
                .unsigned::<E>(&E::vocabulary())
                .iter()
                .map(|o| o.name().to_hex())
                .collect::<Vec<_>>(),
        )
    }

    /// `[{hash, kind, reason, literal, words, signature}]`: what the box refused for good, `kind`
    /// `Final` or `Outdated`; `literal` and `words` are the lines' alone, and null here; a
    /// signature tells nothing of its own, and is marked so.
    pub fn refusals(&self) -> Result<String, JsError> {
        json(
            &self
                .replica
                .refusals()
                .iter()
                .map(|(o, kind, reason)| serde_json::json!({ "hash": o.name().to_hex(), "kind": kind, "reason": reason, "literal": null, "words": null, "signature": o.is_signature() }))
                .collect::<Vec<_>>(),
        )
    }

    pub fn signed(&mut self, literal: &str) -> Result<Step, JsError> {
        let signature = Object::read::<E>(&E::vocabulary(), literal.to_owned());
        self.step(|r| r.write(vec![signature]))
    }

    /// The objects `posted` refused for good in the box's words `reason`.
    pub fn refuse(&mut self, posted: &str, reason: &str) -> Result<Step, JsError> {
        let posted = turns(posted)?;
        self.step(|r| r.answered_post(&posted, refusals_of(&posted, reason)))
    }

    /// A frame another tab appended taken: whether a reading moved.
    pub fn apply(&mut self, frame: &[u8]) -> Result<String, JsError> {
        let m = objects::unframe::<N>(frame).map_err(|e| refused(e.to_string()))?;
        self.moved(|r| r.apply(&m));
        Ok(self.said().to_owned())
    }

    pub fn snapshot(&self) -> Result<Vec<u8>, JsError> {
        snapshot::snapshot(&self.replica).map_err(|e| refused(e.to_string()))
    }

    /// What `bytes` and then `frames` hold joined into what this replica holds, so a move it made
    /// meanwhile stays: whether a reading moved. Refused, holding what it held, where one does not
    /// read.
    pub fn load(&mut self, bytes: Option<Vec<u8>>, frames: &[u8]) -> Result<String, JsError> {
        let mut kept: Objects<N> = match bytes {
            None => Objects::default(),
            Some(bytes) => snapshot::from_snapshot(&bytes).map_err(|e| refused(e.to_string()))?,
        };
        for frame in snapshot::frames(frames).map_err(|e| refused(e.to_string()))? {
            kept.apply(&objects::unframe::<N>(frame).map_err(|e| refused(e.to_string()))?);
        }
        self.moved(|r| r.join(&kept));
        Ok(self.said().to_owned())
    }

    /// Counts the moves of what a reading reads.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// The Prodrome's replica of the standing objects, made once per move.
    pub fn reading(&self) -> Result<&Replica<E>, JsError> {
        self.kept().map_err(|e| refused(e.to_string()))
    }

    /// [`Store::reading`], or why the standing objects do not read.
    pub(crate) fn kept(&self) -> Result<&Replica<E>, &Unread> {
        self.read.get_or_init(|| self.fresh()).as_ref()
    }

    fn fresh(&self) -> Result<Replica<E>, Unread> {
        let rows = self.standing()?;
        let opening = Opening::keeper(&rows).map_err(Unread::Damaged)?;
        Ok(Replica::at(E::vocabulary(), opening))
    }

    /// What the reading leaves out, as `Tips`.
    pub fn tips(&self) -> Result<String, JsError> {
        let tips = prodrome_wasm_exports::tips(self.reading()?).map_err(refused)?;
        let marks = crate::left_out::Marks::of(self.own_rows());
        json(&crate::left_out::cured(&tips, &marks).map_err(refused)?)
    }

    /// This device's standing writes.
    fn own_rows(&self) -> impl Iterator<Item = Standing<'_>> {
        self.replica
            .standing_own()
            .into_iter()
            .map(|own| (own.node.name(), own.node.literal(), own.answer.refusal()))
    }

    /// Every standing object, the box's and then this device's; refused while a literal is
    /// lacking.
    pub(crate) fn standing_rows(&self) -> Result<Vec<Standing<'_>>, Unread> {
        let landed = self.replica.rows().landed().replica().read();
        let theirs = N::reading(landed.nodes().collect(), &self.prints, SIGNATURES)
            .map_err(|lacking| Unread::Waiting(lacking.len()))?;
        Ok(theirs
            .into_iter()
            .map(|(name, text)| (name, text, None))
            .chain(self.own_rows())
            .collect())
    }

    /// The standing objects as the Prodrome's replica reads them, `[{hash, text}]`.
    pub(crate) fn standing(&self) -> Result<String, Unread> {
        let rows: Vec<_> = self
            .standing_rows()?
            .into_iter()
            .map(|(name, text, refused)| {
                let name = name.to_hex();
                match refused {
                    Some(words) => {
                        serde_json::json!({ "hash": name, "text": text, "refused": words })
                    }
                    None => serde_json::json!({ "hash": name, "text": text }),
                }
            })
            .collect();
        serde_json::to_string(&rows)
            .map_err(|e| Unread::Damaged(format!("could not print the objects: {e}")))
    }

    fn moved_step(&mut self, f: impl FnOnce(&mut Objects<N>) -> Move<N>) -> Stepped {
        let m = self.moved(f);
        Stepped {
            frame: objects::frame(&m).map_err(|e| e.to_string()),
            moved: self.said().to_owned(),
        }
    }

    fn step(&mut self, f: impl FnOnce(&mut Objects<N>) -> Move<N>) -> Result<Step, JsError> {
        let m = self.moved(f);
        Ok(Step::of(framed(&m)?, self.said().to_owned()))
    }

    /// Whether a reading moved since a move last said so.
    fn said(&mut self) -> &'static str {
        let news = self.version != self.told;
        self.told = self.version;
        said_of(news)
    }

    /// `f` done to the replica; a move of the standing objects or of the policy is a new version.
    fn moved<T>(&mut self, f: impl FnOnce(&mut Objects<N>) -> T) -> T {
        let read = |replica: &Objects<N>| {
            let landed = replica.rows().landed().replica().read();
            let names: Vec<_> = landed
                .nodes()
                .filter(|n| n.reads(SIGNATURES))
                .map(|n| (*n.name(), None))
                .chain(
                    replica
                        .standing_own()
                        .into_iter()
                        .map(|o| (*o.node.name(), o.answer.refusal().map(str::to_owned))),
                )
                .collect();
            (names, replica.policy().cloned())
        };
        let was = read(&self.replica);
        let done = f(&mut self.replica);
        if read(&self.replica) != was {
            self.bump();
        }
        done
    }

    fn bump(&mut self) {
        self.read = OnceCell::new();
        self.folded = OnceCell::new();
        self.version = self.version.wrapping_add(1);
    }

    /// `add` (`[{hash, text}]`, each admitted against its name) held, `drop` let go: whether a reading moved.
    pub fn hold(&mut self, add: &str, drop: &str) -> Result<String, JsError> {
        let add = prints(add, "add")?;
        let drop = hashes(drop, "drop")?;
        let was = self.prints.moves();
        self.prints.hold(add, &drop);
        if self.prints.moves() != was {
            self.bump();
        }
        Ok(self.said().to_owned())
    }

    /// `[<name>, …]`: every literal held.
    pub fn held(&self) -> Result<String, JsError> {
        json(
            &self
                .prints
                .names()
                .map(|name| name.to_hex())
                .collect::<Vec<_>>(),
        )
    }

    /// `[<name>, …]`: every object the skeleton names, landed or not.
    pub fn named(&self) -> Result<String, JsError> {
        json(
            &self
                .replica
                .rows()
                .holding()
                .replica()
                .nodes()
                .map(|node| node.name().to_hex())
                .collect::<Vec<_>>(),
        )
    }

    /// `{first, rest}`, each `[{hash, size}]`: the nodes a reading lacks, the frontiers first.
    pub fn lacking(&self) -> Result<String, JsError> {
        let landed = self.replica.rows().landed().replica().read();
        let (first, rest) = N::lacking(landed.nodes().collect(), &self.prints);
        let named = |lacks: Vec<Lack<'_>>| {
            lacks
                .into_iter()
                .map(|l| Needed {
                    hash: l.hash.to_hex(),
                    size: l.size,
                })
                .collect()
        };
        json(&Lacking {
            first: named(first),
            rest: named(rest),
        })
    }
}

impl<E: Opened, N: Rows<E>, const SIGNATURES: bool> Pulled for Store<E, N, SIGNATURES> {
    type Answer = N::Answer;
    type Step = Stepped;
    type Refused = String;

    fn since(&self) -> Since {
        Since::of(self.replica.rows().holding().replica().frontier().digest())
    }

    fn heads(&self) -> std::collections::BTreeSet<Hash> {
        self.replica.rows().holding().replica().read().heads()
    }

    fn generation(&self) -> u64 {
        let rows = self.replica.rows();
        rows.landed().generation().max(rows.pending().generation())
    }

    fn behind(&self, heads: &std::collections::BTreeSet<Hash>) -> bool {
        self.replica.rows().holding().replica().read().behind(heads)
    }

    fn overtaken(&self, epoch: u64) -> bool {
        self.replica.rows().overtaken(epoch)
    }

    fn went_back(&self, epoch: u64) -> bool {
        self.replica.rows().went_back(epoch)
    }

    fn closed(&self) -> bool {
        self.replica.closed()
    }

    fn piece(&mut self, answer: N::Answer, fetched_at: u64) -> Result<Stepped, String> {
        let m = self.took(answer, fetched_at)?;
        Ok(Stepped {
            frame: objects::frame(&m).map_err(|e| e.to_string()),
            moved: said_of(false).to_owned(),
        })
    }

    fn land(&mut self) -> Stepped {
        self.moved_step(Objects::<N>::land)
    }

    fn start_over(&mut self) -> Stepped {
        self.moved_step(Objects::<N>::start_over)
    }
}

impl Store<AskEvent> {
    pub(crate) fn standing_envelopes(&self) -> Vec<(Hash, Envelope<AskEvent>)> {
        let schema = AskVocabulary;
        self.replica
            .standing()
            .iter()
            .filter_map(|o| Some((*o.name(), parse_envelope(&schema, o.literal()).ok()?)))
            .collect()
    }
}

impl<E: suzatary_stores::stores::Store + Opened> Store<E> {
    /// The asks' refusals of what the tab wrote here, held as refused; none where none is new.
    pub fn refused_in(&mut self, asks: &Store<AskEvent>) -> Result<Option<Step>, JsError> {
        let objects = asks.standing_envelopes();
        let refused =
            suzatary_stores::asks::refusals(objects.iter().map(|(name, o)| (name, o)), &E::KIND);
        let m = self.moved(|r| r.refused(refused));
        match &m {
            Move::Own(owned) if owned.is_empty() => Ok(None),
            Move::Own(_) | Move::Rows(_) | Move::Piece { .. } | Move::StartedOver { .. } => {
                Ok(Some(Step::of(framed(&m)?, self.said().to_owned())))
            }
        }
    }
}

impl<E: Opened, N: Rows<E>, const SIGNATURES: bool> Store<E, N, SIGNATURES> {
    /// `[{hash, reason, literal, words, at, signature}]`: what the box has not taken yet, in the
    /// rule's words; `literal`, `words` and `at` are the lines' alone, and null here; a signature
    /// tells nothing of its own, and is marked so.
    pub fn waiting(&self) -> Result<String, JsError> {
        json(
            &self
                .replica
                .waiting()
                .iter()
                .map(|(o, reason)| serde_json::json!({ "hash": o.name().to_hex(), "reason": reason, "literal": null, "words": null, "at": null, "signature": o.is_signature() }))
                .collect::<Vec<_>>(),
        )
    }
}

/// `[[<name>, <turn>], …]`: the writes of one post, each in the turn it was posted.
pub(crate) fn turns(posted: &str) -> Result<BTreeMap<Hash, u32>, JsError> {
    parsed::<Vec<(String, u32)>>("posted", posted)?
        .into_iter()
        .map(|(name, turn)| {
            let name = Hash::new(&name).map_err(|e| refused(format!("posted: {e}")))?;
            Ok((name, turn))
        })
        .collect()
}

/// The box's words `reason` refusing each write of `posted` for good.
pub(crate) fn refusals_of(posted: &BTreeMap<Hash, u32>, reason: &str) -> Vec<(Hash, Answer)> {
    let refusal = |name: &Hash| {
        let answer = Answer::Refused {
            kind: Refusal::Final,
            reason: reason.to_owned(),
        };
        (*name, answer)
    };
    posted.keys().map(refusal).collect()
}

pub(crate) fn framed<N: Printed>(m: &Move<N>) -> Result<Vec<u8>, JsError> {
    objects::frame(m).map_err(|e| refused(e.to_string()))
}

/// A literal a reading lacks: its name, and its size in bytes.
#[derive(serde::Serialize, TS)]
pub(crate) struct Needed {
    hash: String,
    size: usize,
}

/// The literals a reading lacks: the frontiers' first, then the rest.
#[derive(serde::Serialize, TS)]
pub(crate) struct Lacking {
    first: Vec<Needed>,
    rest: Vec<Needed>,
}

/// What the Prodrome's `append` answers.
#[derive(serde::Deserialize)]
struct Appended {
    hash: String,
    objects: Vec<Text>,
}

#[derive(serde::Deserialize)]
struct Text {
    hash: String,
    text: String,
}

/// A store's exports at one schema: a macro because `#[wasm_bindgen]` exports no generic item. A
/// store `unread` exports no register readings, which only a schema with a JSON view answers.
/// Only a store the stores' table says a tab writes (`Written`) is `written` and exports
/// `waiting`; a store not named so is asserted the box's alone.
macro_rules! objects_store {
    ($name:ident = $schema:ty, written) => {
        $crate::object_rows::objects_store!($name = $schema, written, unread);
        $crate::object_rows::objects_store!(@readings $name);
    };
    ($name:ident = $schema:ty, written, unread) => {
        $crate::object_rows::objects_store!(@base $name = $schema, suzatary_store::replica::objects::Object, false, Default::default(), ());
        $crate::object_rows::objects_store!(@refusable $name);
        $crate::object_rows::objects_store!(@waiting $name);
    };
    ($name:ident = $schema:ty, chain) => {
        $crate::object_rows::objects_store!(@base $name = $schema, suzatary_skeleton::replica::Skeletal<suzatary_signatures::chain_skeleton::ChainHeader>, true, suzatary_record::record::chain_vocabulary(), ());
        $crate::object_rows::objects_store!(@waiting $name);
        $crate::object_rows::objects_store!(@literals $name);
        $crate::object_rows::objects_store!(@letgo $name);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            pub fn policy(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.policy()
            }
            #[must_use]
            pub fn settled(&self) -> bool {
                self.0.settled()
            }
            pub fn box_heads(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.box_heads()
            }
        }
    };
    ($name:ident = $schema:ty, inbox) => {
        $crate::object_rows::objects_store!(@base $name = $schema, suzatary_skeleton::replica::Skeletal<suzatary_inbox::wire::skeleton::InboxHeader>, false, suzatary_inbox::secretary::inbox_event::InboxVocabulary, suzatary_inbox::secretary::inbox::Fold);
        $crate::object_rows::objects_store!(@waiting $name);
        $crate::object_rows::objects_store!(@literals $name);
        $crate::object_rows::objects_store!(@letgo $name);
        $crate::object_rows::objects_store!(@readings $name);
    };
    (@literals $name:ident) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            /// The literals fetched by name held and let go (`Store::hold`).
            pub fn hold(&mut self, add: &str, drop: &str) -> Result<String, wasm_bindgen::JsError> {
                self.0.hold(add, drop)
            }
            pub fn held(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.held()
            }
            pub fn named(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.named()
            }
            pub fn lacking(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.lacking()
            }
        }
    };
    (@letgo $name:ident) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            pub fn let_go(&self, names: &str) -> Result<Vec<u8>, wasm_bindgen::JsError> {
                self.0.let_go(names)
            }
            pub fn stranded(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.stranded()
            }
        }
    };
    (@waiting $name:ident) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            pub fn waiting(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.waiting()
            }
            /// An object store's writes carry no instant of their own, so no clock makes one due.
            #[must_use]
            pub fn due(&self, _ahead: Option<f64>, _now: f64) -> Option<f64> {
                None
            }
        }
    };
    (@refusable $name:ident) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            pub fn refused_in(
                &mut self,
                asks: &$crate::asks::Asks,
            ) -> Result<Option<$crate::line_rows::Step>, wasm_bindgen::JsError> {
                self.0.refused_in(&asks.0)
            }
        }
    };
    ($name:ident = $schema:ty) => {
        $crate::object_rows::objects_store!($name = $schema, unread);
        $crate::object_rows::objects_store!(@readings $name);
    };
    ($name:ident = $schema:ty, unread) => {
        $crate::object_rows::objects_store!(@base $name = $schema, suzatary_store::replica::objects::Object, false, Default::default(), ());
        $crate::object_rows::objects_store!(@refusable $name);
        const _: () = assert!(
            matches!(
                <$schema as suzatary_stores::stores::Store>::KIND.writer(),
                suzatary_stores::stores::Writer::Box
            ),
            "a store a tab writes is `written`"
        );
    };
    (@readings $name:ident) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            /// Every entity's registers at `at` (ISO, or `null`) under `untrusted`.
            pub fn readings(
                &self,
                at: Option<String>,
                untrusted: &str,
            ) -> Result<String, wasm_bindgen::JsError> {
                prodrome_wasm_exports::thrown(prodrome_wasm_exports::readings(
                    self.0.reading()?,
                    at,
                    untrusted,
                ))
            }
        }
    };
    (@base $name:ident = $schema:ty, $rows:ty, $signatures:literal, $vocabulary:expr, $folded:ty) => {
        impl $crate::object_rows::Opened for $schema {
            type Folded = $folded;

            fn vocabulary() -> Self::Vocabulary {
                $vocabulary
            }
        }

        #[doc = concat!("The store of objects at `", stringify!($schema), "` the tab holds.")]
        #[wasm_bindgen::prelude::wasm_bindgen]
        #[derive(Default)]
        pub struct $name(pub(crate) $crate::object_rows::Store<$schema, $rows, $signatures>);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            #[wasm_bindgen(constructor)]
            #[must_use]
            pub fn new() -> $name {
                $name::default()
            }
            #[must_use]
            pub fn since(&self) -> String {
                self.0.since()
            }
            pub fn heads(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.heads()
            }
            #[must_use]
            pub fn heard(&self) -> bool {
                self.0.heard()
            }
            pub fn behind(&self, heads: &str) -> Result<bool, wasm_bindgen::JsError> {
                self.0.behind(heads)
            }
            pub fn piece(
                &mut self,
                answer: &str,
                fetched_at: f64,
            ) -> Result<Vec<u8>, wasm_bindgen::JsError> {
                self.0.piece(answer, fetched_at)
            }
            pub fn land(&mut self) -> Result<$crate::line_rows::Step, wasm_bindgen::JsError> {
                self.0.land()
            }
            pub fn pull(
                &mut self,
                kind: &str,
                arg: &str,
                text: &str,
                at: f64,
            ) -> Result<String, wasm_bindgen::JsError> {
                self.0.pull(kind, arg, text, at)
            }
            pub fn frame(&self, index: usize) -> Result<Vec<u8>, wasm_bindgen::JsError> {
                self.0.frame(index)
            }
            #[must_use]
            pub fn wanted(&self) -> bool {
                self.0.wanted()
            }
            #[must_use]
            pub fn ever_whole(&self) -> bool {
                self.0.ever_whole()
            }
            pub fn start_over(&mut self) -> Result<$crate::line_rows::Step, wasm_bindgen::JsError> {
                self.0.start_over()
            }
            pub fn append(&mut self, events: &str) -> Result<String, wasm_bindgen::JsError> {
                self.0.append(events)
            }
            pub fn writing(&self, literals: &str) -> Result<Vec<u8>, wasm_bindgen::JsError> {
                self.0.writing(literals)
            }
            #[must_use]
            pub fn closed(&self) -> bool {
                self.0.closed()
            }
            pub fn unsent(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.unsent()
            }
            pub fn held_writes(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.held_writes()
            }
            pub fn seen(&self, names: &str) -> Result<String, wasm_bindgen::JsError> {
                self.0.seen(names)
            }
            pub fn unsigned(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.unsigned()
            }
            pub fn refusals(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.refusals()
            }
            pub fn signed(
                &mut self,
                literal: &str,
            ) -> Result<$crate::line_rows::Step, wasm_bindgen::JsError> {
                self.0.signed(literal)
            }
            pub fn answered(
                &mut self,
                receipt: &str,
                posted: &str,
            ) -> Result<$crate::line_rows::Step, wasm_bindgen::JsError> {
                self.0.answered(receipt, posted)
            }
            pub fn refuse(
                &mut self,
                posted: &str,
                reason: &str,
            ) -> Result<$crate::line_rows::Step, wasm_bindgen::JsError> {
                self.0.refuse(posted, reason)
            }
            pub fn apply(&mut self, frame: &[u8]) -> Result<String, wasm_bindgen::JsError> {
                self.0.apply(frame)
            }
            pub fn snapshot(&self) -> Result<Vec<u8>, wasm_bindgen::JsError> {
                self.0.snapshot()
            }
            pub fn load(
                &mut self,
                bytes: Option<Vec<u8>>,
                frames: &[u8],
            ) -> Result<String, wasm_bindgen::JsError> {
                self.0.load(bytes, frames)
            }
            #[must_use]
            pub fn version(&self) -> u32 {
                self.0.version()
            }
            pub fn tips(&self) -> Result<String, wasm_bindgen::JsError> {
                self.0.tips()
            }
        }
    };
}
pub(crate) use objects_store;

#[cfg(test)]
#[path = "object_rows_signed.rs"]
mod signed;

#[cfg(test)]
#[path = "object_rows_tap.rs"]
mod tap;

/// Whether `bytes`, a snapshot or a frame printed under a replica's form, are of `form` (`"This"`),
/// of another (`"Other"`, an earlier build's), or too short to name one (`"None"`).
pub(crate) fn form_of(form: u32, bytes: &[u8]) -> &'static str {
    match bytes.first_chunk::<4>() {
        None => "None",
        Some(found) if u32::from_le_bytes(*found) == form => "This",
        Some(_) => "Other",
    }
}

/// `"This"`, `"Other"` or `"None"`: whether `bytes`, a snapshot or a frame of a store of whole
/// objects, are of the form this build reads, of an earlier build's, or too short to name one.
#[wasm_bindgen::prelude::wasm_bindgen]
#[must_use]
pub fn objects_form(bytes: &[u8]) -> String {
    form_of(<Objects as snapshot::Held>::FORM, bytes).to_owned()
}

/// [`objects_form`] of the inbox, whose rows are a skeleton.
#[wasm_bindgen::prelude::wasm_bindgen]
#[must_use]
pub fn inbox_form(bytes: &[u8]) -> String {
    form_of(
        <Objects<Skeletal<suzatary_inbox::wire::skeleton::InboxHeader>> as snapshot::Held>::FORM,
        bytes,
    )
    .to_owned()
}

/// [`objects_form`] of a chain, whose rows are a skeleton.
#[wasm_bindgen::prelude::wasm_bindgen]
#[must_use]
pub fn chain_form(bytes: &[u8]) -> String {
    form_of(
        <Objects<Skeletal<ChainHeader>> as snapshot::Held>::FORM,
        bytes,
    )
    .to_owned()
}

/// What `append` made: the name of each object that holds an event of the call, in the call's order, and
/// the objects this replica did not hold before it.
#[derive(serde::Serialize, TS)]
pub(crate) struct Written {
    names: Vec<String>,
    made: Vec<WrittenObject>,
}

#[derive(serde::Serialize, TS)]
pub(crate) struct WrittenObject {
    pub(crate) hash: String,
    pub(crate) literal: String,
}

/// One write of a post: `turn` is which try at it this is, `keys` each slot's key in hex in slot order,
/// and `uploads` the files it names, by id.
#[derive(serde::Serialize, TS)]
pub(crate) struct Posted {
    pub(crate) hash: String,
    pub(crate) turn: u32,
    pub(crate) literal: String,
    pub(crate) keys: Vec<String>,
    pub(crate) uploads: Vec<String>,
}

/// A write the box has not taken or has refused.
#[derive(serde::Serialize, TS)]
pub(crate) struct HeldWrite {
    name: String,
    standing: suzatary_store::replica::writes::Standing,
}

/// `[HeldWrite]` of the writes `held` that `keep` names: what a shell lists as not sent yet.
pub(crate) fn held_json<N: suzatary_store::replica::held::Node>(
    held: Vec<(&N, suzatary_store::replica::writes::Standing)>,
    keep: impl Fn(&N) -> bool,
) -> Result<String, JsError> {
    json(
        &held
            .into_iter()
            .filter(|(node, _)| keep(node))
            .map(|(node, standing)| HeldWrite {
                name: node.name().to_hex(),
                standing,
            })
            .collect::<Vec<_>>(),
    )
}
