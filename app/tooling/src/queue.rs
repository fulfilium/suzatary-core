//! What core's merge queue holds, parsed once from GitHub's answer to [`QUERY`].

use crate::oid::Oid;
use crate::{Error, outcome::Outcome};
use serde::Deserialize;

/// The queue's units, front first: the entries whose merge groups GitHub has built, a native
/// stack of pull requests as one unit, since a stack enters and leaves the queue as one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Queue {
    pub(crate) units: Vec<Unit>,
}

/// One pull request, or a stack of them, bottom first.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Unit {
    pub(crate) prs: Vec<u32>,
    /// The merge group's head of the unit's top entry: the base with every entry ahead merged in.
    pub(crate) head: Head,
    pub(crate) admission: Admission,
}

/// A merge group's head commit, under `gh-readonly-queue/<base>/`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Head {
    pub(crate) commit: Oid,
    pub(crate) tree: Oid,
    /// Its branch's name below `gh-readonly-queue/<base>/`.
    pub(crate) branch: String,
    pub(crate) posted: Posted,
}

/// Whether the maintainer admitted at a terminal on the box (`train admit`) the head commit of
/// every pull request of a unit, as it stands. The box runs no head at or behind a unit that is
/// not.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Admission {
    /// Below `Admitted`: a stack is admitted when each of its entries is.
    Unadmitted,
    Admitted,
}

/// The status [`CONTEXT`] a head carries, by GitHub's `StatusState`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Posted {
    Nothing,
    /// `PENDING` or `EXPECTED`, which the box never posts.
    Pending,
    /// `SUCCESS`; `FAILURE` or `ERROR`.
    Done(Outcome),
}

/// The branch the queue merges into.
pub(crate) const BASE: &str = "master";
/// The commit status the box posts.
pub(crate) const CONTEXT: &str = "live";

/// GitHub's word for a status of `outcome`.
#[must_use]
pub(crate) fn state(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Green => "success",
        Outcome::Red => "failure",
    }
}

/// The one read of a poll: the queue's heads, its entries in order with each pull request's head
/// commit, and the statuses on each head, one page of each, for `gh api graphql -F owner=… -F
/// name=…`.
pub(crate) const QUERY: &str = r#"query($owner: String!, $name: String!) {
  repository(owner: $owner, name: $name) {
    refs(refPrefix: "refs/heads/gh-readonly-queue/master/", first: 100) {
      pageInfo { hasNextPage }
      nodes { name target { oid } }
    }
    mergeQueue(branch: "master") {
      entries(first: 100) {
        pageInfo { hasNextPage }
        nodes {
          position
          headCommit { oid tree { oid } status { contexts { context state } } }
          pullRequest { number headRefName headRefOid baseRefName }
        }
      }
    }
  }
}"#;

#[derive(Deserialize)]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    repository: Repository,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    refs: Nodes<Ref>,
    merge_queue: Option<MergeQueue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Nodes<T> {
    page_info: PageInfo,
    nodes: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
}

#[derive(Deserialize)]
struct Ref {
    name: String,
    target: Named,
}

#[derive(Deserialize)]
struct Named {
    oid: String,
}

#[derive(Deserialize)]
struct MergeQueue {
    entries: Nodes<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    position: u32,
    head_commit: Option<Commit>,
    pull_request: PullRequest,
}

#[derive(Deserialize)]
struct Commit {
    oid: String,
    tree: Named,
    status: Option<Status>,
}

#[derive(Deserialize)]
struct Status {
    contexts: Vec<Context>,
}

#[derive(Deserialize)]
struct Context {
    context: String,
    state: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullRequest {
    number: u32,
    head_ref_name: String,
    head_ref_oid: String,
    base_ref_name: String,
}

impl Queue {
    /// GitHub's answer to [`QUERY`], `admitted` saying whether the maintainer admitted a pull
    /// request's head commit. An entry is built when a branch of the queue names its head commit;
    /// the units end at the first entry that is not, since the queue builds front first. An answer
    /// with a second page is refused, since a branch on it would read as an unbuilt entry; so is a
    /// status state GitHub does not document.
    pub(crate) fn parse(answer: &str, admitted: impl Fn(&Oid) -> bool) -> Result<Queue, Error> {
        let answer: Answer = serde_json::from_str(answer)
            .map_err(|e| Error::Malformed(format!("the merge queue's answer: {e}")))?;
        let repository = answer.data.repository;
        let whole = |page: &PageInfo, of: &str| {
            if page.has_next_page {
                Err(Error::Malformed(format!(
                    "the merge queue's answer holds more {of} than one page"
                )))
            } else {
                Ok(())
            }
        };
        whole(&repository.refs.page_info, "queue branches")?;
        let mut entries = match repository.merge_queue {
            None => Vec::new(),
            Some(queue) => {
                whole(&queue.entries.page_info, "entries")?;
                queue.entries.nodes
            }
        };
        entries.sort_by_key(|entry| entry.position);
        let branches = repository.refs.nodes;
        let mut units: Vec<Unit> = Vec::new();
        let mut below: Option<String> = None;
        for entry in entries {
            let pr = entry.pull_request;
            let Some(commit) = entry.head_commit else {
                break;
            };
            let Some(branch) = branches.iter().find(|b| b.target.oid == commit.oid) else {
                break;
            };
            let head = Head {
                commit: Oid::parse(&commit.oid)?,
                tree: Oid::parse(&commit.tree.oid)?,
                branch: branch.name.clone(),
                posted: posted(commit.status.map_or_else(Vec::new, |s| s.contexts))?,
            };
            let admission = if admitted(&Oid::parse(&pr.head_ref_oid)?) {
                Admission::Admitted
            } else {
                Admission::Unadmitted
            };
            match units.last_mut() {
                Some(unit) if below.as_deref() == Some(pr.base_ref_name.as_str()) => {
                    unit.prs.push(pr.number);
                    unit.head = head;
                    unit.admission = unit.admission.min(admission);
                }
                Some(_) | None => units.push(Unit {
                    prs: vec![pr.number],
                    head,
                    admission,
                }),
            }
            below = Some(pr.head_ref_name);
        }
        Ok(Queue { units })
    }
}

/// The status [`CONTEXT`] among `contexts`.
fn posted(contexts: Vec<Context>) -> Result<Posted, Error> {
    let state = contexts
        .into_iter()
        .find(|c| c.context == CONTEXT)
        .map(|c| c.state);
    Ok(match state.as_deref() {
        None => Posted::Nothing,
        Some("SUCCESS") => Posted::Done(Outcome::Green),
        Some("FAILURE" | "ERROR") => Posted::Done(Outcome::Red),
        Some("PENDING" | "EXPECTED") => Posted::Pending,
        Some(other) => {
            return Err(Error::Malformed(format!(
                "the merge queue's answer holds the status state {other:?}, which GitHub does \
                 not document"
            )));
        }
    })
}
