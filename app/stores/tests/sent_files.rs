//! What erasing a message does to the files sent with it, over the conversations in memory.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use prodrome_data::event::Actor;
use prodrome_data::literal::Datetime;
use proptest::prelude::*;
use suzatary_base::conversation_id::ConversationId;
use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::store::{Entry, Kind};
use suzatary_held::attachment::{Attachment, AttachmentId};
use suzatary_lines::secretary::conversations::Conversations;
use suzatary_lines::secretary::erased_files::{self, Then};
use suzatary_lines::secretary::sent_files::sent_by;
use suzatary_lines::secretary::spoken::Spoken;
use suzatary_lines::secretary::transcript::{erase, push_older, read, start, sweep};
use suzatary_lines::secretary::upload_store::{Upload, UploadStore};
use suzatary_memory::secretary::erasure::Erasure;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_memory::secretary::words::Words;
use suzatary_store::store::StoreError;
use suzatary_stores::stores::conversations::InMemory;

/// Which removal the disk refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Disk {
    #[default]
    Works,
    KeepsCopies,
    KeepsFiles,
}

#[derive(Default)]
struct Held {
    files: BTreeSet<AttachmentId>,
    unsent: BTreeSet<AttachmentId>,
    copies: BTreeSet<AttachmentId>,
    disk: Disk,
}

#[derive(Default)]
struct Uploads(Mutex<Held>);

impl Uploads {
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.0.lock().expect("no test thread panicked")
    }

    fn keep(&self, id: &AttachmentId) {
        let mut held = self.held();
        held.unsent.insert(id.clone());
        held.files.insert(id.clone());
    }
}

fn refused() -> StoreError {
    StoreError::unwritable("the uploads", "the disk refused".to_owned())
}

impl UploadStore for Uploads {
    fn upload(&self, id: &AttachmentId) -> Result<Upload, StoreError> {
        let held = self.held();
        Ok(if held.unsent.contains(id) {
            Upload::Unsent
        } else if held.files.contains(id) {
            Upload::Sent
        } else {
            Upload::Absent
        })
    }

    fn sent(&self, id: &AttachmentId) -> Result<(), StoreError> {
        self.held().unsent.remove(id);
        Ok(())
    }

    fn remove(&self, id: &AttachmentId) -> Result<(), StoreError> {
        let mut held = self.held();
        if held.disk == Disk::KeepsFiles {
            return Err(refused());
        }
        held.files.remove(id);
        Ok(())
    }

    fn remove_copy(&self, id: &AttachmentId) -> Result<(), StoreError> {
        let mut held = self.held();
        if held.disk == Disk::KeepsCopies {
            return Err(refused());
        }
        held.copies.remove(id);
        Ok(())
    }
}

/// One thing a person, a page, the model or the disk does. A file and a conversation are named by
/// their place, a message by its place among those sent.
#[derive(Debug, Clone)]
enum Step {
    Upload(u8),
    Send { to: usize, files: BTreeSet<u8> },
    ReadByModel(u8),
    Erase { message: usize, disk: Disk },
    Sweep(Disk),
}

const FILES: u8 = 3;

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let disk = || {
        prop_oneof![
            3 => Just(Disk::Works),
            1 => Just(Disk::KeepsCopies),
            1 => Just(Disk::KeepsFiles),
        ]
    };
    proptest::collection::vec(
        prop_oneof![
            3 => (0..FILES).prop_map(Step::Upload),
            3 => (0..2usize, proptest::collection::btree_set(0..FILES, 1..3))
                .prop_map(|(to, files)| Step::Send { to, files }),
            1 => (0..FILES).prop_map(Step::ReadByModel),
            3 => (0..6usize, disk()).prop_map(|(message, disk)| Step::Erase { message, disk }),
            1 => disk().prop_map(Step::Sweep),
        ],
        1..20,
    )
}

fn file(place: u8) -> Attachment {
    Attachment::accept(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, place]).expect("a picture")
}

fn at(second: u32) -> Datetime {
    Datetime::new(2026, 9, 30, 9, 0, second, 0).expect("an instant")
}

/// What happened, as a person would tell it: when each file was last uploaded, and each message
/// with its files and whether it was erased.
#[derive(Default)]
struct Told {
    uploaded: BTreeMap<AttachmentId, u32>,
    messages: Vec<Message>,
}

struct Message {
    to: usize,
    when: u32,
    keys: BTreeSet<KeyName>,
    files: BTreeSet<AttachmentId>,
    erased: bool,
}

impl Told {
    /// The files the box must hold: a message that stands holds the file, or it was uploaded
    /// after the last message that held it.
    fn owed(&self) -> BTreeSet<AttachmentId> {
        self.uploaded
            .iter()
            .filter(|(id, uploaded)| {
                let mut holding = self.messages.iter().filter(|m| m.files.contains(id));
                holding.clone().any(|message| !message.erased)
                    || holding.all(|message| message.when < **uploaded)
            })
            .map(|(id, _)| id.clone())
            .collect()
    }
}

struct World {
    held: InMemory,
    uploads: Uploads,
    told: Told,
}

impl World {
    fn begun() -> Self {
        let world = Self {
            held: InMemory::default(),
            uploads: Uploads::default(),
            told: Told::default(),
        };
        for to in 0..2 {
            let opened: Entry<Spoken> = Entry::Opened {
                at: at(0),
                title: Words::kept("Papers".to_owned()),
                model: "a-cli/small".to_owned(),
                kind: Kind::Topic,
            };
            start(world.conversations(), &conversation(to), &opened).expect("started");
        }
        world
    }

    fn conversations(&self) -> Conversations<'_> {
        Conversations {
            uploads: &self.uploads,
            ..self.held.conversations()
        }
    }

    /// Do one step through `conversations`. True when a sweep ran to its end.
    fn step(&mut self, when: u32, step: Step) -> bool {
        match step {
            Step::Upload(place) => {
                let id = file(place).id;
                self.uploads.keep(&id);
                self.told.uploaded.insert(id, when);
                false
            }
            Step::Send { to, files } => {
                self.send(when, to, files);
                false
            }
            Step::ReadByModel(place) => {
                let id = file(place).id;
                let mut held = self.uploads.held();
                if held.files.contains(&id) {
                    held.copies.insert(id);
                }
                false
            }
            Step::Erase { message, disk } => {
                let Some(message) = self.told.messages.get_mut(message) else {
                    return false;
                };
                message.erased = true;
                let (to, keys) = (message.to, message.keys.clone());
                self.uploads.held().disk = disk;
                let by = Actor::new("ada").expect("a name");
                erase(
                    self.conversations(),
                    &conversation(to),
                    keys,
                    Erasure::Asked { by },
                    at(when),
                )
                .expect("erased");
                disk == Disk::Works
            }
            Step::Sweep(disk) => {
                self.uploads.held().disk = disk;
                sweep(self.conversations()).is_ok()
            }
        }
    }

    /// A post takes a message only while the box holds each of its files.
    fn send(&mut self, when: u32, to: usize, places: BTreeSet<u8>) {
        let files: Vec<Attachment> = places.into_iter().map(file).collect();
        if !files
            .iter()
            .all(|f| self.uploads.held().files.contains(&f.id))
        {
            return;
        }
        for file in &files {
            self.uploads.sent(&file.id).expect("marked");
        }
        let named = files.iter().map(|file| file.id.clone()).collect();
        let said = Entry::Said {
            at: at(when),
            turn: Turn::Person {
                text: "My statement.".to_owned(),
                references: Vec::new(),
                attachments: files,
            },
            by: Some("ada".into()),
        };
        push_older(self.conversations(), &conversation(to), &said).expect("said");
        let transcript = read(self.conversations(), &conversation(to)).expect("read");
        let line = &transcript.lines().last().expect("the message").line;
        assert_eq!(sent_by(line).cloned().collect::<BTreeSet<_>>(), named);
        self.told.messages.push(Message {
            to,
            when,
            keys: line.keys().cloned().collect(),
            files: named,
            erased: false,
        });
    }
}

fn conversation(place: usize) -> ConversationId {
    ConversationId::new(["2026-09-30-1", "2026-09-30-2"][place]).expect("a slug")
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..Default::default() })]

    /// Law: over any order of uploads, messages, reads, erasures, sweeps and refusals of the disk,
    /// the box never loses a file that a standing message holds or that a page may still send, and
    /// after a sweep that ran to its end it holds no other file and no copy of one.
    #[test]
    fn a_file_stays_exactly_while_a_message_or_a_page_holds_it(steps in steps()) {
        let mut world = World::begun();
        for (when, step) in (1u32..).zip(steps) {
            let swept = world.step(when, step);
            let owed = world.told.owed();
            let held = world.uploads.held();
            prop_assert!(owed.is_subset(&held.files), "{owed:?} {:?}", held.files);
            if swept {
                prop_assert_eq!(&held.files, &owed);
                prop_assert!(held.copies.is_subset(&owed));
            }
        }
        world.step(59, Step::Sweep(Disk::Works));
        prop_assert_eq!(&world.uploads.held().files, &world.told.owed());
    }

    /// Law: over messages erased by a box that removed no file, the migration names exactly the
    /// files whose every message was erased, removes nothing until it is told to, then removes
    /// those alone, and finds nothing when it runs again.
    #[test]
    fn the_migration_removes_the_files_whose_every_message_was_erased(steps in steps()) {
        let mut world = World::begun();
        for (when, step) in (1u32..).zip(steps) {
            match step {
                Step::Erase { message, .. } => {
                    let Some(message) = world.told.messages.get_mut(message) else { continue };
                    message.erased = true;
                    let (to, keys) = (message.to, message.keys.clone());
                    let by = Actor::new("ada").expect("a name");
                    erase(
                        world.held.conversations(),
                        &conversation(to),
                        keys,
                        Erasure::Asked { by },
                        at(when),
                    )
                    .expect("erased");
                }
                Step::Sweep(_) => {}
                Step::Upload(_) | Step::Send { .. } | Step::ReadByModel(_) => {
                    world.step(when, step);
                }
            }
        }
        let owed = world.told.owed();
        let before = world.uploads.held().files.clone();
        let gone: BTreeSet<AttachmentId> = before.difference(&owed).cloned().collect();
        let run = |then| {
            let mut named = BTreeSet::new();
            erased_files::run(world.conversations(), |files| {
                named = files.iter().map(|&id| id.clone()).collect();
                Ok(then)
            })
            .expect("ran");
            named
        };
        prop_assert_eq!(&run(Then::Keep), &gone);
        prop_assert_eq!(&world.uploads.held().files, &before);
        prop_assert_eq!(&run(Then::Remove), &gone);
        prop_assert_eq!(&world.uploads.held().files, &owed);
        prop_assert!(world.uploads.held().copies.is_subset(&owed));
        prop_assert_eq!(run(Then::Remove), BTreeSet::new());
    }
}
