//! The desk, as the host's `Circuit` reads it. What is JSON is JSON of the types of `tileshost.ts` and `boundary.ts`.

use serde::Serialize;
use serde::de::DeserializeOwned;
use tiles::{Px, Size};
use wasm_bindgen::prelude::*;

use crate::desk;

#[wasm_bindgen]
pub struct Desk(desk::Desk);

#[wasm_bindgen]
impl Desk {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(kept: Option<String>) -> Desk {
        Desk(desk::Desk::new(kept.as_deref()))
    }

    /// What the device keeps, as `new` takes it.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn kept(&self) -> Result<String, JsError> {
        Ok(self.0.kept()?)
    }

    /// A `Front` in, and the address the entry takes out.
    ///
    /// # Errors
    /// Where `front` is no `Front`.
    pub fn arrives(
        &mut self,
        address: &str,
        before: Option<String>,
        front: &str,
    ) -> Result<String, JsError> {
        Ok(self.0.arrives(address, before.as_deref(), read(front)?))
    }

    /// `stands` is a `HomeStands`.
    ///
    /// # Errors
    /// Where it is none.
    pub fn room(&mut self, w: u32, h: u32, stands: &str) -> Result<(), JsError> {
        self.0.room(Size { w: Px(w), h: Px(h) }, read(stands)?);
        Ok(())
    }

    /// A `Press` in, a `Step | null` out.
    ///
    /// # Errors
    /// Where `press` is no `Press`.
    pub fn pressed(&mut self, press: &str) -> Result<String, JsError> {
        written(&self.0.pressed(&read(press)?))
    }

    /// A `Followed` out: the link `link` of the page `from`.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn followed(&self, from: &str, link: &str) -> Result<String, JsError> {
        written(&self.0.followed(from, link))
    }

    /// A `Touch` in, an `Answer` out.
    ///
    /// # Errors
    /// Where `touch` is no `Touch`.
    pub fn touched(&mut self, touch: &str) -> Result<String, JsError> {
        written(&self.0.touched(&read(touch)?))
    }

    /// The `Drawing<DeskLeaf>`.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn drawing(&self) -> Result<String, JsError> {
        written(&self.0.drawing())
    }

    /// The `DeskAsked` of the page at `address`.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn asked(&self, address: &str) -> Result<String, JsError> {
        written(&self.0.asked(address))
    }

    /// What the bar draws, as it reads it.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn beside(&self) -> Result<String, JsError> {
        written(&self.0.beside())
    }

    /// A `DeskIndex` in.
    ///
    /// # Errors
    /// Where `index` is none.
    pub fn knows(&mut self, index: &str) -> Result<(), JsError> {
        self.0.knows(read(index)?);
        Ok(())
    }

    /// The `DeskShown`.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn shown(&self) -> Result<String, JsError> {
        written(&self.0.shown())
    }
}

fn read<T: DeserializeOwned>(json: &str) -> Result<T, JsError> {
    Ok(serde_json::from_str(json)?)
}

fn written(value: &impl Serialize) -> Result<String, JsError> {
    Ok(serde_json::to_string(value)?)
}
