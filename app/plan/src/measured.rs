//! A measured situation's level: the reading a source gives, and the anchors that turn it into a
//! level.

use serde::{Deserialize, Serialize};

/// One reading of the contribution component, as a declaration names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Source {
    /// Merged pull requests a day.
    #[serde(rename = "github.merged_per_day")]
    MergedPerDay,
    /// Median hours from a session's launch to its merge.
    #[serde(rename = "reviewer.launch_to_merge")]
    LaunchToMerge,
    /// Median hours from a merge to its live deploy.
    #[serde(rename = "deploy.merge_to_live")]
    MergeToLive,
    /// Share of merged pull requests that no send-back preceded.
    #[serde(rename = "reviewer.no_send_back")]
    NoSendBack,
    /// Share of red gate runs that stayed red on their own commit.
    #[serde(rename = "github.reds_from_change")]
    RedsFromChange,
}

/// What a source reads beside the repository's GitHub API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Logs {
    None,
    Reviewer,
    Deploy,
}

impl Logs {
    /// The declaration field that names the log.
    #[must_use]
    pub fn field(self) -> &'static str {
        match self {
            Logs::None => "no log",
            Logs::Reviewer => "reviewer_log",
            Logs::Deploy => "deploy_log",
        }
    }
}

impl Source {
    /// The name a declaration and a reason give it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Source::MergedPerDay => "github.merged_per_day",
            Source::LaunchToMerge => "reviewer.launch_to_merge",
            Source::MergeToLive => "deploy.merge_to_live",
            Source::NoSendBack => "reviewer.no_send_back",
            Source::RedsFromChange => "github.reds_from_change",
        }
    }

    /// The log this source reads, if any.
    #[must_use]
    pub fn logs(self) -> Logs {
        match self {
            Source::MergedPerDay | Source::RedsFromChange => Logs::None,
            Source::LaunchToMerge | Source::NoSendBack => Logs::Reviewer,
            Source::MergeToLive => Logs::Deploy,
        }
    }
}
