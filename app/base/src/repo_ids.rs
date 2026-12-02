//! Every name comes from a model that reads attacker-controlled mail and becomes a `git`
//! argument, so each constructor refuses an option or a path outside the repository.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RepoNameError {
    #[error("a repository is owner/name, letters, digits, '-', '_' and '.', got {0:?}")]
    Repository(String),
    #[error("a path is relative, inside the repository and without '..', got {0:?}")]
    Path(String),
    #[error("a commit is forty lowercase hex digits, got {0:?}")]
    Commit(String),
    /// Not a branch, tag or commit name, or one `git` could read as an expression.
    #[error(
        "a revision is a branch, a tag or a commit: letters, digits, '-', '_', '.' and '/', \
         got {0:?}"
    )]
    Rev(String),
    /// Empty, too large, not a unified diff, or a binary change.
    #[error("{0}")]
    Patch(String),
    #[error("an account is letters, digits, '-', '_' and '.', got {0:?}")]
    Owner(String),
    #[error(
        "[github] accounts names at least one account; without [github], the repositories are in one account"
    )]
    NoOwner,
    /// No `[github] accounts`, and the repositories name more than one account.
    #[error(
        "the declared repositories name the accounts {}; list each one the token may write to \
         in [github] accounts",
        list(.0)
    )]
    Accounts(Vec<Owner>),
    #[error("the declared repositories name {}, which [github] accounts does not list", list(.0))]
    Unlisted(Vec<Owner>),
    #[error("[github] accounts lists {}, which no declared repository is in", list(.0))]
    Unused(Vec<Owner>),
    #[error("{0} is declared twice")]
    Twice(String),
}

fn list(owners: &[Owner]) -> String {
    owners
        .iter()
        .map(Owner::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

fn segment_ok(part: &str) -> bool {
    !part.is_empty()
        && part.len() <= 100
        && !part.starts_with('.')
        && !part.starts_with('-')
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// A GitHub account, a person's or an organization's: the `owner` of `owner/name`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Owner(String);

impl Owner {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Owner {
    type Error = RepoNameError;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        if segment_ok(&text) {
            Ok(Self(text))
        } else {
            Err(RepoNameError::Owner(text))
        }
    }
}

impl From<Owner> for String {
    fn from(owner: Owner) -> Self {
        owner.0
    }
}

impl fmt::Display for Owner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// `[github] accounts`: the accounts the repositories' token may write to, at least one, each
/// once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Owner>", into = "Vec<Owner>")]
pub struct Owners(BTreeSet<Owner>);

impl Owners {
    #[must_use]
    pub fn contains(&self, owner: &Owner) -> bool {
        self.0.contains(owner)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Owner> {
        self.0.iter()
    }
}

impl TryFrom<Vec<Owner>> for Owners {
    type Error = RepoNameError;
    fn try_from(listed: Vec<Owner>) -> Result<Self, Self::Error> {
        if listed.is_empty() {
            return Err(RepoNameError::NoOwner);
        }
        let mut owners = BTreeSet::new();
        for owner in listed {
            if owners.contains(&owner) {
                return Err(RepoNameError::Twice(owner.0));
            }
            owners.insert(owner);
        }
        Ok(Self(owners))
    }
}

impl From<Owners> for Vec<Owner> {
    fn from(owners: Owners) -> Self {
        owners.0.into_iter().collect()
    }
}

/// `owner/name`, as GitHub spells one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RepoName {
    owner: Owner,
    name: String,
}

impl RepoName {
    /// The account the repository is in.
    #[must_use]
    pub fn owner(&self) -> &Owner {
        &self.owner
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl TryFrom<String> for RepoName {
    type Error = RepoNameError;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<RepoName> for String {
    fn from(repo: RepoName) -> Self {
        repo.to_string()
    }
}

impl std::str::FromStr for RepoName {
    type Err = RepoNameError;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (owner, name) = text
            .split_once('/')
            .ok_or_else(|| RepoNameError::Repository(text.to_owned()))?;
        if !segment_ok(owner) || !segment_ok(name) || name.contains('/') {
            return Err(RepoNameError::Repository(text.to_owned()));
        }
        Ok(Self {
            owner: Owner(owner.to_owned()),
            name: name.to_owned(),
        })
    }
}

impl fmt::Display for RepoName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.owner, self.name)
    }
}

/// A path inside a repository, relative; `""` is the root.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RepoPath(String);

impl RepoPath {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RepoPath {
    type Error = RepoNameError;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        let trimmed = text.trim_end_matches('/');
        let refused = trimmed.len() > 400
            || trimmed.starts_with('/')
            || trimmed.starts_with('-')
            || trimmed.contains('\0')
            || trimmed.contains(':')
            || (!trimmed.is_empty()
                && trimmed
                    .split('/')
                    .any(|part| part.is_empty() || part == "." || part == ".."));
        if refused {
            return Err(RepoNameError::Path(text));
        }
        Ok(Self(trimmed.to_owned()))
    }
}

impl From<RepoPath> for String {
    fn from(path: RepoPath) -> Self {
        path.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CommitId(String);

impl CommitId {
    /// Forty hex digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The first twelve, for a card.
    #[must_use]
    pub fn short(&self) -> &str {
        &self.0[..12]
    }
}

impl TryFrom<String> for CommitId {
    type Error = RepoNameError;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text.len() == 40 && text.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) {
            Ok(Self(text))
        } else {
            Err(RepoNameError::Commit(text))
        }
    }
}

impl From<CommitId> for String {
    fn from(commit: CommitId) -> Self {
        commit.0
    }
}

/// A revision as the secretary names one: a branch, a tag or a commit id. Nothing `git` reads
/// as an expression (`^`, `~`, `:`, `@{`, `..`) or as an option can be one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rev(String);

impl Rev {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Rev {
    type Error = RepoNameError;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        let ok = !text.is_empty()
            && text.len() <= 200
            && text.split('/').all(|part| {
                !part.is_empty()
                    && !part.starts_with(['.', '-'])
                    && !part.contains("..")
                    && part
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            });
        if ok {
            Ok(Self(text))
        } else {
            Err(RepoNameError::Rev(text))
        }
    }
}

impl From<Rev> for String {
    fn from(rev: Rev) -> Self {
        rev.0
    }
}

impl From<CommitId> for Rev {
    fn from(commit: CommitId) -> Self {
        Self(commit.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_owner_and_name_and_nothing_git_reads_as_an_option() {
        let repo: RepoName = "bmabsout/resume_typst".parse().expect("parses");
        assert_eq!(repo.owner().as_str(), "bmabsout");
        assert_eq!(repo.to_string(), "bmabsout/resume_typst");
        for bad in [
            "bmabsout", "/x", "a/b/c", "-x/y", "a/..", "a/.git", "a b/c", "a/",
        ] {
            assert!(bad.parse::<RepoName>().is_err(), "{bad}");
        }
    }

    #[test]
    fn a_path_stays_inside_the_repository() {
        assert_eq!(
            RepoPath::try_from("cv.typ".to_owned())
                .expect("ok")
                .as_str(),
            "cv.typ"
        );
        assert_eq!(
            RepoPath::try_from(String::new()).expect("root").as_str(),
            ""
        );
        assert_eq!(
            RepoPath::try_from("docs/".to_owned())
                .expect("dir")
                .as_str(),
            "docs"
        );
        for bad in [
            "/etc/passwd",
            "../x",
            "a/../b",
            "a//b",
            "-n",
            "HEAD:x",
            "./a",
        ] {
            assert!(RepoPath::try_from(bad.to_owned()).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_revision_is_a_name_never_an_expression() {
        for good in ["main", "v1.2", "feature/cv-2026", &"a".repeat(40)] {
            assert!(Rev::try_from(good.to_owned()).is_ok(), "{good}");
        }
        for bad in [
            "", "-n", "main^", "main~1", "HEAD@{1}", "a..b", "a:b", "/main", "main/", "a//b",
            ".hidden", "a b",
        ] {
            assert!(Rev::try_from(bad.to_owned()).is_err(), "{bad}");
        }
        let commit = CommitId::try_from("b".repeat(40)).expect("a commit");
        assert_eq!(Rev::from(commit.clone()).as_str(), commit.as_str());
    }

    #[test]
    fn a_commit_is_a_full_id() {
        assert!(CommitId::try_from("a".repeat(40)).is_ok());
        assert!(CommitId::try_from("HEAD".to_owned()).is_err());
        assert!(CommitId::try_from("A".repeat(40)).is_err());
    }

    /// An empty `[github] accounts` says nothing a missing one does not, so it is refused.
    #[test]
    fn an_account_list_is_non_empty_and_each_once() {
        let owners = |names: &[&str]| {
            Owners::try_from(
                names
                    .iter()
                    .map(|name| Owner::try_from((*name).to_owned()))
                    .collect::<Result<Vec<_>, _>>()?,
            )
        };
        let read = owners(&["ada", "example-org"]).expect("two accounts");
        assert!(read.contains(&Owner::try_from("example-org".to_owned()).expect("a name")));
        assert_eq!(owners(&[]), Err(RepoNameError::NoOwner));
        assert_eq!(
            owners(&["ada", "ada"]),
            Err(RepoNameError::Twice("ada".to_owned()))
        );
        assert!(matches!(owners(&["a/b"]), Err(RepoNameError::Owner(_))));
    }
}
