//! `desk::Desk` as the host's `Circuit` reads it: what it takes and gives is the same in JSON, and JSON that is not fails.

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

    pub fn kept(&self) -> Result<String, JsError> {
        Ok(self.0.kept()?)
    }

    pub fn arrives(
        &mut self,
        address: &str,
        before: Option<String>,
        front: &str,
    ) -> Result<String, JsError> {
        Ok(self.0.arrives(address, before.as_deref(), read(front)?))
    }

    pub fn room(&mut self, w: u32, h: u32, stands: &str) -> Result<(), JsError> {
        self.0.room(Size { w: Px(w), h: Px(h) }, read(stands)?);
        Ok(())
    }

    pub fn pressed(&mut self, press: &str) -> Result<String, JsError> {
        written(&self.0.pressed(&read(press)?))
    }

    pub fn followed(&self, from: &str, link: &str) -> Result<String, JsError> {
        written(&self.0.followed(from, link))
    }

    pub fn touched(&mut self, touch: &str) -> Result<String, JsError> {
        written(&self.0.touched(&read(touch)?))
    }

    pub fn drawing(&self) -> Result<String, JsError> {
        written(&self.0.drawing())
    }

    pub fn asked(&self, address: &str) -> Result<String, JsError> {
        written(&self.0.asked(address))
    }

    pub fn beside(&self) -> Result<String, JsError> {
        written(&self.0.beside())
    }

    pub fn knows(&mut self, index: &str) -> Result<(), JsError> {
        self.0.knows(read(index)?);
        Ok(())
    }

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
