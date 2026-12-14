//! `[[measures]]`: a situation of a store whose level the daily measuring job writes.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use suzatary_base::chains::ChainName;
use suzatary_base::repo_ids::RepoName;
use suzatary_plan::measured::{Logs, Source};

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

/// The log a measure reads, with its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Log {
    None,
    Reviewer(PathBuf),
    Deploy(PathBuf),
}

/// A declaration that startup has checked: the store is a chain, the source has the log it
/// reads, and the window is at least a day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measure {
    pub store: ChainName,
    pub situation: String,
    pub source: Source,
    pub repository: RepoName,
    pub window_days: u32,
    pub log: Log,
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
        let log = match (self.source.logs(), self.reviewer_log, self.deploy_log) {
            (Logs::None, None, None) => Log::None,
            (Logs::Reviewer, Some(path), None) => Log::Reviewer(path),
            (Logs::Deploy, None, Some(path)) => Log::Deploy(path),
            (needs, ..) => {
                return Err(format!(
                    "{at}: the source {} reads {} and no other log",
                    self.source.name(),
                    needs.field()
                ));
            }
        };
        Ok(Measure {
            store: self.store,
            situation: self.situation,
            source: self.source,
            repository: self.repository,
            window_days: self.window_days,
            log,
        })
    }
}
