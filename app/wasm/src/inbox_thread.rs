//! The Inbox as the tab's worker keeps it: the program that `thread.ts` drives, and the readings that the worker makes
//! of what it holds.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::Dag;
use prodrome_data::event::Hash;
use prosopon::kept::{Device, Given, Thing};
use prosopon_store::keeper::Keeper;
use prosopon_store::proof::Signed;
use prosopon_store::server::{Gives, SERVER, Server};
use prosopon_store::shelf::Shelf;
use serde::Serialize;
use suzatary_inbox::secretary::inbox::Fold;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary};
use suzatary_taps::Taps;
use suzatary_taps::opening;
use ts_rs::TS;
use viewtree::asks::Handle;
use viewtree::host::Host;
use viewtree::replica::{End, Store};
use viewtree::state::{Holder, ObjectKey, Said, Standing};
use wasm_bindgen::prelude::*;

use crate::left_out::{LeftObject, Tips};
use crate::{json, refused};

/// Where a tap of this device stands while it is not over.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum TapStanding {
    /// Undo can still take it back.
    Kept,
    Sending,
    /// The box holds it and has not said what came of it.
    Taken,
    Refused {
        why: String,
    },
}

#[derive(Debug, Serialize, TS)]
pub(crate) struct OwnTap {
    name: String,
    standing: TapStanding,
}

#[wasm_bindgen]
pub struct InboxThread {
    host: Host<Keeper<Taps>>,
    /// The last objects of what [`Self::folded`] is made of.
    tips: BTreeSet<Hash>,
    folded: OnceCell<Fold>,
    /// Where this device's taps stood at [`Self::version`].
    stood: Vec<(ObjectKey, Standing)>,
    version: u32,
}

#[wasm_bindgen]
impl InboxThread {
    #[wasm_bindgen(constructor)]
    pub fn new(flags: &str) -> Result<Self, JsError> {
        // A thread draws nothing, so nobody reads its first frame.
        let (host, _) = Host::start(flags).map_err(refused)?;
        let mut thread = Self {
            host,
            tips: BTreeSet::new(),
            folded: OnceCell::new(),
            stood: Vec::new(),
            version: 0,
        };
        thread.moved()?;
        Ok(thread)
    }

    pub fn input(&mut self, input: &str) -> Result<Option<Vec<u8>>, JsError> {
        let patches = self.host.input(input).map_err(refused)?;
        self.moved()?;
        Ok(patches)
    }

    pub fn reply(&mut self, reply: &str, text: Vec<u8>) -> Result<Option<Vec<u8>>, JsError> {
        let patches = self.host.reply(reply, text).map_err(refused)?;
        self.moved()?;
        Ok(patches)
    }

    pub fn effects(&mut self) -> Result<String, JsError> {
        self.host.effects().map_err(refused)
    }

    pub fn subs(&mut self) -> Result<String, JsError> {
        self.host.subs().map_err(refused)
    }

    pub fn asked(&self, handle: u32) -> Option<String> {
        self.host.asked(Handle(handle)).map(str::to_owned)
    }

    /// Counts the changes of what a reading reads.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Each tap of this device that is not over, as `OwnTap`s. A refusal is over once its card takes no tap or holds
    /// another.
    pub fn taps(&self) -> Result<String, JsError> {
        let fold = self.fold()?;
        let store = self.store()?;
        let mut taps = Vec::new();
        for own in store.own().map_err(refused)? {
            let Some(card) = fold.get(&own.event.proposal) else {
                continue;
            };
            let standing = match own.standing.others.get(SERVER) {
                Some(Said::Waits) => TapStanding::Kept,
                Some(Said::NotYet) | None => TapStanding::Sending,
                Some(Said::Has)
                    if card
                        .taps
                        .iter()
                        .any(|tap| tap.name.to_string() == own.key.0) =>
                {
                    TapStanding::Taken
                }
                Some(Said::Refused { words })
                    if card.reading.performs() && card.taps.is_empty() =>
                {
                    TapStanding::Refused { why: words.clone() }
                }
                Some(Said::Has | Said::Refused { .. }) => continue,
            };
            taps.push(OwnTap {
                name: own.key.0,
                standing,
            });
        }
        json(&taps)
    }

    /// In how many milliseconds the next tap's time for Undo is over, at `now` in milliseconds of the epoch. One
    /// that is over already is for [`Self::lapsed`].
    pub fn next_lapse(&self, now: f64) -> Result<Option<u32>, JsError> {
        let left = left(self.store()?, instant(now)).map_err(refused)?;
        Ok(left.into_values().filter(|left| *left > 0).min())
    }

    /// What the device does about the taps whose time for Undo is over at `now`, as the library's `Replace`s. A page
    /// that is left takes its timers with it, so what it held goes out from here.
    pub fn lapsed(&self, now: f64) -> Result<String, JsError> {
        json(&lapsed(self.store()?, instant(now)).map_err(refused)?)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a clock's milliseconds since 1970, below 2^53"
)]
pub(crate) fn instant(now: f64) -> u64 {
    now.round() as u64
}

pub(crate) type Held = Shelf<Taps, Signed, Server>;

/// How long each write that waits still does. A clock that was set back makes no wait longer than it was.
fn left(store: &Held, now: u64) -> Result<BTreeMap<ObjectKey, u32>, String> {
    let own = store.own()?;
    let left = store.waits().into_iter().filter_map(|(mark, wait)| {
        let held = own.iter().filter(|own| own.wait.as_ref() == Some(&mark));
        let since = held.map(|own| own.at).max()?;
        let left = (since + u64::from(wait.ms)).saturating_sub(now);
        Some((mark, u32::try_from(left).unwrap_or(wait.ms).min(wait.ms)))
    });
    Ok(left.collect())
}

fn lapsed(store: &Held, now: u64) -> Result<Vec<Given>, String> {
    let mut over = left(store, now)?;
    over.retain(|_, left| *left == 0);
    if over.is_empty() {
        return Ok(Vec::new());
    }
    // The device's word of what is replaced ends the wait here and on each page, so this store stays as it is.
    let mut ended = store.clone();
    for mark in over.keys() {
        ended.end(mark, End::Out)?;
    }
    Ok(match ended.letters()?.remove(&Holder::Device) {
        Some(Gives::Device(given)) => given
            .into_iter()
            .filter(|given| matches!(given, Given::Replace { .. }))
            .collect(),
        Some(Gives::Server(_)) | None => Vec::new(),
    })
}

impl InboxThread {
    pub(crate) fn store(&self) -> Result<&Held, JsError> {
        self.host.model().store().map_err(refused)
    }

    pub(crate) fn fold(&self) -> Result<&Fold, JsError> {
        if let Some(fold) = self.folded.get() {
            return Ok(fold);
        }
        let store = self.store()?;
        let nodes = store
            .read()
            .dag()
            .nodes()
            .map_err(|e| refused(e.to_string()))?;
        Ok(self.folded.get_or_init(|| Fold::of(&nodes)))
    }

    /// An answer of the box that brings nothing leaves the fold as it is. One that only says where a tap stands moves
    /// the version alone.
    fn moved(&mut self) -> Result<(), JsError> {
        let store = self.store()?;
        let tips = store.read().dag().tips();
        let own = store.own().map_err(refused)?.into_iter();
        let stood = own.map(|own| (own.key, own.standing)).collect();
        if tips == self.tips && stood == self.stood {
            return Ok(());
        }
        if tips != self.tips {
            self.tips = tips;
            self.folded = OnceCell::new();
        }
        self.stood = stood;
        self.version += 1;
        Ok(())
    }
}

fn device(text: &str) -> Result<Device, JsError> {
    prodrome_json::from_str(text).map_err(|e| refused(format!("device: {e}")))
}

/// What this device opens the Inbox with when it is not to ask the box, as [`opening::kept`] says.
#[wasm_bindgen]
pub fn inbox_kept(kept: &str) -> Result<Option<String>, JsError> {
    opening::kept(&device(kept)?).as_ref().map(json).transpose()
}

/// What the device keeps for the Inbox and this build leaves out, as `Tips`: the shelf drops it without a word.
#[wasm_bindgen]
pub fn inbox_left(kept: &str) -> Result<String, JsError> {
    let kept = device(kept)?;
    let texts = kept.things().iter().map(Thing::bytes);
    // Beside the objects it keeps the shelf's own notes. A print begins with the name of a constructor, a note does not.
    let prints = texts.filter(|text| !text.first().is_some_and(u8::is_ascii_lowercase));
    let dag = Dag::<InboxEvent>::from_texts(&InboxVocabulary, prints.map(<[u8]>::to_vec));
    json(&Tips {
        excluded: dag.excluded().iter().map(LeftObject::from).collect(),
    })
}
