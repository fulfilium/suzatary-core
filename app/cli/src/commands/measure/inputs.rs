//! What a measure reads: the repository's GitHub answers and the two logs, decoded into the
//! plan's inputs.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use suzatary_base::capability::Secret;
use suzatary_base::repo_ids::RepoName;
use suzatary_io_access::http::{Http, Req, Ureq};
use suzatary_plan::measured::{Logged, Merge, Outcome, Run, Window};

/// Pages of one hundred a listing is read for before the reading is refused as cut short.
const PAGES: u32 = 30;
const PER_PAGE: usize = 100;
const DAY: i64 = 86_400;

/// Why an input could not be read.
#[derive(Debug, thiserror::Error)]
pub(super) enum Failed {
    #[error("GitHub could not be reached: {0}")]
    Unreached(String),
    #[error("GitHub answered {status} to {asked}")]
    Refused { status: u16, asked: &'static str },
    #[error("GitHub's answer to {asked} is not the shape this reads: {why}")]
    Undecoded { asked: &'static str, why: String },
    #[error("the window holds more than {} {asked}", PAGES as usize * PER_PAGE)]
    Cut { asked: &'static str },
    #[error("the log {path} could not be read: {why}")]
    NoLog { path: String, why: String },
    #[error("the log {path} has a line this does not read: {line:?}")]
    BadLine { path: String, line: String },
}

/// GitHub's REST API, read with one token.
pub(super) struct Github {
    http: Ureq,
    token: Secret,
}

#[derive(Deserialize)]
struct Pull {
    number: u64,
    merged_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Runs {
    workflow_runs: Vec<Workflow>,
}

#[derive(Deserialize)]
struct Workflow {
    head_sha: String,
    conclusion: Option<String>,
    created_at: DateTime<Utc>,
}

/// The API's address; a fixture build reads the test's server from the environment.
fn api() -> String {
    #[cfg(feature = "fixture")]
    if let Ok(base) = std::env::var("SUZATARY_GITHUB_API") {
        return base;
    }
    "https://api.github.com".to_owned()
}

impl Github {
    pub(super) fn new(token: Secret) -> Self {
        Self {
            http: Ureq::new(),
            token,
        }
    }

    fn page(&self, url: &str, asked: &'static str) -> Result<Vec<u8>, Failed> {
        let answer = self
            .http
            .send(
                Req::get(url)
                    .bearer(&self.token)
                    .header("Accept", "application/vnd.github+json")
                    .header("User-Agent", "suzatary-measure"),
            )
            .map_err(|failed| Failed::Unreached(failed.to_string()))?;
        match answer.status {
            200 => Ok(answer.body),
            status => Err(Failed::Refused { status, asked }),
        }
    }

    /// The pull requests merged in `window`, newest update first, read until a page holds none
    /// updated inside it: a merge is an update.
    pub(super) fn merges(&self, repo: &RepoName, window: Window) -> Result<Vec<Merge>, Failed> {
        let asked = "the pull request listing";
        let start = window.end - i64::from(window.days) * DAY;
        let mut merges = Vec::new();
        for page in 1..=PAGES {
            let body = self.page(
                &format!(
                    "{}/repos/{repo}/pulls?state=closed&sort=updated&direction=desc&per_page={PER_PAGE}&page={page}",
                    api()
                ),
                asked,
            )?;
            let pulls: Vec<Pull> = decoded(&body, asked)?;
            merges.extend(pulls.iter().filter_map(|pull| {
                Some(Merge {
                    number: pull.number,
                    at: pull.merged_at?.timestamp(),
                })
            }));
            if pulls.iter().all(|pull| pull.updated_at.timestamp() < start) {
                return Ok(merges);
            }
        }
        Err(Failed::Cut { asked })
    }

    /// The workflow runs created in `window`.
    pub(super) fn runs(&self, repo: &RepoName, window: Window) -> Result<Vec<Run>, Failed> {
        let asked = "the workflow run listing";
        let since = DateTime::from_timestamp(window.end - i64::from(window.days) * DAY, 0)
            .map(|at| at.format("%Y-%m-%d").to_string())
            .unwrap_or_default();
        let mut runs = Vec::new();
        for page in 1..=PAGES {
            let body = self.page(
                &format!(
                    "{}/repos/{repo}/actions/runs?per_page={PER_PAGE}&created=%3E%3D{since}&page={page}",
                    api()
                ),
                asked,
            )?;
            let listed: Runs = decoded(&body, asked)?;
            let last = listed.workflow_runs.len() < PER_PAGE;
            runs.extend(listed.workflow_runs.into_iter().map(|run| Run {
                sha: run.head_sha,
                at: run.created_at.timestamp(),
                outcome: match run.conclusion.as_deref() {
                    Some("success") => Outcome::Green,
                    Some("failure") => Outcome::Red,
                    _ => Outcome::Unfinished,
                },
            }));
            if last {
                return Ok(runs);
            }
        }
        Err(Failed::Cut { asked })
    }
}

fn decoded<T: serde::de::DeserializeOwned>(body: &[u8], asked: &'static str) -> Result<T, Failed> {
    serde_json::from_slice(body).map_err(|why| Failed::Undecoded {
        asked,
        why: why.to_string(),
    })
}

/// The lines of the log at `path` whose second word is `word`, as `<rfc3339> <word> <number>`;
/// a line of another word is another reading's, and a line of no shape is refused.
pub(super) fn log(path: &Path, word: &str) -> Result<Vec<Logged>, Failed> {
    let shown = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|why| Failed::NoLog {
        path: shown.clone(),
        why: why.to_string(),
    })?;
    let bad = |line: &str| Failed::BadLine {
        path: shown.clone(),
        line: line.to_owned(),
    };
    let mut lines = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let mut fields = line.split_whitespace();
        let (Some(at), Some(said)) = (fields.next(), fields.next()) else {
            return Err(bad(line));
        };
        if said != word {
            continue;
        }
        let at = DateTime::parse_from_rfc3339(at).map_err(|_| bad(line))?;
        let number = fields
            .next()
            .and_then(|number| number.parse().ok())
            .ok_or_else(|| bad(line))?;
        lines.push(Logged {
            number,
            at: at.timestamp(),
        });
    }
    Ok(lines)
}
