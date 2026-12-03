//! The render cache against the erasure of a slot: a privacy boundary, since a kept render is a
//! copy of the words, and the erase question promises it is deleted with them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

use prodrome_data::event::Hash;
use prodrome_memo::Key;
use proptest::prelude::*;
use suzatary_base::answer::Renderable;
use suzatary_base::capability::Rejected;
use suzatary_io_typeset::copies::Copies;
use suzatary_io_typeset::render::Typst;
use suzatary_io_typeset::rendered::Rendered;
use suzatary_io_typeset::typeset::Compiler;
use suzatary_memory::secretary::copied::Copied;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_memory::secretary::render_cache::RenderCache as _;
use suzatary_todo::rendering::ANSWER;
use suzatary_todo::template::Job;
use suzatary_topics::secretary::answers::Answers as _;

/// Answers every job with the same small document, so a case compiles in no time.
struct Fake;

impl Compiler for Fake {
    fn compile(&self, _: &Job) -> Result<String, Rejected> {
        Ok("<html><body><p>rendered</p></body></html>".to_owned())
    }
}

/// The slot that the renderer forgets while its next compile runs, as another thread erases it.
#[derive(Default)]
struct During {
    slot: Option<KeyName>,
    typst: Weak<Typst>,
}

/// Answers as [`Fake`] does, after the renderer forgets the slot [`During`] names.
struct Racing(Arc<Mutex<During>>);

impl Compiler for Racing {
    fn compile(&self, job: &Job) -> Result<String, Rejected> {
        let (slot, typst) = {
            let mut during = self.0.lock().expect("unpoisoned");
            (during.slot.take(), during.typst.clone())
        };
        if let (Some(slot), Some(typst)) = (slot, typst.upgrade()) {
            typst.forget(&slot).expect("forgets");
        }
        Fake.compile(job)
    }
}

fn racing(cache: &Path, during: &Arc<Mutex<During>>) -> Arc<Typst> {
    let typst = Arc::new(Typst::new(cache, Racing(Arc::clone(during))));
    during.lock().expect("unpoisoned").typst = Arc::downgrade(&typst);
    typst
}

fn scratch() -> PathBuf {
    static CASES: AtomicUsize = AtomicUsize::new(0);
    suzatary_testkit::this_test().join(format!("cache-{}", CASES.fetch_add(1, Ordering::SeqCst)))
}

fn slot(n: usize) -> KeyName {
    KeyName::new(format!("{n:064x}")).expect("64 hex")
}

/// A function another build named its answers by.
fn older() -> Hash {
    prodrome_memo::name(b"suzatary test: an older build's answer template", [])
}

fn key(function: &Hash, block: &str) -> Key {
    Key {
        function: function.clone(),
        argument: ANSWER
            .key_of(&Renderable::of(block))
            .expect("prints")
            .argument,
    }
}

/// Whether a render is kept at `key`, as a process that starts after this one reads the disk.
fn kept(cache: &Path, key: &Key) -> bool {
    Rendered::on_disk(cache, 8, &[ANSWER.function(), &older()])
        .recall(key)
        .expect("reads")
        .is_some()
}

/// What an older build did when it kept an answer: the record first, then the render.
fn kept_by_an_older_build(cache: &Path, slot: &KeyName, block: &str) -> Key {
    let key = key(&older(), block);
    Copies::at(cache.join("copies"))
        .held()
        .expect("locked")
        .add(slot, &key)
        .expect("recorded");
    Rendered::on_disk(cache, 8, &[ANSWER.function(), &older()])
        .remember(key.clone(), "<p>older</p>")
        .expect("kept");
    key
}

/// The case that motivated the record: a render of a slot's words under the rules as they read
/// when it was made, and one an older build kept, are forgotten by the slot's erasure, though the
/// words as this build reads them now split into neither.
#[test]
fn a_render_made_under_an_older_version_is_forgotten_with_its_slot() {
    let cache = scratch();
    let (erased, other) = (slot(1), slot(2));
    let older_render = kept_by_an_older_build(&cache, &erased, "Your code is 482913.");
    let typst = Typst::new(&cache, Fake);
    let copied = |slot: &KeyName| Copied::of([slot.clone()]);
    for (block, slot) in [
        ("Your code is 482913 under the old rules.", &erased),
        ("A block of another slot.", &other),
    ] {
        typst
            .block(&Renderable::of(block), &copied(slot))
            .expect("renders");
    }
    typst.forget(&erased).expect("forgets");
    assert!(
        !kept(&cache, &older_render),
        "the older build's render went"
    );
    assert!(
        !kept(
            &cache,
            &key(
                ANSWER.function(),
                "Your code is 482913 under the old rules."
            )
        ),
        "the render of the words under the old rules went"
    );
    assert!(
        kept(&cache, &key(ANSWER.function(), "A block of another slot.")),
        "another slot's render stays"
    );
}

/// A block no slot holds is rendered and kept nowhere.
#[test]
fn a_block_of_no_slot_is_kept_nowhere() {
    let cache = scratch();
    Typst::new(&cache, Fake)
        .block(&Renderable::of("Still streaming."), &Copied::NoSlot)
        .expect("renders");
    assert!(!kept(&cache, &key(ANSWER.function(), "Still streaming.")));
}

/// A forget of a slot that `migrate-scrub` sealed again does not end the slot: a render of it
/// after the forget is kept, and the slot's next forget takes it.
#[test]
fn a_slot_forgotten_for_a_reseal_keeps_its_next_render_until_its_next_forget() {
    let cache = scratch();
    let typst = Typst::new(&cache, Fake);
    let resealed = slot(1);
    let render = || {
        typst
            .block(
                &Renderable::of("Words sealed again."),
                &Copied::of([resealed.clone()]),
            )
            .expect("renders")
    };
    let words = key(ANSWER.function(), "Words sealed again.");
    render();
    typst.forget(&resealed).expect("forgets");
    render();
    assert!(kept(&cache, &words), "the render after the reseal is kept");
    typst.forget(&resealed).expect("forgets");
    assert!(!kept(&cache, &words), "the slot's next forget takes it");
}

#[derive(Debug, Clone)]
enum Act {
    /// The words `words` of each slot of `slots`, read under the rules of the moment, rendered.
    Render {
        slots: Vec<usize>,
        words: usize,
    },
    /// The rules move: every word reads differently from now on.
    Rules,
    /// The process stops and another starts over the same disk.
    Restart,
    /// An older build rendered slot `slot`'s words `words` and kept the render.
    Older {
        slot: usize,
        words: usize,
    },
    Erase {
        slot: usize,
    },
    /// As `Render`, while another thread erases `slots[erased % slots.len()]` during the compile.
    Raced {
        slots: Vec<usize>,
        words: usize,
        erased: usize,
    },
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        4 => (prop::collection::vec(0..4usize, 1..3), 0..3usize)
            .prop_map(|(slots, words)| Act::Render { slots, words }),
        1 => Just(Act::Rules),
        1 => Just(Act::Restart),
        1 => (0..4usize, 0..3usize).prop_map(|(slot, words)| Act::Older { slot, words }),
        2 => (0..4usize).prop_map(|slot| Act::Erase { slot }),
        2 => (prop::collection::vec(0..4usize, 1..3), 0..3usize, 0..2usize)
            .prop_map(|(slots, words, erased)| Act::Raced { slots, words, erased }),
    ]
}

/// The renders kept, and each slot's record: every render made from its words since its last
/// erasure, whether or not another slot's erasure has since forgotten it.
#[derive(Default)]
struct Model {
    kept: BTreeSet<Key>,
    records: BTreeMap<usize, BTreeSet<Key>>,
}

impl Model {
    fn made(&mut self, key: &Key, slots: impl IntoIterator<Item = usize>) {
        self.kept.insert(key.clone());
        for slot in slots {
            self.records.entry(slot).or_default().insert(key.clone());
        }
    }

    fn erased(&mut self, cache: &Path, typst: &Typst, slot: usize) -> Result<(), TestCaseError> {
        typst
            .forget(&self::slot(slot))
            .map_err(TestCaseError::fail)?;
        self.forgot(cache, slot)
    }

    /// What holds once slot `slot` is forgotten.
    fn forgot(&mut self, cache: &Path, slot: usize) -> Result<(), TestCaseError> {
        for key in self.records.remove(&slot).unwrap_or_default() {
            prop_assert!(
                !kept(cache, &key),
                "a render of slot {slot} is kept: {key:?}"
            );
            self.kept.remove(&key);
        }
        // An older build's renders go with any sweep, whoever's words they hold.
        for key in self
            .kept
            .iter()
            .filter(|key| &key.function == ANSWER.function())
        {
            prop_assert!(
                kept(cache, key),
                "a render no record of slot {slot} names went: {key:?}"
            );
        }
        Ok(())
    }
}

proptest! {
    /// Law: whatever renders of slots' words happen, interleaved with a move of the rules, a
    /// restart, renders an older build kept, and renders that an erasure overlaps, an
    /// erasure of a slot leaves no kept render made from its words, and leaves every render this
    /// build made that the slot's record never named.
    #[test]
    fn an_erasure_forgets_every_render_of_its_slot_and_no_other(
        acts in prop::collection::vec(act(), 1..24),
    ) {
        let cache = scratch();
        let during = Arc::new(Mutex::new(During::default()));
        let mut typst = racing(&cache, &during);
        let mut rules = 0;
        let mut model = Model::default();
        for act in acts {
            match act {
                Act::Render { slots, words } => {
                    let block = format!("words {words} under rules {rules}");
                    let key = key(ANSWER.function(), &block);
                    let copied = Copied::of(slots.iter().map(|n| slot(*n)));
                    typst
                        .block(&Renderable::of(&block), &copied)
                        .map_err(|e| TestCaseError::fail(e.to_string()))?;
                    if !model.kept.contains(&key) {
                        model.made(&key, slots);
                    }
                }
                Act::Rules => rules += 1,
                Act::Restart => typst = racing(&cache, &during),
                Act::Older { slot: n, words } => {
                    let block = format!("words {words} under rules {rules}");
                    let key = kept_by_an_older_build(&cache, &slot(n), &block);
                    model.made(&key, [n]);
                }
                Act::Erase { slot } => model.erased(&cache, &typst, slot)?,
                Act::Raced { slots, words, erased } => {
                    let erased = slots[erased % slots.len()];
                    let block = format!("words {words} under rules {rules}");
                    let key = key(ANSWER.function(), &block);
                    // A kept render is recalled, and no compile runs to erase during.
                    if model.kept.contains(&key) {
                        model.erased(&cache, &typst, erased)?;
                        continue;
                    }
                    during.lock().expect("unpoisoned").slot = Some(slot(erased));
                    typst
                        .block(&Renderable::of(&block), &Copied::of(slots.iter().map(|n| slot(*n))))
                        .map_err(|e| TestCaseError::fail(e.to_string()))?;
                    model.forgot(&cache, erased)?;
                    prop_assert!(!kept(&cache, &key), "a render that raced the erasure of slot {erased} is kept");
                    for other in slots.into_iter().filter(|n| *n != erased) {
                        model.records.entry(other).or_default().insert(key.clone());
                    }
                }
            }
        }
    }
}
