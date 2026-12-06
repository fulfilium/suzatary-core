//! The files the owner tapped Read on outside the allowed Drive folders, each as that tap read
//! it: its source, name, type, size and SHA-256. Box-local, and never told to a model, which
//! could test guesses of a number against the digest. A proposal that sends such a file records
//! it from here, so the tap that sends it is the one read past the fence.

use std::path::PathBuf;

use suzatary_held::attachment::AttachmentId;
use suzatary_held::held_value::HeldFile;
use suzatary_held::secretary::attached::Attached;

use crate::docs::{DocCodec, Docs};

/// The tapped files, in `tapped/` beside `kept` and so in its tier: one document each, readable
/// by this user alone.
#[must_use]
pub fn beside(kept: &crate::blobs::Blobs) -> Docs<HeldFile, Attached> {
    let dir = kept
        .path(&AttachmentId::of(b""))
        .parent()
        .map_or_else(|| PathBuf::from("tapped"), |dir| dir.join("tapped"));
    Docs::new(
        "tapped files",
        move |file: &HeldFile| {
            dir.join(format!(
                "{}.json",
                AttachmentId::of(file.print().as_bytes())
            ))
        },
        &RECORD,
    )
    .private()
}

/// A record as JSON, which must be of the file its name was made from.
const RECORD: DocCodec<HeldFile, Attached> = DocCodec {
    print: |_, record| serde_json::to_vec(record).map_err(|failed| failed.to_string()),
    parse: |file, bytes| {
        let record: Attached =
            serde_json::from_slice(&bytes).map_err(|failed| failed.to_string())?;
        Ok((record.source == file.source()).then_some(record))
    },
};
