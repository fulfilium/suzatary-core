//! The lines' rows as the tab's worker drives them, each move answering the delta the worker
//! appends to the device's log (a `Uint8Array`) and the conversations it moved. The worker keeps
//! no state of the rows: every question is asked of the core. A husk stands for its line's print,
//! which the worker deletes from the device in every transaction that compacts the log.
//!
//! `moved` is JSON: `"All"`, or `[<conversation>, …]`.

use std::collections::BTreeSet;

use prodrome_data::event::Hash;
use suzatary_base::conversation_id::ConversationId;
use suzatary_lines::secretary::held_replica::{Moved, Took};
use suzatary_lines::secretary::line_form;
use suzatary_lines::secretary::line_form::{LineFrame, LineReplica};
use suzatary_lines::secretary::outlines::Parsed;
use suzatary_lines::wire::lines::SkeletonPayload;
use suzatary_memory::secretary::key_ring::KeyRing;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_store::replica::frontier::Frontier;
use suzatary_store::replica::row::Row;
use suzatary_store::snapshot;
use wasm_bindgen::prelude::*;

use suzatary_lines::wire::lines::Heads;
use suzatary_store::replica::pull::{Settles, Shape};
use suzatary_store::replica::pulled::{Piece, Pulled, Since};
use suzatary_store::replica::pulling::Lands;

use crate::pulls::{Puller, Stepped};
use crate::secretary::Lines;

/// The lines land each piece as it comes, after their purge of erased keys.
pub(crate) const SHAPE: Shape = Shape {
    lands: Lands::ByPiece,
    settles: Settles::Around,
};
use crate::{json, refused};

/// One move of the rows: its frame and what it moved. Free it once read.
#[wasm_bindgen]
pub struct Step {
    delta: Vec<u8>,
    moved: String,
}

impl Step {
    pub(crate) fn of(delta: Vec<u8>, moved: String) -> Self {
        Step { delta, moved }
    }
}

#[wasm_bindgen]
impl Step {
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn delta(&self) -> Vec<u8> {
        self.delta.clone()
    }

    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn moved(&self) -> String {
        self.moved.clone()
    }
}

#[wasm_bindgen]
impl Lines {
    /// The pull's effects for the event `kind` with `arg` (`pulls`), the box's skeleton in `text`.
    pub fn pull(&mut self, kind: &str, arg: &str, text: &str, at: f64) -> Result<String, JsError> {
        let mut puller = std::mem::replace(&mut self.1, Puller::new(SHAPE));
        let stepped = crate::pulls::step(&mut puller, self, (kind, arg, text), at, answer_of);
        self.1 = puller;
        stepped
    }

    /// The frame the last pull's effect names by `index`.
    pub fn frame(&self, index: usize) -> Result<Vec<u8>, JsError> {
        self.1.frame(index)
    }

    /// Whether a reading has asked for the lines.
    #[must_use]
    pub fn wanted(&self) -> bool {
        self.1.pull().wanted()
    }

    /// Whether a pull has ended whole since the lines last started over: until then the skeleton
    /// may not name every conversation.
    #[must_use]
    pub fn ever_whole(&self) -> bool {
        self.1.pull().ever_whole()
    }

    /// The frontier a pull names as `since`; `""` for none.
    #[must_use]
    pub fn since(&self) -> String {
        self.0
            .rows()
            .holding()
            .replica()
            .frontier()
            .digest()
            .map_or_else(String::new, |d| d.as_str().to_owned())
    }

    /// `[<name>, …]`, sorted: the heads of what is held, landed and not.
    pub fn heads(&self) -> Result<String, JsError> {
        let heads = self.0.rows().holding().replica().read().heads();
        json(&heads.iter().map(Hash::as_str).collect::<Vec<_>>())
    }

    /// Whether the landed row has heard the box: a reading of it is a reading of what the box
    /// served, not of nothing yet.
    #[must_use]
    pub fn heard(&self) -> bool {
        self.0.rows().landed().replica().spoken().is_some()
    }

    /// Whether the landed row holds all it says it holds: a log that lost its early frames does not,
    /// and is taken again.
    #[must_use]
    pub fn closed(&self) -> bool {
        self.0
            .rows()
            .closed(suzatary_store::replica::pulling::Lands::ByPiece)
    }

    /// Whether the box's heads `heads` (`[<name>, …]`) name a node what is held does not read.
    pub fn behind(&self, heads: &str) -> Result<bool, JsError> {
        let heads = hashes(heads, "heads")?;
        Ok(self.0.rows().holding().replica().read().behind(&heads))
    }

    /// The skeleton's answer (`SkeletonPayload` JSON) kept as a piece, holding the keys `keys`
    /// (`{<name>: <hex>}`; the answer's own are not read), heard at `fetched_at` (ms since the Unix
    /// epoch). It moves no reading.
    pub fn piece(&mut self, answer: &str, keys: &str, fetched_at: f64) -> Result<Vec<u8>, JsError> {
        let answer: SkeletonPayload =
            serde_json::from_str(answer).map_err(|e| refused(format!("answer: {e}")))?;
        let keys: std::collections::BTreeMap<KeyName, String> =
            serde_json::from_str(keys).map_err(|e| refused(format!("keys: {e}")))?;
        let delta = self
            .0
            .piece(answer, KeyRing::of(&keys), whole(fetched_at, "fetched_at")?)
            .map_err(|e| refused(e.to_string()))?;
        line_form::frame(&LineFrame {
            delta,
            husked: Vec::new(),
        })
        .map_err(|e| refused(e.to_string()))
    }

    pub fn land(&mut self) -> Result<Step, JsError> {
        step(&self.0.land())
    }

    /// Every row reset, in the generation after both: what a later epoch of the box starts
    /// again from.
    pub fn start_over(&mut self) -> Result<Step, JsError> {
        step(&self.0.start_over())
    }

    /// The keys `gone` (`[<name>, …]`) let go from every row, and every line each key of whose
    /// words is then gone husked: a purge's.
    pub fn forget(&mut self, gone: &str) -> Result<Step, JsError> {
        let gone: BTreeSet<KeyName> =
            serde_json::from_str(gone).map_err(|e| refused(format!("gone: {e}")))?;
        step(&self.0.forget(gone))
    }

    /// `[{hash, husk}]`: the husks the box answered in place of prints, each kept where it is the
    /// line its node says and no key held opens a word of it.
    pub fn take_husks(&mut self, given: &str) -> Result<Step, JsError> {
        #[derive(serde::Deserialize)]
        struct Given {
            hash: String,
            husk: String,
        }
        let given: Vec<Given> =
            serde_json::from_str(given).map_err(|e| refused(format!("husks: {e}")))?;
        let given = given
            .into_iter()
            .map(|g| {
                Hash::new(g.hash.clone())
                    .map(|name| (name, g.husk))
                    .map_err(|_| refused(format!("husks: {} is no name", g.hash)))
            })
            .collect::<Result<_, _>>()?;
        step(
            &self
                .0
                .take_husks(given)
                .map_err(|e| refused(e.to_string()))?,
        )
    }

    /// Whether a line the rows read is held with words each key of which is gone: one a purge
    /// husks, though no key is owed, as on a device that took a line after its keys were erased.
    #[must_use]
    pub fn husking(&self) -> bool {
        !self.0.bare().is_empty()
    }

    /// `[<name>, …]`: every line held as its husk, whose print the device deletes.
    pub fn husks(&self) -> Result<String, JsError> {
        json(
            &self
                .0
                .kept()
                .husks
                .keys()
                .map(Hash::as_str)
                .collect::<Vec<_>>(),
        )
    }

    /// A frame another tab appended taken: `moved`. Refused, holding what it held, for a frame
    /// of another form or one that does not read ([`lines_form`] says which).
    pub fn apply(&mut self, frame: &[u8]) -> Result<String, JsError> {
        let frame = line_form::unframe(frame).map_err(|e| refused(e.to_string()))?;
        moved(&self.0.apply(&frame))
    }

    /// The rows and the husks, whole, in the core's form: what the device keeps, and the log after
    /// it emptied.
    pub fn snapshot(&self) -> Result<Vec<u8>, JsError> {
        snapshot::snapshot(self.0.kept()).map_err(|e| refused(e.to_string()))
    }

    /// The replica replaced by the snapshot `bytes` (none for the empty one) and then each frame of
    /// `frames` taken in order: `moved`. `frames` is the log's frames one after another, each after
    /// its length as four little-endian bytes. Refused, holding what it held, for a snapshot or a
    /// frame of another form or one that does not read.
    pub fn load(&mut self, bytes: Option<Vec<u8>>, frames: &[u8]) -> Result<String, JsError> {
        let mut kept: LineReplica = match bytes {
            None => LineReplica::default(),
            Some(bytes) => snapshot::from_snapshot(&bytes).map_err(|e| refused(e.to_string()))?,
        };
        for frame in snapshot::frames(frames).map_err(|e| refused(e.to_string()))? {
            kept.apply(&line_form::unframe(frame).map_err(|e| refused(e.to_string()))?);
        }
        moved(&self.0.load(kept))
    }

    /// `{landed, pending, holding, landings}`, each row
    /// `{generation, epoch, box, frontier, nodes, heads, keys}`: `box` the word read
    /// (`{epoch, heads, geneses, fetchedAt}`) or `null`, `frontier` `{digest, count, era}` or
    /// `null`, `nodes` the names read and `keys` the names of the keys held, sorted.
    pub fn rows(&self) -> Result<String, JsError> {
        let rows = self.0.rows();
        json(&serde_json::json!({
            "landed": row(rows.landed()),
            "pending": row(rows.pending()),
            "holding": row(&rows.holding()),
            "landings": rows.landings(),
        }))
    }
}

fn answer_of(text: &str) -> Result<Piece<SkeletonPayload>, String> {
    let a: SkeletonPayload = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let heads = match &a.heads {
        // The heads the asker names: no move of the box's to compare a refusal against.
        Heads::Held => BTreeSet::new(),
        Heads::These { heads } => heads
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

impl Pulled for Lines {
    type Answer = SkeletonPayload;
    type Step = Stepped;
    type Refused = String;

    fn since(&self) -> Since {
        Since::of(self.0.rows().holding().replica().frontier().digest())
    }

    fn heads(&self) -> std::collections::BTreeSet<Hash> {
        self.0.rows().holding().replica().read().heads()
    }

    fn generation(&self) -> u64 {
        let rows = self.0.rows();
        rows.landed().generation().max(rows.pending().generation())
    }

    fn behind(&self, heads: &BTreeSet<Hash>) -> bool {
        self.0.rows().holding().replica().read().behind(heads)
    }

    fn overtaken(&self, epoch: u64) -> bool {
        self.0.rows().overtaken(epoch)
    }

    fn went_back(&self, epoch: u64) -> bool {
        self.0.rows().went_back(epoch)
    }

    fn closed(&self) -> bool {
        self.0
            .rows()
            .closed(suzatary_store::replica::pulling::Lands::ByPiece)
    }

    /// The answer's own keys are the piece's.
    fn piece(&mut self, answer: SkeletonPayload, fetched_at: u64) -> Result<Stepped, String> {
        let keys: std::collections::BTreeMap<KeyName, String> = answer
            .keys
            .iter()
            .map(|(k, v)| {
                serde_json::from_value(serde_json::Value::String(k.clone()))
                    .map(|k| (k, v.clone()))
                    .map_err(|e| e.to_string())
            })
            .collect::<Result<_, _>>()?;
        let delta = self
            .0
            .piece(answer, KeyRing::of(&keys), fetched_at)
            .map_err(|e| e.to_string())?;
        Ok(Stepped {
            frame: line_form::frame(&LineFrame {
                delta,
                husked: Vec::new(),
            })
            .map_err(|e| e.to_string()),
            moved: "[]".to_owned(),
        })
    }

    fn land(&mut self) -> Stepped {
        moved_step(&self.0.land())
    }

    fn start_over(&mut self) -> Stepped {
        moved_step(&self.0.start_over())
    }
}

/// A move's frame, and what it moved; were the conversations' names not to print, it moved all.
fn moved_step(took: &Took) -> Stepped {
    Stepped {
        frame: line_form::frame(&took.frame).map_err(|e| e.to_string()),
        moved: moved(&took.moved).unwrap_or_else(|_| "\"All\"".to_owned()),
    }
}

fn row(row: &Row<Parsed, KeyRing>) -> serde_json::Value {
    let replica = row.replica();
    let reading = replica.read();
    serde_json::json!({
        "generation": replica.generation(),
        "epoch": replica.epoch(),
        "box": reading.word().map(|w| serde_json::json!({
            "epoch": w.epoch,
            "heads": names(&w.heads),
            "geneses": names(&w.geneses),
            "fetchedAt": w.fetched_at,
        })),
        "frontier": match replica.frontier() {
            Frontier::Nothing => serde_json::Value::Null,
            Frontier::Named { era, count, digest } => serde_json::json!({
                "digest": digest.as_str(),
                "count": count,
                "era": era,
            }),
        },
        "nodes": reading.nodes().map(|n| n.name().as_str()).collect::<Vec<_>>(),
        "heads": names(&reading.heads()),
        "keys": row.keys().iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(),
    })
}

fn names(set: &BTreeSet<Hash>) -> Vec<&str> {
    set.iter().map(Hash::as_str).collect()
}

fn step(took: &Took) -> Result<Step, JsError> {
    Ok(Step {
        delta: line_form::frame(&took.frame).map_err(|e| refused(e.to_string()))?,
        moved: moved(&took.moved)?,
    })
}

fn moved(moved: &Moved) -> Result<String, JsError> {
    match moved {
        Moved::All => json(&"All"),
        Moved::These(ids) => json(&ids.iter().map(ConversationId::as_str).collect::<Vec<_>>()),
    }
}

pub(crate) fn hash_list(text: &str, what: &str) -> Result<Vec<Hash>, JsError> {
    let names: Vec<String> =
        serde_json::from_str(text).map_err(|e| refused(format!("{what}: {e}")))?;
    names
        .into_iter()
        .map(|name| Hash::new(name).map_err(|e| refused(format!("{what}: {e}"))))
        .collect()
}

pub(crate) fn hashes(text: &str, what: &str) -> Result<BTreeSet<Hash>, JsError> {
    Ok(hash_list(text, what)?.into_iter().collect())
}

/// The largest whole number a JavaScript number holds exactly.
const SAFE: f64 = 9_007_199_254_740_991.0;

/// A JavaScript number that is a whole number from 0 to 2^53 - 1, as one.
pub(crate) fn whole(n: f64, what: &str) -> Result<u64, JsError> {
    if n.is_finite() && n.fract() == 0.0 && (0.0..=SAFE).contains(&n) {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole number from 0 to 2^53 - 1, checked above"
        )]
        Ok(n as u64)
    } else {
        Err(refused(format!(
            "{what}: {n} is no whole number of 0 or more"
        )))
    }
}

/// `"This"`, `"Other"` or `"None"`: whether `bytes`, a snapshot or a frame of the lines, are of the
/// form this build reads, of an earlier build's, or too short to name one.
#[wasm_bindgen]
#[must_use]
pub fn lines_form(bytes: &[u8]) -> String {
    crate::object_rows::form_of(<LineReplica as snapshot::Held>::FORM, bytes).to_owned()
}
