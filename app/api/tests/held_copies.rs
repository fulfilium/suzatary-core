//! A device keeps a rendered answer block under the record `HeldLines::sealed` makes of the slots
//! the box says it copies, joined over every landing of it, and a purge forgets it once it lets go
//! of the last key the record names. Over runs of the box's writes, reseals, keeps, late landings
//! and reloads: no block is kept unless a slot it landed for was neither erased nor sealed again
//! since, and every block one of whose slots no erasure and no reseal named since is still kept.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;

use prodrome_data::event::{Actor, Hash};
use suzatary_base::conversation_id::ConversationId;
use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::store::{Entry, Kind};
use suzatary_lines::secretary::held_lines::HeldLines;
use suzatary_lines::secretary::line_shape::LineShape;
use suzatary_lines::secretary::rescrub;
use suzatary_lines::secretary::transcript;
use suzatary_memory::secretary::copied::Copied;
use suzatary_memory::secretary::erasure::Erasure;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_memory::secretary::words::Words;
use suzatary_store::store::Reads as _;
use suzatary_stores::stores::conversations::InMemory;

use crate::held_lines::{Step, act, at, id, keys, prints, stale_line, step, written};

/// One act of a run: the box writes, writes a line under older rules, or seals every such line
/// again; the device keeps a block the box rendered of one or two turns now, asks for one whose
/// answer lands later, lands every answer asked, keeps a block of no slot, or reloads.
#[derive(Debug, Clone)]
enum Act {
    Write(Step),
    Stale(usize),
    Reseal,
    Keep(u32, Vec<(usize, prop::sample::Index)>),
    Ask(u32, usize, prop::sample::Index),
    Land,
    Unslotted(u32),
    Reload,
}

fn run_act() -> impl Strategy<Value = Act> {
    let turn = (0usize..3, any::<prop::sample::Index>());
    prop_oneof![
        6 => step().prop_map(|step| Act::Write(within(step))),
        1 => (0usize..3).prop_map(Act::Stale),
        1 => Just(Act::Reseal),
        4 => (0u32..4, proptest::collection::vec(turn.clone(), 1..3)).prop_map(|(b, ts)| Act::Keep(b, ts)),
        2 => (0u32..4, turn).prop_map(|(b, (c, t))| Act::Ask(b, c, t)),
        2 => Just(Act::Land),
        1 => (0u32..4).prop_map(Act::Unslotted),
        1 => Just(Act::Reload),
    ]
}

/// `step` moved into the first three conversations, where the keeps, the stale lines and the
/// reseals are.
fn within(step: Step) -> Step {
    match step {
        Step::Said {
            conversation,
            model,
            echoes,
        } => Step::Said {
            conversation: conversation % 3,
            model,
            echoes,
        },
        Step::Other { conversation, turn } => Step::Other {
            conversation: conversation % 3,
            turn,
        },
        Step::Erase {
            conversation,
            lines,
        } => Step::Erase {
            conversation: conversation % 3,
            lines,
        },
        Step::Rename { conversation } => Step::Rename {
            conversation: conversation % 3,
        },
        Step::Stop { conversation } => Step::Stop {
            conversation: conversation % 3,
        },
        Step::Rewind { conversation, back } => Step::Rewind {
            conversation: conversation % 3,
            back,
        },
        Step::Propose { conversation } => Step::Propose {
            conversation: conversation % 3,
        },
    }
}

/// The box's slots of one landing, each with its conversation and how often the box had erased or
/// sealed it again then.
type Landing = Vec<(ConversationId, KeyName, Touched)>;

/// How often an erasure named a slot, in its own conversation and anywhere, and how often a
/// reseal sealed it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Touched {
    erased_here: usize,
    erased_anywhere: usize,
    resealed: usize,
}

fn touched(held: &InMemory, conversation: &ConversationId, slot: &KeyName) -> Touched {
    let mut touched = Touched {
        erased_here: 0,
        erased_anywhere: 0,
        resealed: 0,
    };
    for (_, object) in held.lines.objects().expect("objects") {
        let Some(line) = object.event() else { continue };
        match line.shape() {
            LineShape::Erased { keys, .. } if keys.contains(slot) => {
                touched.erased_anywhere += 1;
                if line.conversation() == conversation {
                    touched.erased_here += 1;
                }
            }
            LineShape::Resealed { of, .. } if *of == *slot => touched.resealed += 1,
            _ => {}
        }
    }
    touched
}

/// The device: its lines, the keys it let go, and the record of each block it keeps.
struct Device {
    lines: HeldLines,
    forgot: BTreeSet<KeyName>,
    rows: BTreeMap<u32, Copied>,
}

impl Device {
    fn new(forgot: BTreeSet<KeyName>, rows: BTreeMap<u32, Copied>) -> Self {
        Self {
            lines: HeldLines::new(),
            forgot,
            rows,
        }
    }

    /// Every print and every key the box holds that this device has not let go of, held; then the
    /// purge: every dead key let go, and the compaction after it, which sweeps every row whose
    /// record it no longer keeps.
    fn pull(&mut self, held: &InMemory) {
        let have: BTreeSet<Hash> = self.lines.names().copied().collect();
        let add = prints(held)
            .into_iter()
            .filter(|(name, _)| !have.contains(name))
            .collect();
        self.lines.hold(add, &[]);
        let given: BTreeMap<KeyName, String> = keys(held)
            .into_iter()
            .filter(|(name, _)| !self.forgot.contains(name))
            .collect();
        self.lines.keys(&given, &[]);
        let dead: Vec<KeyName> = self
            .lines
            .dead(&|key| self.lines.key_ring().holds(key))
            .into_iter()
            .collect();
        self.lines.keys(&BTreeMap::new(), &dead);
        self.forgot.extend(dead);
        let lines = &self.lines;
        self.rows.retain(|_, record| lines.keeps(record));
    }

    /// Block `block`, which the box rendered of `slots`, landing now: kept with its record joined
    /// to the one it has, where the new record keeps it. The landing, and whether it was kept.
    fn land(
        &mut self,
        block: u32,
        slots: Vec<(ConversationId, KeyName)>,
        held: &InMemory,
    ) -> Result<(Landing, bool), TestCaseError> {
        let record = self
            .lines
            .sealed(&Copied::of(slots.iter().map(|(_, slot)| slot.clone())));
        let kept = self.lines.keeps(&record);
        let landing: Landing = slots
            .into_iter()
            .map(|(c, s)| {
                let now = touched(held, &c, &s);
                (c, s, now)
            })
            .collect();
        if landing.iter().all(|(_, _, t)| t.erased_here > 0) {
            prop_assert!(
                !kept,
                "a block of no slot, or of erased ones alone, is kept nowhere"
            );
        }
        if landing.iter().any(|(_, _, t)| t.erased_anywhere == 0) {
            prop_assert!(kept, "a block of a slot no erasure names is kept");
        }
        if let (true, Copied::Slots(new)) = (kept, &record) {
            let joined = match self.rows.get(&block) {
                Some(Copied::Slots(was)) => Copied::of(was.iter().chain(new.iter()).cloned()),
                Some(Copied::NoSlot) | None => record.clone(),
            };
            self.rows.insert(block, joined);
        }
        Ok((landing, kept))
    }
}

/// Whether slot `(c, s)` was neither erased nor sealed again since it was counted as `then`, and
/// was erased nowhere then; `anywhere` counts an erasure in any conversation, else only its own.
fn live(
    held: &InMemory,
    (c, s, then): &(ConversationId, KeyName, Touched),
    anywhere: bool,
) -> bool {
    let now = touched(held, c, s);
    let erased = |t: &Touched| {
        if anywhere {
            t.erased_anywhere
        } else {
            t.erased_here
        }
    };
    erased(then) == 0 && erased(&now) == 0 && now.resealed == then.resealed
}

/// The slots of turn `turn` of conversation `c`, as the box's block route names them; none where
/// the conversation is not written.
fn slots_of(
    held: &InMemory,
    c: usize,
    turn: prop::sample::Index,
) -> Vec<(ConversationId, KeyName)> {
    let id = id(c);
    let Ok(read) = transcript::read(held.conversations(), &id) else {
        return Vec::new();
    };
    let turns = read.stored().turns.len();
    if turns == 0 {
        return Vec::new();
    }
    match read.prose([turn.index(turns)]) {
        Copied::Slots(slots) => slots
            .iter()
            .map(|slot| (id.clone(), slot.clone()))
            .collect(),
        Copied::NoSlot => Vec::new(),
    }
}

/// The box's act `a`, the `n`th.
fn write(held: &InMemory, a: &Act, n: u32) {
    match a {
        Act::Write(step) => {
            let id = id(step.conversation());
            if transcript::read(held.conversations(), &id).is_err() {
                transcript::start(
                    held.conversations(),
                    &id,
                    &Entry::Opened {
                        at: at(n),
                        title: Words::kept(format!("Topic {n}")),
                        model: "a-cli/small".to_owned(),
                        kind: Kind::Topic,
                    },
                )
                .expect("started");
            }
            act(held.conversations(), step, n);
        }
        Act::Stale(c) => {
            if let Ok(read) = transcript::read(held.conversations(), &id(*c)) {
                let entry = Entry::Said {
                    at: at(n),
                    turn: Turn::Model {
                        text: format!("Stale answer {n} at https://example.test/r?token=s3cret"),
                        calls: Vec::new(),
                    },
                    by: None,
                };
                stale_line(held, &id(*c), read.lines().len(), &entry);
            }
        }
        Act::Reseal => {
            rescrub::reseal(held.conversations(), at(n)).expect("reseals");
        }
        Act::Keep(..) | Act::Ask(..) | Act::Land | Act::Unslotted(_) | Act::Reload => {}
    }
}

fn run(acts: &[Act]) -> Result<(), TestCaseError> {
    let held = written(&[Step::Said {
        conversation: 0,
        model: true,
        echoes: false,
    }]);
    let mut device = Device::new(BTreeSet::new(), BTreeMap::new());
    device.pull(&held);
    let mut waiting: Vec<(u32, Vec<(ConversationId, KeyName)>)> = Vec::new();
    // Every landing each block was kept by.
    let mut ghost: BTreeMap<u32, Vec<Landing>> = BTreeMap::new();
    for (n, a) in (2u32..).zip(acts) {
        write(&held, a, n);
        let mut landing: Vec<(u32, Vec<(ConversationId, KeyName)>)> = Vec::new();
        match a {
            Act::Keep(block, turns) => landing.push((
                *block,
                turns
                    .iter()
                    .flat_map(|(c, t)| slots_of(&held, *c, *t))
                    .collect(),
            )),
            // An answer the box gave before a change to its slots lands after it.
            Act::Ask(block, c, t) => waiting.push((*block, slots_of(&held, *c, *t))),
            Act::Land => landing.append(&mut waiting),
            Act::Unslotted(block) => landing.push((*block, Vec::new())),
            Act::Reload => {
                device = Device::new(
                    std::mem::take(&mut device.forgot),
                    std::mem::take(&mut device.rows),
                );
            }
            Act::Write(_) | Act::Stale(_) | Act::Reseal => {}
        }
        for (block, slots) in landing {
            if let (landed, true) = device.land(block, slots, &held)? {
                ghost.entry(block).or_default().push(landed);
            }
        }
        device.pull(&held);
        for block in device.rows.keys() {
            let landings = ghost.get(block).map_or(&[][..], Vec::as_slice);
            prop_assert!(
                landings
                    .iter()
                    .flatten()
                    .any(|slot| live(&held, slot, false)),
                "block {} is kept though every slot it landed for was erased or sealed again since",
                block
            );
        }
        for (block, landings) in &ghost {
            if landings
                .iter()
                .flatten()
                .any(|slot| live(&held, slot, true))
            {
                prop_assert!(
                    device.rows.contains_key(block),
                    "block {} went, though nothing named one of its slots",
                    block
                );
            }
        }
        ghost.retain(|block, _| device.rows.contains_key(block));
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// THE COPIES LAW: see the module's doc.
    #[test]
    fn a_block_lives_while_one_of_its_slots_stands(
        acts in proptest::collection::vec(run_act(), 1..40),
    ) {
        run(&acts)?;
    }
}

/// A block rendered of words sealed under older rules goes with its slot. A split of the words
/// under the current rules does not name it, since they scrub the token it shows; the record does.
#[test]
fn a_block_of_words_under_older_rules_goes_with_its_slot() {
    let held = written(&[Step::Said {
        conversation: 0,
        model: true,
        echoes: false,
    }]);
    let shown = "See https://example.test/r?token=s3cret";
    let read = transcript::read(held.conversations(), &id(0)).expect("reads");
    let entry = Entry::Said {
        at: at(2),
        turn: Turn::Model {
            text: shown.to_owned(),
            calls: Vec::new(),
        },
        by: None,
    };
    stale_line(&held, &id(0), read.lines().len(), &entry);
    let mut device = Device::new(BTreeSet::new(), BTreeMap::new());
    device.pull(&held);
    let read = transcript::read(held.conversations(), &id(0)).expect("reads");
    let turn = read.stored().turns.len() - 1;
    assert!(
        !format!("{:?}", read.stored().turns[turn]).contains("s3cret"),
        "the current rules read the words otherwise"
    );
    let slots = match read.prose([turn]) {
        Copied::Slots(slots) => slots
            .iter()
            .map(|slot| (id(0), slot.clone()))
            .collect::<Vec<_>>(),
        Copied::NoSlot => panic!("the turn has a slot"),
    };
    assert!(
        device.land(1, slots.clone(), &held).expect("lands").1,
        "kept while its slot stands"
    );
    transcript::erase(
        held.conversations(),
        &id(0),
        slots.into_iter().map(|(_, slot)| slot).collect(),
        Erasure::Asked {
            by: Actor::new("ada").expect("a name"),
        },
        at(3),
    )
    .expect("erased");
    device.pull(&held);
    assert!(device.rows.is_empty(), "the erasure forgets it");
}

/// A block two turns say is a copy of both: the box names both slots, and the device keeps it
/// while one of them stands, since the other still says the same words, and forgets it with the
/// second erasure.
#[test]
fn a_block_two_turns_say_goes_with_the_last_of_them() {
    let held = written(&[Step::Said {
        conversation: 0,
        model: true,
        echoes: false,
    }]);
    let said = "= The same words";
    for n in [2, 3] {
        let entry = Entry::Said {
            at: at(n),
            turn: Turn::Model {
                text: said.to_owned(),
                calls: Vec::new(),
            },
            by: None,
        };
        transcript::push_older(held.conversations(), &id(0), &entry).expect("pushed");
    }
    let read = transcript::read(held.conversations(), &id(0)).expect("reads");
    let sha = suzatary_base::answer::sha(said);
    let Some((_, Copied::Slots(slots))) =
        suzatary_topics::secretary::readings::block_named(&read, &sha)
    else {
        panic!("the box finds the block in a slot");
    };
    let slots: Vec<KeyName> = slots.iter().cloned().collect();
    assert_eq!(slots.len(), 2, "both turns' slots");
    let mut device = Device::new(BTreeSet::new(), BTreeMap::new());
    device.pull(&held);
    let (_, kept) = device
        .land(
            1,
            slots.iter().map(|slot| (id(0), slot.clone())).collect(),
            &held,
        )
        .expect("lands");
    assert!(kept);
    for (n, slot) in [4, 5].into_iter().zip(&slots) {
        transcript::erase(
            held.conversations(),
            &id(0),
            BTreeSet::from([slot.clone()]),
            Erasure::Asked {
                by: Actor::new("ada").expect("a name"),
            },
            at(n),
        )
        .expect("erased");
        device.pull(&held);
        assert_eq!(
            device.rows.is_empty(),
            n == 5,
            "kept while one turn says the words"
        );
    }
}
