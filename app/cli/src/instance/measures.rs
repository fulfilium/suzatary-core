//! `[[measures]]`: a situation of a store whose level the daily measuring job writes.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use suzatary_base::chains::ChainName;
use suzatary_base::repo_ids::RepoName;
use suzatary_plan::measured::Source;

/// One `[[measures]]` entry as the file spells it.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entry {
    store: ChainName,
    situation: String,
    source: Source,
    repository: RepoName,
    window_days: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reviewer_log: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deploy_log: Option<PathBuf>,
}

/// A source with the log it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reads {
    MergedPerDay,
    LaunchToMerge { reviewer_log: PathBuf },
    MergeToLive { deploy_log: PathBuf },
    NoSendBack { reviewer_log: PathBuf },
    RedsFromChange,
}

impl Reads {
    #[must_use]
    pub fn source(&self) -> Source {
        match self {
            Reads::MergedPerDay => Source::MergedPerDay,
            Reads::LaunchToMerge { .. } => Source::LaunchToMerge,
            Reads::MergeToLive { .. } => Source::MergeToLive,
            Reads::NoSendBack { .. } => Source::NoSendBack,
            Reads::RedsFromChange => Source::RedsFromChange,
        }
    }
}

/// A declaration that startup has checked: the store is a chain, the source has the log it
/// reads, and the window is at least a day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measure {
    pub store: ChainName,
    pub situation: String,
    pub repository: RepoName,
    pub window_days: u32,
    pub reads: Reads,
}

impl Entry {
    /// The entry checked against the chains the instance serves.
    pub(crate) fn checked(self, serves: impl Fn(&ChainName) -> bool) -> Result<Measure, String> {
        let at = format!("[[measures]] {}/{}", self.store.as_str(), self.situation);
        if !serves(&self.store) {
            return Err(format!(
                "{at}: {:?} is not a chain this instance serves",
                self.store.as_str()
            ));
        }
        if self.window_days == 0 {
            return Err(format!("{at}: window_days is at least 1"));
        }
        let reads = match (self.source, self.reviewer_log, self.deploy_log) {
            (Source::MergedPerDay, None, None) => Reads::MergedPerDay,
            (Source::LaunchToMerge, Some(reviewer_log), None) => {
                Reads::LaunchToMerge { reviewer_log }
            }
            (Source::MergeToLive, None, Some(deploy_log)) => Reads::MergeToLive { deploy_log },
            (Source::NoSendBack, Some(reviewer_log), None) => Reads::NoSendBack { reviewer_log },
            (Source::RedsFromChange, None, None) => Reads::RedsFromChange,
            (source, ..) => {
                return Err(format!(
                    "{at}: the source {} reads {} and no other log",
                    source.name(),
                    source.log_field()
                ));
            }
        };
        Ok(Measure {
            store: self.store,
            situation: self.situation,
            repository: self.repository,
            window_days: self.window_days,
            reads,
        })
    }
}

/// The actor a measured level is written as.
pub(crate) const ACTOR: &str = "measure";

impl super::file::File {
    /// Puts [`ACTOR`] on the roster of each chain a `[[measures]]` entry names, so a store's
    /// roster, and the writers of a public store's door 1 read from it, need not list it.
    ///
    /// # Errors
    /// A chain that names it untrusted.
    pub(crate) fn rostering_the_measure(&mut self) -> anyhow::Result<()> {
        let actor = prodrome_data::event::Actor::new(ACTOR).map_err(|e| anyhow::anyhow!("{e}"))?;
        for chain in &mut self.chains {
            if !self.measures.iter().any(|entry| entry.store == chain.name) {
                continue;
            }
            anyhow::ensure!(
                !chain.untrusted.contains(&actor),
                "chain {:?} calls {ACTOR:?} untrusted, and its levels are measured",
                chain.name.as_str()
            );
            if !chain.actors.contains(&actor) {
                chain.actors.push(actor.clone());
            }
        }
        Ok(())
    }
}
