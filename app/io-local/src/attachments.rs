//! The owner's uploads: one file per photo or PDF, named by its SHA-256, box-local and
//! git-ignored.

use std::path::PathBuf;

use suzatary_base::capability::Datetime;
use suzatary_base::drive_path::DriveFailure;
use suzatary_held::attachment::{Attachment, AttachmentError, AttachmentId};
use suzatary_held::enclosed::Enclosure;
use suzatary_held::file_read::{FileRead, Withheld};
use suzatary_held::held_value::HeldFile;
use suzatary_held::vault::{PrivateCopy, Vault};

use suzatary_held::upload::Upload;
use suzatary_store::store::{Doc, Gets, StoreError, WriteLock};

use crate::blobs::Blobs;
use crate::docs::{DocCodec, Docs};
use crate::pdftotext::Pdftotext;

#[derive(Debug, Clone)]
pub struct AttachmentStore {
    files: Blobs,
    notes: Docs<AttachmentId, Attachment>,
    /// The uploads a line has named since each was last uploaded.
    sent: Docs<AttachmentId, ()>,
    pdftotext: Pdftotext,
}

/// A file the rules let the box keep, and not kept yet.
#[derive(Debug)]
pub enum Accepted<'b> {
    Here {
        attachment: Attachment,
        bytes: &'b [u8],
    },
    /// The owner's Drive has it already; the note says where.
    Private { note: Attachment },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stored {
    Here {
        attachment: Attachment,
        bytes: Vec<u8>,
    },
    /// In the owner's Drive; the box holds only where.
    Private {
        attachment: Attachment,
        copy: PrivateCopy,
    },
}

impl Stored {
    #[must_use]
    pub fn attachment(&self) -> &Attachment {
        match self {
            Stored::Here { attachment, .. } | Stored::Private { attachment, .. } => attachment,
        }
    }
}

/// Where the store keeps an upload, read without reading its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Here,
    Private,
}

#[derive(Debug, thiserror::Error)]
pub enum UploadError {
    #[error(transparent)]
    Refused(#[from] AttachmentError),
    /// A PDF a model would not be handed as itself, so it is not kept either.
    #[error("this PDF is not sent to the secretary: {0}")]
    Withheld(Withheld),
    /// `pdftotext` could not read the PDF's text, which that rule needs.
    #[error("the PDF's text could not be read: {0}")]
    Unread(String),
    /// The owner's Drive did not keep a private file.
    #[error("your Drive did not keep it: {0}")]
    Drive(DriveFailure),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl AttachmentStore {
    #[must_use]
    pub fn new(root: PathBuf, pdftotext: Pdftotext) -> Self {
        let marks = root.clone();
        Self {
            files: Blobs::open(root.clone()),
            notes: Docs::new(
                "upload store",
                move |id: &AttachmentId| root.join(format!("{id}.private.json")),
                &NOTE,
            ),
            sent: Docs::new(
                "upload store",
                move |id: &AttachmentId| marks.join(format!("{id}.sent")),
                &MARK,
            ),
            pdftotext,
        }
    }

    /// Accept these bytes. A PDF is accepted only when [`FileRead::of`] would hand it to a model
    /// as itself.
    pub fn accept<'b>(&self, bytes: &'b [u8]) -> Result<Accepted<'b>, UploadError> {
        let attachment = Attachment::accept(bytes)?;
        if attachment.media_type == Enclosure::Pdf
            && let FileRead::Withheld { why, .. } = FileRead::of(
                &HeldFile::Upload {
                    id: attachment.id.clone(),
                },
                &attachment.called(),
                Enclosure::Pdf.as_str(),
                bytes.to_vec(),
                |pdf| self.pdftotext.read(pdf).map_err(UploadError::Unread),
            )?
        {
            return Err(UploadError::Withheld(why));
        }
        Ok(Accepted::Here { attachment, bytes })
    }

    /// Put a private file in the owner's Drive through `vault`, the box to hold only a note of
    /// where. A PDF's text is noted masked, which is all a model is ever given of it.
    pub fn accept_private(
        &self,
        bytes: &[u8],
        name: &str,
        vault: &dyn Vault,
    ) -> Result<Accepted<'static>, UploadError> {
        let attachment = Attachment::accept(bytes)?.named(name)?;
        let text = match attachment.media_type {
            Enclosure::Pdf => {
                match FileRead::of(
                    &HeldFile::Upload {
                        id: attachment.id.clone(),
                    },
                    &attachment.called(),
                    Enclosure::Pdf.as_str(),
                    bytes.to_vec(),
                    |pdf| self.pdftotext.read(pdf).map_err(UploadError::Unread),
                )? {
                    FileRead::File(readable) => readable.text().as_str().to_owned(),
                    FileRead::Text { text, .. } | FileRead::Withheld { text, .. } => {
                        text.into_string()
                    }
                    FileRead::Unsupported { .. } => String::new(),
                }
            }
            Enclosure::Image(_) => String::new(),
        };
        // The digest leads the name, so two files called the same are two files, and the
        // same file kept twice is the one Drive already holds.
        let called = attachment.called();
        let drive_name = format!(
            "{} {}",
            &attachment.id.as_str()[..8],
            called.replace('/', "-")
        );
        let path = vault.keep(&drive_name, bytes).map_err(UploadError::Drive)?;
        Ok(Accepted::Private {
            note: Attachment {
                private: Some(PrivateCopy {
                    path,
                    size: bytes.len() as u64,
                    text,
                }),
                ..attachment
            },
        })
    }

    /// Keep an accepted file, once, as one no line has named yet. An old mark goes before the file
    /// is written, so no sweep finds the new file with it; `_lines` is the hold on the lines, which
    /// every sweep takes.
    pub fn keep(
        &self,
        accepted: Accepted<'_>,
        _lines: &dyn WriteLock,
    ) -> Result<Attachment, StoreError> {
        match accepted {
            Accepted::Here { attachment, bytes } => {
                self.sent.remove(&attachment.id)?;
                self.files.put(bytes)?;
                Ok(attachment)
            }
            Accepted::Private { note } => {
                self.sent.remove(&note.id)?;
                self.notes.set(&note.id, &note)?;
                Ok(note)
            }
        }
    }

    pub fn is_sent(&self, id: &AttachmentId) -> Result<bool, StoreError> {
        Ok(self.sent.get(id)?.is_some())
    }

    /// Mark the file as named by a line.
    pub fn sent(&self, id: &AttachmentId) -> Result<(), StoreError> {
        self.sent.set(id, &())
    }

    /// When the file, or a private file's note, was last uploaded; `None` when neither is here.
    pub fn uploaded(&self, id: &AttachmentId) -> Result<Option<Datetime>, StoreError> {
        Ok(self.files.written(id)?.max(self.notes.written(id)?))
    }

    /// Remove the file, its note and its mark; a private file's copy in the owner's Drive stays.
    pub fn remove(&self, id: &AttachmentId) -> Result<(), StoreError> {
        self.files.remove(id)?;
        self.notes.remove(id)?;
        self.sent.remove(id)
    }

    /// The file, re-typed from its bytes, or a private file's note: a file swapped under the
    /// store is absent rather than served as something else.
    pub fn attachment(&self, id: &AttachmentId) -> Result<Option<Stored>, StoreError> {
        if let Some(kept) = self.notes.get(id)? {
            return Ok(kept.private.clone().map(|copy| Stored::Private {
                attachment: kept,
                copy,
            }));
        }
        let Some(bytes) = self.files.get(id)? else {
            return Ok(None);
        };
        let attachment = Attachment::accept(&bytes)
            .map_err(|failed| StoreError::unreadable("upload store", format!("{id}: {failed}")))?;
        Ok(Some(Stored::Here { attachment, bytes }))
    }

    pub fn place(&self, id: &AttachmentId) -> Result<Option<Place>, StoreError> {
        if self.notes.get(id)?.is_some() {
            return Ok(Some(Place::Private));
        }
        match self.files.size(id) {
            Ok(_) => Ok(Some(Place::Here)),
            Err(StoreError::Absent { .. }) => Ok(None),
            Err(
                failed @ (StoreError::Taken { .. }
                | StoreError::Refused { .. }
                | StoreError::Unreadable { .. }
                | StoreError::NotAppended { .. }
                | StoreError::Unwritable { .. }),
            ) => Err(failed),
        }
    }

    /// A PDF's text layer and form, read as the store read them when it kept the PDF.
    pub fn layer(&self, pdf: &[u8]) -> Result<suzatary_held::file_read::Layer, String> {
        self.pdftotext.read(pdf)
    }

    pub fn size(&self, id: &AttachmentId) -> Result<u64, StoreError> {
        self.files.size(id)
    }

    pub fn bytes(&self, id: &AttachmentId) -> Result<Vec<u8>, StoreError> {
        self.files.get(id)?.ok_or_else(|| StoreError::Absent {
            what: "upload",
            name: id.to_string(),
        })
    }
}

/// The uploads as the secretary reads them; only the owner's route keeps one.
impl Gets<AttachmentId, Upload> for AttachmentStore {
    fn get(&self, id: &AttachmentId) -> Result<Option<Upload>, StoreError> {
        Ok(self.attachment(id)?.map(|stored| match stored {
            Stored::Here { attachment, bytes } => Upload::Here {
                media: attachment.media_type,
                bytes,
            },
            Stored::Private { attachment, copy } => Upload::Private {
                media: attachment.media_type,
                name: attachment.name.unwrap_or_default(),
                copy,
            },
        }))
    }
}

/// A private file's note, whose id must be its own and which must name where it is kept.
const NOTE: DocCodec<AttachmentId, Attachment> = DocCodec {
    print: |_, kept| serde_json::to_vec(kept).map_err(|failed| failed.to_string()),
    parse: |id, bytes| {
        let kept: Attachment =
            serde_json::from_slice(&bytes).map_err(|failed| failed.to_string())?;
        Ok((&kept.id == id && kept.private.is_some()).then_some(kept))
    },
};

/// The file's name is all the mark says.
const MARK: DocCodec<AttachmentId, ()> = DocCodec {
    print: |_, ()| Ok(Vec::new()),
    parse: |_, _| Ok(Some(())),
};

#[cfg(test)]
pub(crate) mod tests {
    use suzatary_testkit::world::vault::FakeVault;

    use super::*;

    /// The hold on the lines, taken by nothing: no sweep runs beside these tests.
    pub(crate) struct Alone;

    impl WriteLock for Alone {}

    impl AttachmentStore {
        pub(crate) fn put(&self, bytes: &[u8]) -> Result<Attachment, UploadError> {
            Ok(self.keep(self.accept(bytes)?, &Alone)?)
        }
    }

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];

    #[test]
    fn a_photo_is_stored_once_and_read_back_by_its_name() {
        let dir = suzatary_testkit::scratch("attachments");
        let store = AttachmentStore::new(dir.path().join("attachments"), Pdftotext::new("."));
        let first = store.put(PNG).expect("stored");
        let again = store.put(PNG).expect("stored again");
        assert_eq!(first, again);
        assert_eq!(store.bytes(&first.id).expect("read back"), PNG);
        let files = std::fs::read_dir(dir.path().join("attachments"))
            .expect("the store exists")
            .count();
        assert_eq!(files, 1, "no temporaries left behind");
    }

    #[test]
    fn a_file_is_marked_when_its_message_is_taken_until_it_is_picked_again() {
        let dir = suzatary_testkit::scratch("attachments");
        let store = AttachmentStore::new(dir.path().to_path_buf(), Pdftotext::new("."));
        let id = store.put(PNG).expect("stored").id;
        assert!(!store.is_sent(&id).expect("read"));
        store.sent(&id).expect("sent");
        assert!(store.is_sent(&id).expect("read"));
        store.put(PNG).expect("picked again");
        assert!(!store.is_sent(&id).expect("read"));
    }

    #[test]
    fn a_refused_or_missing_photo_is_named_not_guessed() {
        let dir = suzatary_testkit::scratch("attachments");
        let store = AttachmentStore::new(
            dir.path().to_path_buf(),
            crate::pdftotext::Pdftotext::new("."),
        );
        assert!(matches!(
            store.put(b"<svg/>"),
            Err(UploadError::Refused(AttachmentError::Unreadable))
        ));
        let absent = AttachmentId::of(b"never stored");
        assert!(matches!(
            store.bytes(&absent),
            Err(StoreError::Absent { .. })
        ));
    }

    /// The attack: a filled W-9 whose SSN sits in a form field with no appearance stream, which
    /// `pdftotext` never prints, so its text names no number (a field drawn by its appearance
    /// stream is printed, and the text check finds it). The PDF is withheld for its form, never
    /// kept as a file a model is handed whole.
    #[test]
    fn a_pdf_holding_a_filled_form_is_withheld() {
        if !suzatary_io_access::tool::on_path("pdftotext")
            || !suzatary_io_access::tool::on_path("pdfinfo")
        {
            eprintln!("skipping: pdftotext or pdfinfo is not on PATH");
            return;
        }
        let dir = suzatary_testkit::scratch("attachments");
        let store = AttachmentStore::new(
            dir.path().to_path_buf(),
            crate::pdftotext::Pdftotext::new("."),
        );
        let w9 = suzatary_testkit::pdf::filled_form_pdf("Form W-9", "123-45-6789");
        let layer = store.layer(&w9).expect("poppler reads it");
        assert!(
            !layer.text().contains("6789"),
            "the value is in no text layer"
        );
        assert!(matches!(
            store.put(&w9),
            Err(UploadError::Withheld(Withheld::Form))
        ));
    }

    #[test]
    fn a_pdf_is_kept_unless_a_model_would_not_be_handed_it() {
        if !suzatary_io_access::tool::on_path("pdftotext") {
            eprintln!("skipping: pdftotext is not on PATH");
            return;
        }
        let dir = suzatary_testkit::scratch("attachments");
        let store = AttachmentStore::new(
            dir.path().to_path_buf(),
            crate::pdftotext::Pdftotext::new("."),
        );
        let plain = suzatary_testkit::pdf::minimal_pdf("Lease for unit 4");
        let kept = store.put(&plain).expect("an ordinary PDF");
        assert_eq!(kept.media_type, Enclosure::Pdf);
        let naming = suzatary_testkit::pdf::minimal_pdf("SSN 123-45-6789");
        assert!(matches!(
            store.put(&naming),
            Err(UploadError::Withheld(Withheld::HeldNumber))
        ));
        assert!(matches!(
            store.bytes(&AttachmentId::of(&naming)),
            Err(StoreError::Absent { .. })
        ));
    }

    /// A private file leaves only a note on the box: where it is, and its text masked.
    #[test]
    fn a_private_file_goes_to_the_vault_and_the_box_keeps_only_where() {
        if !suzatary_io_access::tool::on_path("pdftotext") {
            eprintln!("skipping: pdftotext is not on PATH");
            return;
        }
        let dir = suzatary_testkit::scratch("attachments");
        let store = AttachmentStore::new(dir.path().to_path_buf(), Pdftotext::new("."));
        let vault = FakeVault::default();
        let w2 = suzatary_testkit::pdf::minimal_pdf("SSN 123-45-6789");
        let kept = store
            .accept_private(&w2, "w2.pdf", &vault)
            .expect("in the vault");
        let kept = store.keep(kept, &Alone).expect("kept private");
        let id = AttachmentId::of(&w2);
        let short = &id.as_str()[..8];
        assert_eq!(
            vault.0.lock().expect("unpoisoned").as_slice(),
            [(format!("{short} w2.pdf"), w2.clone())]
        );
        let copy = kept.private.clone().expect("private");
        assert_eq!(
            copy.path.to_string(),
            format!("/my-files/Suzatary/Private/{short} w2.pdf")
        );
        assert!(!copy.text.contains("123-45-6789"), "{}", copy.text);
        assert!(
            copy.text
                .contains("[SSN ending 6789 · tap to show · held:file:"),
            "{}",
            copy.text
        );
        assert_eq!(
            store.attachment(&id).expect("its note"),
            Some(Stored::Private {
                attachment: kept,
                copy
            })
        );
        assert!(
            matches!(store.bytes(&id), Err(StoreError::Absent { .. })),
            "no bytes on the box"
        );
        let on_disk = std::fs::read_to_string(dir.path().join(format!("{id}.private.json")))
            .expect("the note");
        assert!(!on_disk.contains("123-45-6789"), "{on_disk}");
        store.remove(&id).expect("removed");
        assert_eq!(store.attachment(&id).expect("read"), None);
        assert_eq!(
            vault.0.lock().expect("unpoisoned").len(),
            1,
            "the copy in Drive is the owner's to delete"
        );
    }
}
