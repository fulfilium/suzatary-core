//! The browser's handle on the desk.

tileshost::door!(Desk = crate::desk::Desk);

#[wasm_bindgen::prelude::wasm_bindgen]
impl Desk {
    /// What stands around the windows: a `DeskShown`.
    pub fn shown(&mut self) -> Result<String, wasm_bindgen::JsError> {
        Ok(serde_json::to_string(&self.0.desk_mut().shown())?)
    }
}
