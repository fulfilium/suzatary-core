//! A mailbox plugin's answer held beside the maildir the account's puller wrote: for each
//! declared leaf, the messages both hold, by canonical hash, and those only one holds. It reads
//! files and writes none, and its report holds counts and leaf names alone.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use chrono::NaiveDate;
use suzatary_mail::mail::imap::ImapError;
use suzatary_os::present::Present as _;
use suzatary_plugin::land::{Batch, Folder};

use crate::mailbox::dedup::canonical_hash;

/// How one leaf's two sets of messages overlap.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub both: usize,
    pub plugin_only: usize,
    /// Only messages dated inside the window: the maildir keeps older mail the answer never held.
    pub maildir_only: usize,
}

/// Each declared leaf's [`Counts`], in the order the account declares them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison(Vec<(String, Counts)>);

impl Comparison {
    /// Hold `answers`, the plugin's admitted messages of every call, beside the maildir leaves
    /// `leaves` under `root`. A maildir message that no answer holds counts only when its `Date` is on or after
    /// `since`, or has no readable day: the server's window is by the day it received a message.
    ///
    /// # Errors
    /// A leaf directory or a message file that could not be read.
    pub fn of<'a, 'm: 'a>(
        answers: impl IntoIterator<Item = &'a Batch<'m>>,
        (root, leaves): (&Path, &[String]),
        since: NaiveDate,
    ) -> Result<Self, ImapError> {
        let mut answered: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
        for (leaf, raw) in answers.into_iter().flat_map(Batch::leaves) {
            answered
                .entry(leaf)
                .or_default()
                .insert(canonical_hash(raw));
        }
        leaves
            .iter()
            .map(|leaf| {
                let plugin = answered.remove(leaf.as_str()).unwrap_or_default();
                let counts = counts(&plugin, &held(&root.join(leaf))?, since);
                Ok((leaf.clone(), counts))
            })
            .collect::<Result<_, ImapError>>()
            .map(Self)
    }

    #[must_use]
    pub fn equal(&self) -> bool {
        (self.0.iter()).all(|(_, counts)| counts.plugin_only == 0 && counts.maildir_only == 0)
    }
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (leaf, counts) in &self.0 {
            writeln!(
                f,
                "{leaf}: {} in both, {} only in the plugin's answer, {} only in the maildir",
                counts.both, counts.plugin_only, counts.maildir_only
            )?;
        }
        Ok(())
    }
}

fn counts(
    plugin: &BTreeSet<String>,
    maildir: &BTreeMap<String, Option<NaiveDate>>,
    since: NaiveDate,
) -> Counts {
    Counts {
        both: maildir.keys().filter(|hash| plugin.contains(*hash)).count(),
        plugin_only: plugin
            .iter()
            .filter(|hash| !maildir.contains_key(*hash))
            .count(),
        maildir_only: (maildir.iter())
            .filter(|(hash, day)| !plugin.contains(*hash) && day.is_none_or(|day| day >= since))
            .count(),
    }
}

/// Each message of the leaf at `path` by canonical hash, with the day its `Date` names.
fn held(path: &Path) -> Result<BTreeMap<String, Option<NaiveDate>>, ImapError> {
    Folder::new(path)
        .files()?
        .iter()
        .map(|file| {
            let raw = std::fs::read(file)
                .present()
                .map_err(|error| ImapError::Maildir {
                    what: "read",
                    why: format!("reading a message under {}: {error}", path.display()),
                })?;
            Ok(raw.map(|raw| (canonical_hash(&raw), dated(&raw))))
        })
        .filter_map(Result::transpose)
        .collect()
}

fn dated(raw: &[u8]) -> Option<NaiveDate> {
    let parsed = mail_parser::MessageParser::default().parse(raw)?;
    let date = parsed.date()?;
    NaiveDate::from_ymd_opt(date.year.into(), date.month.into(), date.day.into())
}
