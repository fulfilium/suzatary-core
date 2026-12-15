//! `[[measures]]`: a situation of a store whose level the daily measuring job writes.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use suzatary_base::chains::ChainName;
use suzatary_base::repo_ids::RepoName;
use suzatary_plan::measured::{ACTOR, Source};

/// One `[[measures]]` entry as the file spells it.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entry {
    store: ChainName,
    situation: String,
    source: Source,
    repository: Option<RepoName>,
    window_days: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reviewer_log: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deploy_log: Option<PathBuf>,
}

/// A source with what it reads: a repository's GitHub answers and logs, or the store itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reads {
    Github {
        repository: RepoName,
        reads: Remote,
    },
    /// The moves of the declared store, checked against the levels it later held.
    MovesComeTrue,
}

/// A source GitHub answers, with the log it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remote {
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
            Reads::Github { reads, .. } => match reads {
                Remote::MergedPerDay => Source::MergedPerDay,
                Remote::LaunchToMerge { .. } => Source::LaunchToMerge,
                Remote::MergeToLive { .. } => Source::MergeToLive,
                Remote::NoSendBack { .. } => Source::NoSendBack,
                Remote::RedsFromChange => Source::RedsFromChange,
            },
            Reads::MovesComeTrue => Source::MovesComeTrue,
        }
    }
}

/// A declaration that startup has checked: the store is a chain, the source has the log it
/// reads, and the window is at least a day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measure {
    pub store: ChainName,
    pub situation: String,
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
        let github = |reads| {
            self.repository
                .clone()
                .map(|repository| Reads::Github { repository, reads })
                .ok_or_else(|| {
                    format!("{at}: the source {} reads a repository", self.source.name())
                })
        };
        let reads = match (self.source, &self.reviewer_log, &self.deploy_log) {
            (Source::MergedPerDay, None, None) => github(Remote::MergedPerDay)?,
            (Source::LaunchToMerge, Some(reviewer_log), None) => github(Remote::LaunchToMerge {
                reviewer_log: reviewer_log.clone(),
            })?,
            (Source::MergeToLive, None, Some(deploy_log)) => github(Remote::MergeToLive {
                deploy_log: deploy_log.clone(),
            })?,
            (Source::NoSendBack, Some(reviewer_log), None) => github(Remote::NoSendBack {
                reviewer_log: reviewer_log.clone(),
            })?,
            (Source::RedsFromChange, None, None) => github(Remote::RedsFromChange)?,
            (Source::MovesComeTrue, None, None) => match self.repository {
                None => Reads::MovesComeTrue,
                Some(_) => {
                    return Err(format!(
                        "{at}: the source store.moves_come_true reads the store, not a repository"
                    ));
                }
            },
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
            window_days: self.window_days,
            reads,
        })
    }
}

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
                "chain {:?} calls {:?} untrusted, and its levels are measured",
                chain.name.as_str(),
                ACTOR
            );
            if !chain.actors.contains(&actor) {
                chain.actors.push(actor.clone());
            }
        }
        Ok(())
    }
}
