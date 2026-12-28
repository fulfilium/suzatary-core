//! The Inbox as the tab's worker keeps it: the program that `thread.ts` drives, and the readings that the worker makes
//! of what it holds.

use std::cell::OnceCell;
use std::collections::BTreeSet;

use prodrome_data::event::Hash;
use prosopon::kept::Device;
use prosopon_store::keeper::Keeper;
use prosopon_store::server::SERVER;
use serde::Serialize;
use suzatary_inbox::secretary::inbox::Fold;
use suzatary_taps::Taps;
use suzatary_taps::opening;
use ts_rs::TS;
use viewtree::asks::Handle;
use viewtree::host::Host;
use viewtree::replica::Store;
use viewtree::state::{ObjectKey, Said, Standing};
use wasm_bindgen::prelude::*;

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
        let store = self.host.model().store().map_err(refused)?;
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
}

impl InboxThread {
    pub(crate) fn fold(&self) -> Result<&Fold, JsError> {
        if let Some(fold) = self.folded.get() {
            return Ok(fold);
        }
        let store = self.host.model().store().map_err(refused)?;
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
        let store = self.host.model().store().map_err(refused)?;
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

/// What this device opens the Inbox with when it is not to ask the box, as [`opening::kept`] says.
#[wasm_bindgen]
pub fn inbox_kept(device: &str) -> Result<Option<String>, JsError> {
    let device: Device =
        prodrome_json::from_str(device).map_err(|e| refused(format!("device: {e}")))?;
    opening::kept(&device).as_ref().map(json).transpose()
}
