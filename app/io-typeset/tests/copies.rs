//! The render cache against the erasure of a slot: a privacy boundary, since a kept render is a
//! copy of the words, and the erase question promises it is deleted with them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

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
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        4 => (prop::collection::vec(0..4usize, 1..3), 0..3usize)
            .prop_map(|(slots, words)| Act::Render { slots, words }),
        1 => Just(Act::Rules),
        1 => Just(Act::Restart),
        1 => (0..4usize, 0..3usize).prop_map(|(slot, words)| Act::Older { slot, words }),
        2 => (0..4usize).prop_map(|slot| Act::Erase { slot }),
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
    /// restart, and renders an older build kept, an erasure of a slot leaves no kept render made
    /// from its words, and leaves every render this build made that the slot's record never named.
    #[test]
    fn an_erasure_forgets_every_render_of_its_slot_and_no_other(
        acts in prop::collection::vec(act(), 1..24),
    ) {
        let cache = scratch();
        let mut typst = Typst::new(&cache, Fake);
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
                Act::Restart => typst = Typst::new(&cache, Fake),
                Act::Older { slot: n, words } => {
                    let block = format!("words {words} under rules {rules}");
                    let key = kept_by_an_older_build(&cache, &slot(n), &block);
                    model.made(&key, [n]);
                }
                Act::Erase { slot } => model.erased(&cache, &typst, slot)?,
            }
        }
    }
}
