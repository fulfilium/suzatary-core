//! What erasing a turn does to the files it names, sent with a message or made for one, over the
//! conversations in memory.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use prodrome_data::event::{Actor, Envelope, Hash};
use prodrome_data::literal::Datetime;
use proptest::prelude::*;
use suzatary_base::conversation_id::ConversationId;
use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::outcome::Outcome;
use suzatary_conversations::secretary::store::{Entry, Kind};
use suzatary_conversations::secretary::tool_name::ToolName;
use suzatary_conversations::secretary::verb_name::VerbName;
use suzatary_held::attachment::{Attachment, AttachmentId};
use suzatary_held::enclosed::{Enclosed, Enclosure};
use suzatary_lines::secretary::conversations::Conversations;
use suzatary_lines::secretary::erased_files::{self, Then};
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_lines::secretary::sent_files::named_by;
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

    fn copied(&self, id: &AttachmentId) -> Result<bool, StoreError> {
        Ok(self.held().copies.contains(id))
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
/// their place, a turn that names files by its place among those said.
#[derive(Debug, Clone)]
enum Step {
    Upload(u8),
    /// `ahead` is how far the device's clock runs before the box's. The box may make a file for the
    /// message, in a lookup's turn of its own.
    Send {
        to: usize,
        files: BTreeSet<u8>,
        ahead: u32,
        makes: Option<u8>,
        answered: bool,
    },
    ReadByModel(u8),
    Erase {
        turn: usize,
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
                proptest::option::weighted(0.4, 0..FILES),
                proptest::bool::weighted(0.8),
            )
                .prop_map(|(to, files, ahead, makes, answered)| {
                    Step::Send { to, files, ahead, makes, answered }
                }),
            1 => (0..FILES).prop_map(Step::ReadByModel),
            3 => (0..8usize, disk()).prop_map(|(turn, disk)| Step::Erase { turn, disk }),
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

/// What happened, as a person would tell it: when each file was last uploaded, and each turn with
/// its files and whether it was erased.
#[derive(Default)]
struct Told {
    uploaded: BTreeMap<AttachmentId, u32>,
    turns: Vec<Said>,
}

struct Said {
    to: usize,
    by: By,
    keys: BTreeSet<KeyName>,
    files: BTreeSet<AttachmentId>,
    erased: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    /// A message a person sent with its files.
    Person { when: u32, answered: bool },
    /// A verb's answer that made its file, with the answer it was made for once the box gave one.
    Verb { answer: Option<usize> },
    /// The box's answer to a message.
    Answer,
}

impl Said {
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
    /// Each message that was sent with `id`: when, and whether the box answered it.
    fn messages<'a>(&'a self, id: &'a AttachmentId) -> impl Iterator<Item = (u32, bool)> + 'a {
        let holding = self
            .turns
            .iter()
            .filter(move |turn| turn.files.contains(id));
        holding.filter_map(|turn| match turn.by {
            By::Person { when, answered } => Some((when, answered)),
            By::Verb { .. } | By::Answer => None,
        })
    }

    /// Whether `turn` still names its files: a lookup made for an answer goes with the answer.
    fn stands(&self, turn: &Said) -> bool {
        let answer = match turn.by {
            By::Verb { answer } => answer,
            By::Person { .. } | By::Answer => None,
        };
        !turn.erased && !answer.is_some_and(|answer| self.turns[answer].erased)
    }

    /// The files of the turns that stand and that `by` picks.
    fn standing(&self, by: impl Fn(By) -> bool) -> BTreeSet<AttachmentId> {
        let picked = self.turns.iter().filter(|turn| by(turn.by));
        let standing = picked.filter(|turn| self.stands(turn));
        standing.flat_map(|turn| turn.files.clone()).collect()
    }

    /// The files the box must hold: a turn that stands names the file, or it was uploaded after
    /// the last message sent with it, so a page may still send it.
    fn owed(&self) -> BTreeSet<AttachmentId> {
        let unsent = self
            .uploaded
            .iter()
            .filter(|&(id, &uploaded)| self.messages(id).all(|(when, _)| when < uploaded))
            .map(|(id, _)| id.clone());
        let mut owed = self.standing(|_| true);
        owed.extend(unsent);
        owed
    }

    /// The files that nothing shows were sent since their upload: only messages sent before
    /// `deployed` that the box never answered name them, or none does.
    fn unproven(&self, deployed: u32) -> BTreeSet<AttachmentId> {
        let proven = |id, uploaded| {
            self.messages(id)
                .any(|(when, answered)| uploaded < when && (answered || deployed <= when))
        };
        self.uploaded
            .iter()
            .filter(|&(id, &uploaded)| !proven(id, uploaded))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The files whose last message was taken before `deployed`, by a box that marked none.
    fn unmarked(&self, deployed: u32) -> BTreeSet<AttachmentId> {
        let last_sent = |id| self.messages(id).map(|(when, _)| when).max();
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
            if let Step::Erase { turn, .. } = step {
                if let Some(turn) = self.told.turns.get_mut(turn) {
                    turn.erase(self.held.conversations(), at(when));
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
        let erased = self.told.turns.iter().filter(|turn| turn.erased);
        let keys: BTreeSet<&KeyName> = erased.flat_map(|turn| &turn.keys).collect();
        let mut held = self.held.keys.names();
        held.retain(|name| keys.contains(name));
        held
    }

    /// Every file on the box, uploaded or the model's.
    fn on_the_box(&self) -> BTreeSet<AttachmentId> {
        let mut files = self.uploads.files();
        files.extend(self.uploads.held().copies.clone());
        files
    }

    /// The files owed that are not where they are opened from: a message's among the uploads, a
    /// verb's among the model's.
    fn lost(&self) -> BTreeSet<AttachmentId> {
        let sent = self.told.standing(|by| matches!(by, By::Person { .. }));
        let made = self.told.standing(|by| matches!(by, By::Verb { .. }));
        let mut lost: BTreeSet<AttachmentId> = &self.told.owed() - &self.on_the_box();
        lost.extend(&sent - &self.uploads.files());
        lost.extend(&made - &self.uploads.held().copies);
        lost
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
                makes,
                answered,
            } => {
                let answered_or_looked_up = answered || makes.is_some();
                if self.send(when, to, files, ahead, answered_or_looked_up) {
                    if let Some(place) = makes {
                        self.make(when, to, place);
                    }
                    if answered {
                        self.answer(when, to);
                    }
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
            Step::Erase { turn, disk } => {
                let Some(turn) = self.told.turns.get_mut(turn) else {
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
                turn.erase(conversations, at(when));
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

    fn answer(&mut self, when: u32, to: usize) {
        let answered = Entry::Said {
            at: at(when),
            turn: Turn::Model {
                text: "I read it.".to_owned(),
                calls: Vec::new(),
            },
            by: None,
        };
        push_older(self.conversations(), &conversation(to), &answered).expect("answered");
        let place = self.told.turns.len();
        for turn in self.told.turns.iter_mut().filter(|turn| turn.to == to) {
            if let By::Verb {
                answer: answer @ None,
            } = &mut turn.by
            {
                *answer = Some(place);
            }
        }
        self.told_of(to, By::Answer, BTreeSet::new());
    }

    /// A verb of the box makes a file and files it with its answer.
    fn make(&mut self, when: u32, to: usize, place: u8) {
        let id = file(place).id;
        self.uploads.held().copies.insert(id.clone());
        let looked_up = Entry::Said {
            at: at(when),
            turn: Turn::Tool {
                verb: ToolName::Verb(VerbName::MailPdf),
                answer: "The letter.".to_owned(),
                outcome: Outcome::Answered,
                files: vec![Enclosed {
                    id: id.clone(),
                    name: "letter.pdf".to_owned(),
                    media: Enclosure::Pdf,
                    size: 9,
                    text: String::new(),
                }],
            },
            by: None,
        };
        push_older(self.conversations(), &conversation(to), &looked_up).expect("looked up");
        self.told_of(to, By::Verb { answer: None }, BTreeSet::from([id]));
    }

    /// The turn just said, as told.
    fn told_of(&mut self, to: usize, by: By, files: BTreeSet<AttachmentId>) {
        let transcript = read(self.conversations(), &conversation(to)).expect("read");
        let line = &transcript.lines().last().expect("the turn").line;
        assert_eq!(
            named_by(line).collect::<BTreeSet<_>>(),
            files.iter().collect()
        );
        let keys = line.keys().cloned().collect();
        self.told.turns.push(Said {
            to,
            by,
            keys,
            files,
            erased: false,
        });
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
        self.told_of(to, By::Person { when, answered }, named);
        true
    }
}

fn conversation(place: usize) -> ConversationId {
    ConversationId::new(["2026-09-30-1", "2026-09-30-2"][place]).expect("a slug")
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..Default::default() })]

    /// Law: over any order of uploads, messages, made files, reads, erasures, sweeps and faults of
    /// the disk, begun on a box from before the marks, the box never loses a file that a standing
    /// turn names or that a page may still send, and no key opens an erased turn, whatever became
    /// of its files. After a sweep that ran to its end the only other files it holds are those sent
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
            prop_assert_eq!(world.lost(), BTreeSet::new());
            prop_assert_eq!(world.opening_what_was_erased(), Vec::new());
            if swept {
                let (owed, files) = (world.told.owed(), world.on_the_box());
                let unmarked = world.told.unmarked(deployed);
                prop_assert!(files.is_subset(&(&owed | &unmarked)), "{files:?}");
            }
        }
    }

    /// Law: on a box from before the marks the migration names exactly the files whose every turn
    /// was erased and that were made, or that an answered message shows were sent since their
    /// upload, however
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
        let (owed, held) = (stays(&world.told), world.on_the_box());
        let gone: BTreeSet<AttachmentId> = held.difference(&owed).cloned().collect();
        prop_assert_eq!(&world.migrated(Then::Keep), &gone);
        prop_assert_eq!(&world.on_the_box(), &held);
        prop_assert_eq!(&world.migrated(Then::Remove), &gone);
        prop_assert_eq!(&world.on_the_box(), &owed);
        prop_assert!(world.uploads.held().copies.is_subset(&owed));
        prop_assert_eq!(world.migrated(Then::Remove), BTreeSet::new());
        for (when, step) in (deployed..).zip(after) {
            let swept = world.step(when, step);
            prop_assert_eq!(world.lost(), BTreeSet::new());
            prop_assert_eq!(world.opening_what_was_erased(), Vec::new());
            if swept {
                prop_assert_eq!(&world.on_the_box(), &stays(&world.told));
            }
        }
        world.step(59, Step::Sweep(Disk::Works));
        prop_assert_eq!(&world.on_the_box(), &stays(&world.told));
    }
}
