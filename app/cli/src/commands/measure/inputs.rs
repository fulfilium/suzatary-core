//! What a measure reads: the repository's public GitHub listings and the deploy log, decoded into
//! the plan's inputs.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use suzatary_base::repo_ids::RepoName;
use suzatary_io_access::http::{Http, Req, Ureq};
use suzatary_plan::measured::{
    Comment, Commit, Commits, DRAFT_RUN, Event, Logged, Merge, Outcome, Run, Window,
};

/// Pages of one hundred a listing is read for before the reading is refused as cut short.
const PAGES: u32 = 30;
const PER_PAGE: usize = 100;
const DAY: i64 = 86_400;

/// Days before a window that the commit and comment listings start, for the pull requests that
/// merged early in it.
const LEAD: i64 = 2;

/// Why an input could not be read.
#[derive(Debug, Clone, thiserror::Error)]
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

/// GitHub's REST API, read with no token, which allows 60 requests an hour. A listing is fetched
/// once: a later call gets the first answer, so the widest window must ask first.
pub(super) struct Github {
    http: Ureq,
    listed: BTreeMap<String, Result<Vec<Value>, Failed>>,
}

/// One listing: its address without a page, the field of the answer that holds the items if it
/// is not the answer itself, and its name in an error.
struct Listing {
    path: String,
    field: Option<&'static str>,
    asked: &'static str,
}

#[derive(Deserialize)]
struct Pull {
    number: u64,
    merged_at: Option<DateTime<Utc>>,
    merge_commit_sha: Option<String>,
}

#[derive(Deserialize)]
struct Listed {
    sha: String,
    parents: Vec<Parent>,
    commit: Authored,
}

#[derive(Deserialize)]
struct Parent {
    sha: String,
}

#[derive(Deserialize)]
struct Authored {
    author: Signed,
}

#[derive(Deserialize)]
struct Signed {
    date: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Said {
    issue_url: String,
    created_at: DateTime<Utc>,
    body: Option<String>,
}

#[derive(Deserialize)]
struct Workflow {
    id: u64,
    display_title: String,
    head_sha: String,
    event: String,
    conclusion: Option<String>,
    run_attempt: u32,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

/// The API's address; a fixture build reads the test's server from the environment.
fn api() -> String {
    #[cfg(feature = "fixture")]
    if let Ok(base) = std::env::var("SUZATARY_GITHUB_API") {
        return base;
    }
    "https://api.github.com".to_owned()
}

/// The instant `days` before `window.end`, as a query spells it.
fn since(window: Window, days: i64) -> String {
    DateTime::from_timestamp(window.end - (i64::from(window.days) + days) * DAY, 0)
        .map(|at| at.to_rfc3339_opts(SecondsFormat::Secs, true))
        .unwrap_or_default()
}

fn start(window: Window) -> i64 {
    window.end - i64::from(window.days) * DAY
}

/// Whether an item's instant at `field` is before `start`.
fn older(item: &Value, field: &str, start: i64) -> bool {
    (item.get(field).and_then(Value::as_str))
        .and_then(|at| DateTime::parse_from_rfc3339(at).ok())
        .is_some_and(|at| at.timestamp() < start)
}

impl Github {
    pub(super) fn new() -> Self {
        Self {
            http: Ureq::new(),
            listed: BTreeMap::new(),
        }
    }

    fn page(&self, url: &str, asked: &'static str) -> Result<Vec<u8>, Failed> {
        let answer = self
            .http
            .send(
                Req::get(url)
                    .header("Accept", "application/vnd.github+json")
                    .header("User-Agent", "suzatary-measure"),
            )
            .map_err(|failed| Failed::Unreached(failed.to_string()))?;
        match answer.status {
            200 => Ok(answer.body),
            status => Err(Failed::Refused { status, asked }),
        }
    }

    /// The items of every page of `listing`, up to a short page or one that `past` accepts.
    fn pages(
        &self,
        listing: &Listing,
        query: &str,
        past: impl Fn(&[Value]) -> bool,
    ) -> Result<Vec<Value>, Failed> {
        let Listing { path, field, asked } = listing;
        let mut items = Vec::new();
        for page in 1..=PAGES {
            let url = format!(
                "{}/repos/{path}{query}&per_page={PER_PAGE}&page={page}",
                api()
            );
            let mut answer: Value = decoded(&self.page(&url, asked)?, asked)?;
            if let Some(field) = field {
                answer = answer[*field].take();
            }
            let listed: Vec<Value> =
                serde_json::from_value(answer).map_err(|why| Failed::Undecoded {
                    asked,
                    why: why.to_string(),
                })?;
            let last = listed.len() < PER_PAGE || past(&listed);
            items.extend(listed);
            if last {
                return Ok(items);
            }
        }
        Err(Failed::Cut { asked })
    }

    fn list<T: DeserializeOwned>(
        &mut self,
        listing: &Listing,
        query: &str,
        past: impl Fn(&[Value]) -> bool,
    ) -> Result<Vec<T>, Failed> {
        let items = if let Some(items) = self.listed.get(&listing.path) {
            items.clone()
        } else {
            let items = self.pages(listing, query, past);
            self.listed.insert(listing.path.clone(), items.clone());
            items
        }?;
        items
            .into_iter()
            .map(|item| {
                serde_json::from_value(item).map_err(|why| Failed::Undecoded {
                    asked: listing.asked,
                    why: why.to_string(),
                })
            })
            .collect()
    }

    /// The merged pull requests, newest update first, read until a page holds none updated in
    /// `window`: a merge is an update.
    pub(super) fn merges(&mut self, repo: &RepoName, window: Window) -> Result<Vec<Merge>, Failed> {
        let start = start(window);
        let pulls: Vec<Pull> = self.list(
            &Listing {
                path: format!("{repo}/pulls"),
                field: None,
                asked: "the pull request listing",
            },
            "?state=closed&sort=updated&direction=desc",
            |page| page.iter().all(|pull| older(pull, "updated_at", start)),
        )?;
        // By number: a pull request updated between two pages is listed twice.
        let merges: BTreeMap<u64, Merge> = (pulls.into_iter())
            .filter_map(|pull| {
                let merge = Merge {
                    number: pull.number,
                    at: pull.merged_at?.timestamp(),
                    commit: pull.merge_commit_sha?,
                };
                Some((merge.number, merge))
            })
            .collect();
        Ok(merges.into_values().collect())
    }

    /// The commits of the default branch committed since shortly before `window`.
    pub(super) fn commits(&mut self, repo: &RepoName, window: Window) -> Result<Commits, Failed> {
        let listed: Vec<Listed> = self.list(
            &Listing {
                path: format!("{repo}/commits"),
                field: None,
                asked: "the commit listing",
            },
            &format!("?since={}", since(window, LEAD)),
            |_| false,
        )?;
        Ok((listed.into_iter())
            .map(|listed| {
                let commit = Commit {
                    parents: listed
                        .parents
                        .into_iter()
                        .map(|parent| parent.sha)
                        .collect(),
                    at: listed.commit.author.date.timestamp(),
                };
                (listed.sha, commit)
            })
            .collect())
    }

    /// The comments on issues and pull requests updated since shortly before `window`.
    pub(super) fn comments(
        &mut self,
        repo: &RepoName,
        window: Window,
    ) -> Result<Vec<Comment>, Failed> {
        let asked = "the comment listing";
        let said: Vec<Said> = self.list(
            &Listing {
                path: format!("{repo}/issues/comments"),
                field: None,
                asked,
            },
            &format!("?since={}", since(window, LEAD)),
            |_| false,
        )?;
        said.into_iter()
            .map(|said| {
                let number = (said.issue_url.rsplit('/').next())
                    .and_then(|number| number.parse().ok())
                    .ok_or_else(|| Failed::Undecoded {
                        asked,
                        why: format!("no number ends {:?}", said.issue_url),
                    })?;
                Ok(Comment {
                    number,
                    at: said.created_at.timestamp(),
                    body: said.body.unwrap_or_default(),
                })
            })
            .collect()
    }

    /// The whole runs of the workflow in the file `workflow`, newest first, read until a page
    /// holds none created in `window`. A `created` filter would stop at 1000 runs without saying so.
    pub(super) fn runs(
        &mut self,
        repo: &RepoName,
        workflow: &str,
        window: Window,
    ) -> Result<Vec<Run>, Failed> {
        let start = start(window);
        let listed: Vec<Workflow> = self.list(
            &Listing {
                path: format!("{repo}/actions/workflows/{workflow}/runs"),
                field: Some("workflow_runs"),
                asked: "the workflow run listing",
            },
            "?exclude_pull_requests=true",
            |page| page.iter().all(|run| older(run, "created_at", start)),
        )?;
        // By id: a run that starts between two pages shifts one onto the next.
        let runs: BTreeMap<u64, Run> = (listed.into_iter())
            .filter(|run| !run.display_title.starts_with(DRAFT_RUN))
            .map(|run| {
                let outcome = match run.conclusion.as_deref() {
                    Some("success") => Outcome::Green {
                        ended: run.updated_at.timestamp(),
                        attempts: run.run_attempt,
                    },
                    Some("failure") => Outcome::Red,
                    _ => Outcome::Unfinished,
                };
                let event = match run.event.as_str() {
                    "pull_request" => Event::PullRequest,
                    "schedule" => Event::Schedule,
                    _ => Event::Other,
                };
                let at = run.created_at.timestamp();
                let sha = run.head_sha;
                (
                    run.id,
                    Run {
                        sha,
                        at,
                        event,
                        outcome,
                    },
                )
            })
            .collect();
        Ok(runs.into_values().collect())
    }
}

fn decoded<T: DeserializeOwned>(body: &[u8], asked: &'static str) -> Result<T, Failed> {
    serde_json::from_slice(body).map_err(|why| Failed::Undecoded {
        asked,
        why: why.to_string(),
    })
}

/// The lines of the deploy log at `path`, each `<rfc3339> live <number>`.
pub(super) fn live_log(path: &Path) -> Result<Vec<Logged>, Failed> {
    let shown = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|why| Failed::NoLog {
        path: shown.clone(),
        why: why.to_string(),
    })?;
    (text.lines().filter(|line| !line.trim().is_empty()))
        .map(|line| {
            let mut fields = line.split_whitespace();
            let mut read = || {
                let at = DateTime::parse_from_rfc3339(fields.next()?).ok()?;
                let number = fields
                    .next()
                    .filter(|word| *word == "live")
                    .and(fields.next())?;
                Some(Logged {
                    number: number.parse().ok()?,
                    at: at.timestamp(),
                })
            };
            read().ok_or_else(|| Failed::BadLine {
                path: shown.clone(),
                line: line.to_owned(),
            })
        })
        .collect()
}
