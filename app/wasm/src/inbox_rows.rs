//! The inbox as the tab's worker drives it: a skeleton pulled by the box's `skeleton` route, and
//! the literals fetched by name (`hold`). A reading is made of every object a fold reads, or it
//! refuses with what it waits for: the worker fetches `lacking` first (`inboxsync.ts`).

use std::cell::OnceCell;
use std::collections::BTreeSet;

use prodrome_data::event::Hash;
use prodrome_wasm_exports::Replica;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary};
use suzatary_inbox::secretary::inbox_replica::{InboxReplica, Standing};
use suzatary_inbox::wire::skeleton::{InboxHeader, InboxSkeleton};
use suzatary_store::replica::pull::{Settles, Shape};
use suzatary_store::replica::pulled::{Piece, Pulled, Since};
use suzatary_store::replica::pulling::Lands;
use suzatary_store::replica::skeletal::{self, Answer, Skeleton, SkeletonDelta};
use suzatary_store::snapshot;
use wasm_bindgen::prelude::*;

use crate::line_rows::{Step, hashes, whole};
use crate::object_rows::form_of;
use crate::pulls::{Puller, Stepped};
use crate::{json, refused};

/// The inbox lands each pull whole and runs nothing of its own before.
const SHAPE: Shape = Shape {
    lands: Lands::Whole,
    settles: Settles::Never,
};

/// The proposals the tab holds: the box's skeleton of the inbox and the literals it fetched.
#[wasm_bindgen]
pub struct Proposals {
    replica: InboxReplica,
    read: OnceCell<Result<Replica<InboxEvent>, String>>,
    version: u32,
    /// The version a move last said moved.
    told: u32,
    pull: Puller,
}

impl Default for Proposals {
    fn default() -> Self {
        Proposals {
            replica: InboxReplica::default(),
            read: OnceCell::new(),
            version: 0,
            told: 0,
            pull: Puller::new(SHAPE),
        }
    }
}

fn said_of(moved: bool) -> &'static str {
    if moved { "\"All\"" } else { "[]" }
}

#[wasm_bindgen]
impl Proposals {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Proposals {
        Proposals::default()
    }

    /// The pull's effects for the event `kind` with `arg` (`pulls`), the box's skeleton in `text`.
    pub fn pull(&mut self, kind: &str, arg: &str, text: &str, at: f64) -> Result<String, JsError> {
        let mut puller = std::mem::replace(&mut self.pull, Puller::new(SHAPE));
        let stepped = crate::pulls::step(&mut puller, self, (kind, arg, text), at, answer_of);
        self.pull = puller;
        stepped
    }

    /// The frame the last pull's effect names by `index`.
    pub fn frame(&self, index: usize) -> Result<Vec<u8>, JsError> {
        self.pull.frame(index)
    }

    /// Whether a reading has asked for the inbox.
    #[must_use]
    pub fn wanted(&self) -> bool {
        self.pull.pull().wanted()
    }

    /// Whether a pull has ended whole since the inbox last started over.
    #[must_use]
    pub fn ever_whole(&self) -> bool {
        self.pull.pull().ever_whole()
    }

    /// The frontier a pull names as `since`, `""` for none.
    #[must_use]
    pub fn since(&self) -> String {
        self.skeleton()
            .rows()
            .holding()
            .replica()
            .frontier()
            .digest()
            .map_or_else(String::new, |d| d.as_str().to_owned())
    }

    pub fn heads(&self) -> Result<String, JsError> {
        let heads = self.skeleton().rows().holding().replica().read().heads();
        json(&heads.iter().map(Hash::as_str).collect::<Vec<_>>())
    }

    /// Whether the landed row has heard the box.
    #[must_use]
    pub fn heard(&self) -> bool {
        self.skeleton().rows().landed().replica().spoken().is_some()
    }

    pub fn behind(&self, heads: &str) -> Result<bool, JsError> {
        let heads = hashes(heads, "heads")?;
        Ok(self
            .skeleton()
            .rows()
            .holding()
            .replica()
            .read()
            .behind(&heads))
    }

    /// Whether the landed row holds all it says it holds.
    #[must_use]
    pub fn closed(&self) -> bool {
        self.skeleton().rows().closed(Lands::Whole)
    }

    /// The box's skeleton (`InboxSkeleton` JSON) kept as a piece beside the landed row: its frame.
    pub fn piece(&mut self, answer: &str, fetched_at: f64) -> Result<Vec<u8>, JsError> {
        let answer: InboxSkeleton =
            serde_json::from_str(answer).map_err(|e| refused(format!("answer: {e}")))?;
        let delta = self
            .replica
            .skeleton
            .piece(Answer::from(answer), whole(fetched_at, "fetched_at")?)
            .map_err(|e| refused(e.to_string()))?;
        skeletal::frame(&delta).map_err(|e| refused(e.to_string()))
    }

    pub fn land(&mut self) -> Result<Step, JsError> {
        self.step(Skeleton::land)
    }

    /// Every row reset: what a later epoch of the box starts again from.
    pub fn start_over(&mut self) -> Result<Step, JsError> {
        self.step(Skeleton::start_over)
    }

    /// A frame another tab appended taken: whether a reading moved.
    pub fn apply(&mut self, frame: &[u8]) -> Result<String, JsError> {
        let delta = skeletal::unframe(frame).map_err(|e| refused(e.to_string()))?;
        self.moved(|r| r.skeleton.apply(&delta));
        Ok(self.said().to_owned())
    }

    pub fn snapshot(&self) -> Result<Vec<u8>, JsError> {
        snapshot::snapshot(self.skeleton()).map_err(|e| refused(e.to_string()))
    }

    /// What the snapshot `bytes` (none for the empty one) and then `frames` hold joined into what
    /// this replica holds: whether a reading moved. Refused, holding what it held, where one does
    /// not read.
    pub fn load(&mut self, bytes: Option<Vec<u8>>, frames: &[u8]) -> Result<String, JsError> {
        let mut kept: Skeleton<InboxHeader> = match bytes {
            None => Skeleton::default(),
            Some(bytes) => snapshot::from_snapshot(&bytes).map_err(|e| refused(e.to_string()))?,
        };
        for frame in snapshot::frames(frames).map_err(|e| refused(e.to_string()))? {
            kept.apply(&skeletal::unframe(frame).map_err(|e| refused(e.to_string()))?);
        }
        self.moved(|r| r.skeleton.join(&kept));
        Ok(self.said().to_owned())
    }

    /// Moves with each change of what a reading reads.
    #[must_use]
    pub fn version(&self) -> u32 {
        self.version
    }

    /// `add`, `[{hash, text}]`, each a literal the tab's content admission checked against its
    /// name, held, and `drop`, `[<name>, …]`, let go: whether a reading moved.
    pub fn hold(&mut self, add: &str, drop: &str) -> Result<String, JsError> {
        #[derive(serde::Deserialize)]
        struct Row {
            hash: String,
            text: String,
        }
        let add: Vec<Row> = serde_json::from_str(add).map_err(|e| refused(format!("add: {e}")))?;
        let add = add
            .into_iter()
            .map(|r| {
                Hash::new(r.hash.clone())
                    .map(|name| (name, r.text))
                    .map_err(|_| refused(format!("add: {} is no name", r.hash)))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let drop: BTreeSet<Hash> = hashes(drop, "drop")?;
        self.moved(|r| r.prints.hold(add, &drop));
        Ok(self.said().to_owned())
    }

    /// `[<name>, …]`: every literal held.
    pub fn held(&self) -> Result<String, JsError> {
        json(
            &self
                .replica
                .prints
                .names()
                .map(Hash::as_str)
                .collect::<Vec<_>>(),
        )
    }

    /// `[<name>, …]`: every object the skeleton names, landed or not.
    pub fn named(&self) -> Result<String, JsError> {
        json(
            &self
                .skeleton()
                .rows()
                .holding()
                .replica()
                .nodes()
                .map(|node| suzatary_store::replica::held::Node::name(node).as_str())
                .collect::<Vec<_>>(),
        )
    }

    /// `{first, rest}`, each `[{hash, size}, …]`: the nodes a reading reads whose literals are
    /// not held, those of the proposals that wait on the owner first.
    pub fn lacking(&self) -> Result<String, JsError> {
        let named = |nodes: Vec<&suzatary_store::replica::skeletal::Skeletal<InboxHeader>>| {
            nodes
                .into_iter()
                .map(|node| {
                    serde_json::json!({
                        "hash": suzatary_store::replica::held::Node::name(node).as_str(),
                        "size": node.size(),
                    })
                })
                .collect::<Vec<_>>()
        };
        let (first, rest) = self.replica.lacking_first();
        json(&serde_json::json!({ "first": named(first), "rest": named(rest) }))
    }

    /// Every entity's registers at `at` (ISO, or `null`) under `untrusted`.
    pub fn readings(&self, at: Option<String>, untrusted: &str) -> Result<String, JsError> {
        prodrome_wasm_exports::thrown(prodrome_wasm_exports::readings(
            self.reading()?,
            at,
            untrusted,
        ))
    }

    /// `{excluded}`: what the reading leaves out. Refused while the reading waits for content.
    pub fn tips(&self) -> Result<String, JsError> {
        prodrome_wasm_exports::tips(self.reading()?).map_err(refused)
    }
}

impl Proposals {
    fn skeleton(&self) -> &Skeleton<InboxHeader> {
        &self.replica.skeleton
    }

    /// The Prodrome's replica of the objects a fold reads, made once per move; refused while it
    /// waits for the content of some.
    pub(crate) fn reading(&self) -> Result<&Replica<InboxEvent>, JsError> {
        self.read
            .get_or_init(|| match self.replica.standing() {
                Standing::Whole(objects) => {
                    let standing = objects
                        .iter()
                        .map(|(name, text)| serde_json::json!({ "hash": name.as_str(), "text": text }))
                        .collect::<Vec<_>>();
                    serde_json::to_string(&standing)
                        .map_err(|e| format!("could not print the objects: {e}"))
                        .and_then(|standing| {
                            Replica::at(
                                InboxVocabulary,
                                &standing,
                                prodrome_wasm_exports::Sender::Stranger,
                            )
                        })
                }
                Standing::Fetching(lacking) => Err(format!(
                    "the inbox waits for {} objects not on this device yet",
                    lacking.len()
                )),
            })
            .as_ref()
            .map_err(refused)
    }

    /// Whether a reading moved since a move last said so.
    fn said(&mut self) -> &'static str {
        let news = self.version != self.told;
        self.told = self.version;
        said_of(news)
    }

    /// `f` done to the replica; a move of what a reading reads is a new version.
    fn moved<T>(&mut self, f: impl FnOnce(&mut InboxReplica) -> T) -> T {
        let key = |r: &InboxReplica| -> (Vec<Hash>, u32) {
            (
                r.skeleton
                    .landed()
                    .into_iter()
                    .map(|n| suzatary_store::replica::held::Node::name(n).clone())
                    .collect(),
                r.prints.moves(),
            )
        };
        let was = key(&self.replica);
        let done = f(&mut self.replica);
        if key(&self.replica) != was {
            self.read = OnceCell::new();
            self.version = self.version.wrapping_add(1);
        }
        done
    }

    fn step(
        &mut self,
        f: impl FnOnce(&mut Skeleton<InboxHeader>) -> SkeletonDelta<InboxHeader>,
    ) -> Result<Step, JsError> {
        let delta = self.moved(|r| f(&mut r.skeleton));
        Ok(Step::of(
            skeletal::frame(&delta).map_err(|e| refused(e.to_string()))?,
            self.said().to_owned(),
        ))
    }
}

fn answer_of(text: &str) -> Result<Piece<InboxSkeleton>, String> {
    let a: InboxSkeleton = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let heads = match &a.heads {
        // The heads the asker names: no move of the box's to compare a refusal against.
        suzatary_store::wire::store::Heads::Held => BTreeSet::new(),
        suzatary_store::wire::store::Heads::These { heads } => heads
            .iter()
            .map(|h| Hash::new(h.clone()).map_err(|e| e.to_string()))
            .collect::<Result<_, _>>()?,
    };
    Ok(Piece {
        epoch: a.epoch,
        rest: a.rest as u64,
        size: a.size as u64,
        weight: a.weight as u64,
        heads,
        answer: a,
    })
}

impl Pulled for Proposals {
    type Answer = InboxSkeleton;
    type Step = Stepped;
    type Refused = String;

    fn since(&self) -> Since {
        Since::of(
            self.skeleton()
                .rows()
                .holding()
                .replica()
                .frontier()
                .digest(),
        )
    }

    fn heads(&self) -> BTreeSet<Hash> {
        self.skeleton().rows().holding().replica().read().heads()
    }

    fn generation(&self) -> u64 {
        let rows = self.skeleton().rows();
        rows.landed().generation().max(rows.pending().generation())
    }

    fn behind(&self, heads: &BTreeSet<Hash>) -> bool {
        self.skeleton()
            .rows()
            .holding()
            .replica()
            .read()
            .behind(heads)
    }

    fn overtaken(&self, epoch: u64) -> bool {
        self.skeleton().rows().overtaken(epoch)
    }

    fn went_back(&self, epoch: u64) -> bool {
        self.skeleton().rows().went_back(epoch)
    }

    fn closed(&self) -> bool {
        self.skeleton().rows().closed(Lands::Whole)
    }

    fn piece(&mut self, answer: InboxSkeleton, fetched_at: u64) -> Result<Stepped, String> {
        let delta = self
            .replica
            .skeleton
            .piece(Answer::from(answer), fetched_at)
            .map_err(|e| e.to_string())?;
        Ok(Stepped {
            frame: skeletal::frame(&delta).map_err(|e| e.to_string()),
            moved: said_of(false).to_owned(),
        })
    }

    fn land(&mut self) -> Stepped {
        self.stepped(Skeleton::land)
    }

    fn start_over(&mut self) -> Stepped {
        self.stepped(Skeleton::start_over)
    }
}

impl Proposals {
    fn stepped(
        &mut self,
        f: impl FnOnce(&mut Skeleton<InboxHeader>) -> SkeletonDelta<InboxHeader>,
    ) -> Stepped {
        let delta = self.moved(|r| f(&mut r.skeleton));
        Stepped {
            frame: skeletal::frame(&delta).map_err(|e| e.to_string()),
            moved: self.said().to_owned(),
        }
    }
}

/// `"This"`, `"Other"` or `"None"`: whether `bytes`, a snapshot or a frame of the inbox, are of the
/// form this build reads, of an earlier build's, or too short to name one.
#[wasm_bindgen]
#[must_use]
pub fn inbox_form(bytes: &[u8]) -> String {
    form_of(<Skeleton<InboxHeader> as snapshot::Held>::FORM, bytes).to_owned()
}
