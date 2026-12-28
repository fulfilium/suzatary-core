//! The snapshots that the box made for its pages of the Inbox (`suzatary_server::serve::letters`), one print a line. A
//! lost file costs one new snapshot, which every page then holds beside the old one.

use std::path::PathBuf;

use crate::docs::{DocCodec, Docs};

#[must_use]
pub fn open(path: PathBuf) -> Docs<(), Vec<String>> {
    Docs::new("covers", move |&()| path.clone(), &CODEC)
}

const CODEC: DocCodec<(), Vec<String>> = DocCodec {
    print: |_, prints| {
        Ok(prints
            .iter()
            .map(|print| format!("{print}\n"))
            .collect::<String>()
            .into_bytes())
    },
    parse: |_, bytes| {
        let text = String::from_utf8(bytes).map_err(|failed| failed.to_string())?;
        Ok(Some(text.lines().map(str::to_owned).collect()))
    },
};
