//! What erasing a message does to the files sent with it, over the conversations in memory.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use prodrome_data::event::{Actor, Envelope, Hash};
use prodrome_data::literal::Datetime;
use proptest::prelude::*;
use suzatary_base::conversation_id::ConversationId;
use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::store::{Entry, Kind};
use suzatary_held::attachment::{Attachment, AttachmentId};
use suzatary_lines::secretary::conversations::Conversations;
use suzatary_lines::secretary::erased_files::{self, Then};
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_lines::secretary::sent_files::sent_by;
use suzatary_lines::secretary::spoken::Spoken;
use suzatary_lines::secretary::transcript::{erase, push_older, read, start, sweep};
use suzatary_lines::secretary::upload_store::{Upload, UploadStore};
use suzatary_memory::secretary::erasure::Erasure;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_memory::secretary::words::Words;
use suzatary_store::store::{Graph, Prodrome, Reads, StoreError, WriteLock};
use suzatary_stores::stores::conversations::InMemory;

/// What the disk does while a sweep runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Disk {
    #[default]
    Works,
    KeepsCopies,
    KeepsFiles,
    /// One object of the lines does not read.
    HidesALine,
}

/// The lines as `disk` lets them be read.
struct Lines<'a> {
    held: &'a dyn Prodrome<LineEvent>,
    disk: Disk,
}

impl Reads<LineEvent> for Lines<'_> {
    fn objects(&self) -> Result<Vec<(Hash, Envelope<LineEvent>)>, StoreError> {
        self.held.objects()
    }

    fn graph(&self) -> Result<std::sync::Arc<Graph<LineEvent>>, StoreError> {
        self.held.graph()
    }

    fn excluded(&self) -> Result<BTreeSet<Hash>, StoreError> {
        let mut excluded = self.held.excluded()?;
        if self.disk == Disk::HidesALine {
            excluded.insert(Hash::of_digest([7; 32]));
        }
        Ok(excluded)
    }

    fn tips(&self) -> Result<Vec<Hash>, StoreError> {
        self.held.tips()
    }

    fn verify(&self) -> Vec<String> {
        self.held.verify()
    }
}

impl Prodrome<LineEvent> for Lines<'_> {
    fn append(&self, event: LineEvent) -> Result<Hash, StoreError> {
        self.held.append(event)
    }

    fn accept(&self, objects: &[(Hash, String)]) -> Result<Vec<Hash>, StoreError> {
        self.held.accept(objects)
    }

    fn locked(&self) -> Result<Box<dyn WriteLock + '_>, StoreError> {
        self.held.locked()
    }
}

#[derive(Default)]
struct Held {
    /// Each file, by when it was last uploaded.
    files: BTreeMap<AttachmentId, Datetime>,
    sent: BTreeSet<AttachmentId>,
    copies: BTreeSet<AttachmentId>,
    disk: Disk,
}

#[derive(Default)]
struct Uploads(Mutex<Held>);

impl Uploads {
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.0.lock().expect("no test thread panicked")
    }

    fn keep(&self, id: &AttachmentId, uploaded: Datetime) {
        let mut held = self.held();
        held.sent.remove(id);
        held.files.insert(id.clone(), uploaded);
    }

    fn files(&self) -> BTreeSet<AttachmentId> {
        self.held().files.keys().cloned().collect()
    }
}

fn refused() -> StoreError {
    StoreError::unwritable("the uploads", "the disk refused".to_owned())
}

impl UploadStore for Uploads {
    fn upload(&self, id: &AttachmentId) -> Result<Upload, StoreError> {
        let held = self.held();
        Ok(match held.files.get(id) {
            None => Upload::Absent,
            Some(_) if held.sent.contains(id) => Upload::Sent,
            Some(&uploaded) => Upload::Unsent { uploaded },
        })
    }

    fn sent(&self, id: &AttachmentId) -> Result<(), StoreError> {
        self.held().sent.insert(id.clone());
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
    /// `ahead` is how far the device's clock runs before the box's.
    Send {
        to: usize,
        files: BTreeSet<u8>,
        ahead: u32,
        answered: bool,
    },
    ReadByModel(u8),
    Erase {
        message: usize,
        disk: Disk,
    },
    Sweep(Disk),
}

const FILES: u8 = 3;

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let disk = || {
        prop_oneof![
            3 => Just(Disk::Works),
            1 => Just(Disk::KeepsCopies),
            1 => Just(Disk::KeepsFiles),
            1 => Just(Disk::HidesALine),
        ]
    };
    proptest::collection::vec(
        prop_oneof![
            3 => (0..FILES).prop_map(Step::Upload),
            3 => (
                0..2usize,
                proptest::collection::btree_set(0..FILES, 1..3),
                prop_oneof![3 => Just(0), 1 => 1..15u32],
                proptest::bool::weighted(0.8),
            )
                .prop_map(|(to, files, ahead, answered)| Step::Send { to, files, ahead, answered }),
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
    answered: bool,
    erased: bool,
}

impl Message {
    fn erase(&mut self, conversations: Conversations<'_>, at: Datetime) {
        self.erased = true;
        let by = Actor::new("ada").expect("a name");
        erase(
            conversations,
            &conversation(self.to),
            self.keys.clone(),
            Erasure::Asked { by },
            at,
        )
        .expect("erased");
    }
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

    /// The files that nothing shows were sent since their upload: only messages sent before
    /// `deployed` that the box never answered name them, or none does.
    fn unproven(&self, deployed: u32) -> BTreeSet<AttachmentId> {
        let proven = |id, uploaded| {
            let mut holding = self.messages.iter().filter(|m| m.files.contains(id));
            holding.any(|message| {
                uploaded < message.when && (message.answered || deployed <= message.when)
            })
        };
        self.uploaded
            .iter()
            .filter(|&(id, &uploaded)| !proven(id, uploaded))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The files whose last message was taken before `deployed`, by a box that marked none.
    fn unmarked(&self, deployed: u32) -> BTreeSet<AttachmentId> {
        let last_sent = |id| {
            let holding = self.messages.iter().filter(|m| m.files.contains(id));
            holding.map(|message| message.when).max()
        };
        self.uploaded
            .keys()
            .filter(|id| last_sent(id).is_some_and(|when| when < deployed))
            .cloned()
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

    /// Do `steps` on a box from before files had marks, where an erasure removed no file. Answers
    /// when the first step on a box of this version is.
    fn before_the_marks(&mut self, steps: Vec<Step>) -> u32 {
        let mut when = 1;
        for step in steps {
            if let Step::Erase { message, .. } = step {
                if let Some(message) = self.told.messages.get_mut(message) {
                    message.erase(self.held.conversations(), at(when));
                }
            } else if !matches!(step, Step::Sweep(_)) {
                self.step(when, step);
            }
            when += 1;
        }
        self.uploads.held().sent.clear();
        when
    }

    /// The keys that still open the words of an erased message.
    fn opening_what_was_erased(&self) -> Vec<KeyName> {
        let erased = self.told.messages.iter().filter(|message| message.erased);
        let keys: BTreeSet<&KeyName> = erased.flat_map(|message| &message.keys).collect();
        let mut held = self.held.keys.names();
        held.retain(|name| keys.contains(name));
        held
    }

    /// What `migrate-files` names as gone, having done `then`.
    fn migrated(&self, then: Then) -> BTreeSet<AttachmentId> {
        let mut gone = BTreeSet::new();
        erased_files::run(self.conversations(), |erased| {
            gone = erased.gone.iter().map(|&id| id.clone()).collect();
            Ok(then)
        })
        .expect("ran");
        gone
    }

    /// Do one step. True when a sweep ran to its end.
    fn step(&mut self, when: u32, step: Step) -> bool {
        match step {
            Step::Upload(place) => {
                let id = file(place).id;
                self.uploads.keep(&id, at(when));
                self.told.uploaded.insert(id, when);
                false
            }
            Step::Send {
                to,
                files,
                ahead,
                answered,
            } => {
                if self.send(when, to, files, ahead, answered) && answered {
                    self.answer(when, to);
                }
                false
            }
            Step::ReadByModel(place) => {
                let id = file(place).id;
                let mut held = self.uploads.held();
                if held.files.contains_key(&id) {
                    held.copies.insert(id);
                }
                false
            }
            Step::Erase { message, disk } => {
                let Some(message) = self.told.messages.get_mut(message) else {
                    return false;
                };
                self.uploads.held().disk = disk;
                let lines = Lines {
                    held: &self.held.lines,
                    disk,
                };
                let conversations = Conversations {
                    lines: &lines,
                    uploads: &self.uploads,
                    ..self.held.conversations()
                };
                message.erase(conversations, at(when));
                disk == Disk::Works
            }
            Step::Sweep(disk) => {
                self.uploads.held().disk = disk;
                let lines = Lines {
                    held: &self.held.lines,
                    disk,
                };
                let conversations = Conversations {
                    lines: &lines,
                    ..self.conversations()
                };
                sweep(conversations).is_ok()
            }
        }
    }

    fn answer(&self, when: u32, to: usize) {
        let answered = Entry::Said {
            at: at(when),
            turn: Turn::Model {
                text: "I read it.".to_owned(),
                calls: Vec::new(),
            },
            by: None,
        };
        push_older(self.conversations(), &conversation(to), &answered).expect("answered");
    }

    /// A post takes a message only while the box holds each of its files. True when it did.
    fn send(
        &mut self,
        when: u32,
        to: usize,
        places: BTreeSet<u8>,
        ahead: u32,
        answered: bool,
    ) -> bool {
        let files: Vec<Attachment> = places.into_iter().map(file).collect();
        if !files
            .iter()
            .all(|f| self.uploads.held().files.contains_key(&f.id))
        {
            return false;
        }
        for file in &files {
            self.uploads.sent(&file.id).expect("marked");
        }
        let named = files.iter().map(|file| file.id.clone()).collect();
        let said = Entry::Said {
            at: at(when + ahead),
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
            answered,
            erased: false,
        });
        true
    }
}

fn conversation(place: usize) -> ConversationId {
    ConversationId::new(["2026-09-30-1", "2026-09-30-2"][place]).expect("a slug")
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..Default::default() })]

    /// Law: over any order of uploads, messages, reads, erasures, sweeps and faults of the disk,
    /// begun on a box from before the marks, the box never loses a file that a standing message
    /// holds or that a page may still send, and no key opens an erased message, whatever became of
    /// its files. After a sweep that ran to its end the only other files it holds are those sent
    /// before the marks.
    #[test]
    fn a_file_sent_before_the_marks_stays_until_it_is_sent_again(
        before in steps(),
        after in steps(),
    ) {
        let mut world = World::begun();
        let deployed = world.before_the_marks(before);
        for (when, step) in (deployed..).zip(after) {
            let swept = world.step(when, step);
            let (owed, files) = (world.told.owed(), world.uploads.files());
            prop_assert!(owed.is_subset(&files), "{owed:?} {files:?}");
            prop_assert_eq!(world.opening_what_was_erased(), Vec::new());
            if swept {
                let unmarked = world.told.unmarked(deployed);
                prop_assert!(files.is_subset(&(&owed | &unmarked)), "{files:?}");
            }
        }
    }

    /// Law: on a box from before the marks the migration names exactly the files whose every
    /// message was erased and that an answered message shows were sent since their upload, however
    /// far a device's clock runs ahead. It removes nothing until it is told to, then removes those
    /// alone, and finds nothing when it runs again. From then on the box holds exactly the files it
    /// owes, and those that nothing shows were sent, after each sweep that ran to its end, and no
    /// copy of another.
    #[test]
    fn after_the_migration_a_file_stays_exactly_while_a_message_or_a_page_holds_it(
        before in steps(),
        after in steps(),
    ) {
        let mut world = World::begun();
        let deployed = world.before_the_marks(before);
        let stays = |told: &Told| &told.owed() | &told.unproven(deployed);
        let (owed, held) = (stays(&world.told), world.uploads.files());
        let gone: BTreeSet<AttachmentId> = held.difference(&owed).cloned().collect();
        prop_assert_eq!(&world.migrated(Then::Keep), &gone);
        prop_assert_eq!(&world.uploads.files(), &held);
        prop_assert_eq!(&world.migrated(Then::Remove), &gone);
        prop_assert_eq!(&world.uploads.files(), &owed);
        prop_assert!(world.uploads.held().copies.is_subset(&owed));
        prop_assert_eq!(world.migrated(Then::Remove), BTreeSet::new());
        for (when, step) in (deployed..).zip(after) {
            let swept = world.step(when, step);
            let (owed, files) = (world.told.owed(), world.uploads.files());
            prop_assert!(owed.is_subset(&files), "{owed:?} {files:?}");
            prop_assert_eq!(world.opening_what_was_erased(), Vec::new());
            if swept {
                prop_assert_eq!(&files, &stays(&world.told));
                prop_assert!(world.uploads.held().copies.is_subset(&files));
            }
        }
        world.step(59, Step::Sweep(Disk::Works));
        prop_assert_eq!(&world.uploads.files(), &stays(&world.told));
    }
}
