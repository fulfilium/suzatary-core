//! The repositories a deployment declares, and a patch to one of them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::repositories::RepoFailure;
use suzatary_base::repo_ids::{Owner, Owners, RepoName, RepoNameError};

/// The most a patch may be: what a person reads on a phone before tapping.
pub(crate) const MAX_PATCH_BYTES: usize = 64 * 1024;

/// The most a public patch and its message may be after words not the owner's: a screenful.
pub const MAX_SHOWN_BYTES: usize = 4 * 1024;

/// A unified diff of text files, bounded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Patch(String);

impl Patch {
    /// The diff, exactly as the card shows it and `git apply` reads it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Every file the diff touches, from its `+++`/`---` lines, in order and
    /// once each.
    #[must_use]
    pub fn files(&self) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        for line in self.0.lines() {
            let named = line
                .strip_prefix("+++ b/")
                .or_else(|| line.strip_prefix("--- a/"));
            if let Some(name) = named {
                let name = name.trim_end().to_owned();
                if !files.contains(&name) {
                    files.push(name);
                }
            }
        }
        files
    }
}

impl TryFrom<String> for Patch {
    type Error = RepoNameError;
    fn try_from(mut text: String) -> Result<Self, Self::Error> {
        if text.trim().is_empty() {
            return Err(RepoNameError::Patch("the patch is empty".to_owned()));
        }
        if text.len() > MAX_PATCH_BYTES {
            return Err(RepoNameError::Patch(format!(
                "the patch is {} bytes; at most {MAX_PATCH_BYTES} is one a person can read before tapping",
                text.len()
            )));
        }
        if !text.lines().any(|line| line.starts_with("+++ ")) {
            return Err(RepoNameError::Patch(
                "a patch is a unified diff, with ---/+++ file lines and @@ hunks".to_owned(),
            ));
        }
        if text.contains("GIT binary patch") || text.lines().any(|l| l.starts_with("Binary files "))
        {
            return Err(RepoNameError::Patch(
                "a patch changes text files only; a binary file cannot be shown on a card"
                    .to_owned(),
            ));
        }
        if !text.ends_with('\n') {
            text.push('\n');
        }
        Ok(Self(text))
    }
}

impl From<Patch> for String {
    fn from(patch: Patch) -> Self {
        patch.0
    }
}

/// The token for `[[secretary.repos]]` alone: their reads, and a tapped patch's push and pull
/// request.
pub const TOKEN: &str = "SUZATARY_REPOS_TOKEN";

/// Who can read a repository once something is pushed to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    /// Anyone.
    Public,
    /// Only who the owner has let in.
    Private,
}

impl Visibility {
    /// Every visibility.
    pub const ALL: [Visibility; 2] = [Visibility::Public, Visibility::Private];

    /// Its word on the wire and in an inbox act.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Visibility::Public => "public",
            Visibility::Private => "private",
        }
    }

    /// What a card says about pushing here.
    #[must_use]
    pub fn sentence(self) -> &'static str {
        match self {
            Visibility::Public => "public: anyone can read this once it is pushed",
            Visibility::Private => "private",
        }
    }
}

/// Its word on the wire.
impl fmt::Display for Visibility {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One repository the token can reach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoRow {
    /// `owner/name`.
    pub repo: RepoName,
    /// Who can read it.
    pub visibility: Visibility,
    /// The branch a push lands on unless the instance says otherwise.
    pub default_branch: String,
    /// GitHub's one line about it, "" when it has none.
    pub description: String,
}

/// What the instance file says about one repository.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RepoTarget {
    /// A shell command run in the patched tree before anything is committed;
    /// a nonzero exit refuses the push with its output. `None` runs nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    /// That a patch may be pushed here though the repository is public; absent, it takes none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub public: bool,
}

/// The repositories the secretary may reach; any other is refused by name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Declared(BTreeMap<RepoName, RepoTarget>);

impl Declared {
    /// The list, each repository once.
    ///
    /// # Errors
    /// [`RepoNameError::Twice`].
    pub fn new(
        entries: impl IntoIterator<Item = (RepoName, RepoTarget)>,
    ) -> Result<Self, RepoNameError> {
        let mut declared = BTreeMap::new();
        for (repo, target) in entries {
            if declared.contains_key(&repo) {
                return Err(RepoNameError::Twice(repo.to_string()));
            }
            declared.insert(repo, target);
        }
        Ok(Self(declared))
    }

    /// The list with `repo` reachable too, with no check unless it already had one.
    #[must_use]
    pub fn with(self, repo: RepoName) -> Self {
        let mut declared = self.0;
        declared.entry(repo).or_default();
        Self(declared)
    }

    /// Every account a declared repository is in.
    fn owners(&self) -> BTreeSet<&Owner> {
        self.0.keys().map(RepoName::owner).collect()
    }

    /// What the instance file says about `repo`, or `None`: not declared, so not reachable.
    #[must_use]
    pub fn target(&self, repo: &RepoName) -> Option<&RepoTarget> {
        self.0.get(repo)
    }

    /// Whether a patch may be pushed to `repo`: declared, and if public, `public = true`.
    ///
    /// # Errors
    /// [`RepoFailure::Unknown`] or [`RepoFailure::Public`].
    pub fn pushable(&self, repo: &RepoName, visibility: Visibility) -> Result<(), RepoFailure> {
        let target = self
            .target(repo)
            .ok_or_else(|| RepoFailure::Unknown(repo.to_string()))?;
        match visibility {
            Visibility::Public if !target.public => Err(RepoFailure::Public(repo.to_string())),
            Visibility::Public | Visibility::Private => Ok(()),
        }
    }

    /// Every declared repository with its target, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&RepoName, &RepoTarget)> {
        self.0.iter()
    }
}

/// Which accounts the declared repositories may be in, and so which the token may write to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grant {
    /// No `[github] accounts`: one account, whichever the repositories name.
    One,
    /// `[github] accounts`: each listed account and no other, each one in use.
    Listed(Owners),
}

impl Grant {
    /// `declared` as this grant allows it.
    ///
    /// # Errors
    /// [`RepoNameError::Accounts`] under [`Grant::One`] when the repositories name two accounts
    /// or more; under [`Grant::Listed`], [`RepoNameError::Unlisted`] naming each account not
    /// listed, else [`RepoNameError::Unused`] naming each listed account no repository is in.
    pub fn admits(&self, declared: Declared) -> Result<Declared, RepoNameError> {
        let owners = declared.owners();
        match self {
            Grant::One if owners.len() > 1 => Err(RepoNameError::Accounts(
                owners.into_iter().cloned().collect(),
            )),
            Grant::One => Ok(declared),
            Grant::Listed(listed) => {
                let unlisted: Vec<Owner> = owners
                    .iter()
                    .filter(|owner| !listed.contains(owner))
                    .map(|owner| (*owner).clone())
                    .collect();
                let unused: Vec<Owner> = listed
                    .iter()
                    .filter(|owner| !owners.contains(owner))
                    .cloned()
                    .collect();
                if !unlisted.is_empty() {
                    Err(RepoNameError::Unlisted(unlisted))
                } else if !unused.is_empty() {
                    Err(RepoNameError::Unused(unused))
                } else {
                    Ok(declared)
                }
            }
        }
    }
}

// The literal of each is its text, as an inbox act stores it.
prodrome_data::text_literal!(
    Patch => |patch| String::from(patch.clone()),
);
prodrome_data::word_literal!(Visibility: Visibility::ALL => |visibility| visibility.as_str());

#[cfg(test)]
mod tests {
    use super::*;

    /// `rename_all` spells the generated `Visibility`, so serde's words are checked against
    /// `ALL`'s.
    #[test]
    fn a_visibilitys_serde_word_is_its_literals() {
        suzatary_base::words::assert_serde_words(&Visibility::ALL, |visibility| {
            visibility.as_str()
        });
    }

    fn named(text: &str) -> RepoName {
        text.parse().expect("a name")
    }

    /// A private repository a deployment declares takes a patch; a public one only where its
    /// entry says `public = true`; an undeclared one never.
    #[test]
    fn a_public_repository_is_pushable_only_where_its_entry_says_so() {
        let flagged = RepoTarget {
            public: true,
            ..RepoTarget::default()
        };
        let declared = Declared::new([
            (named("ada/notes"), RepoTarget::default()),
            (named("ada/site"), flagged),
        ])
        .expect("a list");
        assert_eq!(
            declared.pushable(&named("ada/notes"), Visibility::Private),
            Ok(())
        );
        assert_eq!(
            declared.pushable(&named("ada/notes"), Visibility::Public),
            Err(RepoFailure::Public("ada/notes".to_owned()))
        );
        assert_eq!(
            declared.pushable(&named("ada/site"), Visibility::Public),
            Ok(())
        );
        assert_eq!(
            declared.pushable(&named("ada/other"), Visibility::Private),
            Err(RepoFailure::Unknown("ada/other".to_owned()))
        );
    }

    fn declaring(names: &[&str]) -> Declared {
        Declared::new(
            names
                .iter()
                .map(|name| (named(name), RepoTarget::default())),
        )
        .expect("a list")
    }

    fn listed(names: &[&str]) -> Grant {
        Grant::Listed(
            Owners::try_from(
                names
                    .iter()
                    .map(|name| Owner::try_from((*name).to_owned()).expect("an account"))
                    .collect::<Vec<_>>(),
            )
            .expect("a list"),
        )
    }

    fn owners(names: &[&str]) -> Vec<Owner> {
        names
            .iter()
            .map(|name| Owner::try_from((*name).to_owned()).expect("an account"))
            .collect()
    }

    #[test]
    fn the_declared_list_is_closed_and_each_repository_once() {
        let declared = declaring(&["ada/cv", "ada/site"]);
        assert!(declared.target(&named("ada/cv")).is_some());
        assert!(declared.target(&named("ada/other")).is_none());
        assert_eq!(declared.clone().with(named("ada/cv")), declared);
        assert!(matches!(
            Declared::new([
                (named("ada/cv"), RepoTarget::default()),
                (named("ada/cv"), RepoTarget::default()),
            ]),
            Err(RepoNameError::Twice(_))
        ));
    }

    /// The security boundary: a model names repositories, and only the person's declaration
    /// says which accounts a push may reach. Without `[github] accounts` that is one account.
    #[test]
    fn without_a_list_the_repositories_are_in_one_account() {
        let one = declaring(&["ada/cv", "ada/site"]);
        assert_eq!(Grant::One.admits(one.clone()), Ok(one));
        assert_eq!(
            Grant::One.admits(declaring(&["ada/cv", "example-org/app"])),
            Err(RepoNameError::Accounts(owners(&["ada", "example-org"])))
        );
        assert_eq!(
            Grant::One.admits(Declared::default()),
            Ok(Declared::default())
        );
    }

    #[test]
    fn a_list_admits_its_accounts_and_names_each_other() {
        let two = declaring(&["example-org/app", "ada/site", "ada/cv"]);
        let grant = listed(&["ada", "example-org"]);
        assert_eq!(grant.admits(two.clone()), Ok(two));
        assert_eq!(
            grant.admits(declaring(&["ada/cv", "example-org/app", "elsewhere/x"])),
            Err(RepoNameError::Unlisted(owners(&["elsewhere"])))
        );
        assert_eq!(
            grant.admits(declaring(&["ada/cv"])),
            Err(RepoNameError::Unused(owners(&["example-org"])))
        );
    }

    #[test]
    fn a_patch_is_bounded_text_and_names_its_files() {
        let diff = "--- a/cv.typ\n+++ b/cv.typ\n@@ -1 +1 @@\n-old\n+new";
        let patch = Patch::try_from(diff.to_owned()).expect("a diff");
        assert!(patch.as_str().ends_with('\n'));
        assert_eq!(patch.files(), vec!["cv.typ"]);
        assert!(Patch::try_from("just words".to_owned()).is_err());
        assert!(Patch::try_from(format!("{diff}\nGIT binary patch\n")).is_err());
        assert!(Patch::try_from(format!("{diff}\n{}", "+x\n".repeat(MAX_PATCH_BYTES))).is_err());
    }
}
