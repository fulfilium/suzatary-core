//! Whose words each kept render copies: per slot, the set of keys of the renders read from its
//! words, one file per slot named by the slot, a key per line as `<function> <argument>`.
//!
//! A render adds its key before it compiles, and keeps the copy only if every slot's set still
//! holds the key, so no kept copy lacks a record. The erasure of a slot reads the set back, forgets
//! each render, and then removes the slot's file. The set only grows until then, and adding a key
//! it holds changes nothing. Every step holds one file lock, which every process shares.

use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;

use prodrome_data::event::Hash;
use prodrome_memo::Key;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_os::present::Present as _;

#[derive(Debug)]
pub struct Copies {
    dir: PathBuf,
}

/// The record while this caller holds its lock.
#[derive(Debug)]
pub struct Held<'a> {
    dir: &'a PathBuf,
    _lock: suzatary_os::durable::Held,
}

/// The lock's file; its name is no slot's.
const LOCK: &str = "lock";

impl Copies {
    #[must_use]
    pub fn at(dir: impl Into<PathBuf>) -> Copies {
        Copies { dir: dir.into() }
    }

    /// Wait for, then take, the lock of the record.
    pub fn held(&self) -> io::Result<Held<'_>> {
        Ok(Held {
            dir: &self.dir,
            _lock: suzatary_os::durable::hold(&self.dir.join(LOCK))?,
        })
    }
}

impl Held<'_> {
    /// Record that the render at `key` copies `slot`'s words, durably.
    pub fn add(&self, slot: &KeyName, key: &Key) -> io::Result<()> {
        let mut keys = self.of(slot)?;
        if !keys.insert(key.clone()) {
            return Ok(());
        }
        let lines: String = keys
            .iter()
            .flat_map(|key| {
                [
                    key.function.to_hex(),
                    " ".to_owned(),
                    key.argument.to_hex(),
                    "\n".to_owned(),
                ]
            })
            .collect();
        suzatary_os::durable::replace(
            &self.file(slot),
            lines.as_bytes(),
            suzatary_os::durable::Mode::Private,
        )
    }

    /// The keys of every render recorded as a copy of `slot`'s words.
    ///
    /// # Errors
    /// The file could not be read, or holds a line that names no key.
    pub fn of(&self, slot: &KeyName) -> io::Result<BTreeSet<Key>> {
        let Some(lines) = std::fs::read_to_string(self.file(slot)).present()? else {
            return Ok(BTreeSet::new());
        };
        lines.lines().map(parsed).collect()
    }

    /// Whether the record of each of `slots` holds `key`: false once an erasure of any one has
    /// read its record since `key` was added.
    pub fn names<'s>(
        &self,
        mut slots: impl Iterator<Item = &'s KeyName>,
        key: &Key,
    ) -> io::Result<bool> {
        slots.try_fold(true, |all, slot| Ok(all && self.of(slot)?.contains(key)))
    }

    /// Remove `slot`'s record, durably.
    pub fn remove(&self, slot: &KeyName) -> io::Result<()> {
        suzatary_os::durable::remove(&self.file(slot)).map(|_| ())
    }

    fn file(&self, slot: &KeyName) -> PathBuf {
        self.dir.join(slot.as_str())
    }
}

fn parsed(line: &str) -> io::Result<Key> {
    let unread = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("a record of copies names no render: {line:?}"),
        )
    };
    let (function, argument) = line.split_once(' ').ok_or_else(unread)?;
    Ok(Key {
        function: Hash::new(function).map_err(|_| unread())?,
        argument: Hash::new(argument).map_err(|_| unread())?,
    })
}
