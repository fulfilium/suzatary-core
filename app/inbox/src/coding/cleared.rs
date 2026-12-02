//! A task the box may send to the `[coding]` routine: the session it starts pushes to one
//! repository, and when anyone can read that repository the task names nothing the deployment
//! keeps private.

use std::fmt;
use std::num::NonZeroUsize;

use suzatary_base::repo_ids::RepoName;
use suzatary_held::leak::Matcher;
use suzatary_services::repos::Visibility;

use super::Task;

/// A [`Task`] cleared for the `[coding]` repository, built only by [`Cleared::of`]: the
/// repository is private, or the deployment's matcher finds nothing in the task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleared(Task);

/// Why a task was not cleared. Its words name no term, so a screen or a log may show them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Withheld {
    /// The repository's visibility could not be read, so it counts as public.
    Unread { repo: RepoName, why: String },
    /// The repository is public and the deployment's private terms could not be read.
    Unlisted { repo: RepoName, why: String },
    /// The repository is public and this many lines of the task name what the deployment keeps
    /// private.
    Named { repo: RepoName, lines: NonZeroUsize },
}

impl Cleared {
    /// `task` cleared for `repo`, whose visibility was read as `visibility` (`Err` says why it
    /// could not be). `matcher` is asked only for a public repository; `Err` says why the
    /// deployment's terms could not be read.
    ///
    /// # Errors
    /// [`Withheld`].
    pub fn of(
        repo: &RepoName,
        task: &Task,
        visibility: Result<Visibility, String>,
        matcher: impl FnOnce() -> Result<Matcher, String>,
    ) -> Result<Self, Withheld> {
        let repo = repo.clone();
        match visibility {
            Ok(Visibility::Private) => Ok(Self(task.clone())),
            Err(why) => Err(Withheld::Unread { repo, why }),
            Ok(Visibility::Public) => {
                let matcher = matcher().map_err(|why| Withheld::Unlisted {
                    repo: repo.clone(),
                    why,
                })?;
                match NonZeroUsize::new(matcher.hits(task.as_str()).len()) {
                    None => Ok(Self(task.clone())),
                    Some(lines) => Err(Withheld::Named { repo, lines }),
                }
            }
        }
    }

    #[must_use]
    pub fn task(&self) -> &Task {
        &self.0
    }
}

impl fmt::Display for Withheld {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Withheld::Unread { repo, why } => write!(
                f,
                "the visibility of {repo} could not be read ({why}), so it counts as public and \
                 the task was not checked; nothing was started"
            ),
            Withheld::Unlisted { repo, why } => write!(
                f,
                "{repo} is public, and this deployment's private terms could not be read \
                 ({why}); nothing was started"
            ),
            Withheld::Named { repo, lines } => write!(
                f,
                "{repo} is public, and {lines} line(s) of the task name what this deployment \
                 keeps private; nothing was started. Ask again without those words"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use suzatary_held::leak::Scope;

    fn repo() -> RepoName {
        "owner/site".parse().expect("a repository")
    }

    fn task(text: &str) -> Task {
        Task::try_from(text.to_owned()).expect("a task")
    }

    fn terms() -> Matcher {
        Matcher::new(
            &["Ada".to_owned()],
            &["example.test".to_owned()],
            &[],
            Scope::Whole,
        )
    }

    const NAMING: &str = "Write to Ada about the site.\nRun the gates.\nDeploy to example.test.";

    /// The privacy boundary of a coding session: what the routine receives when the session's
    /// pushes are public, and that the refusal never repeats a term.
    #[test]
    fn a_task_leaves_for_a_public_repository_only_when_it_names_no_private_term() {
        let cleared =
            |visibility, text| Cleared::of(&repo(), &task(text), visibility, || Ok(terms()));
        let unasked =
            || -> Result<Matcher, String> { panic!("a private repository is not scanned") };

        assert_eq!(
            Cleared::of(&repo(), &task(NAMING), Ok(Visibility::Private), unasked)
                .map(|cleared| cleared.task().clone()),
            Ok(task(NAMING))
        );
        assert_eq!(
            cleared(Ok(Visibility::Public), "Fix the typo.").map(|cleared| cleared.task().clone()),
            Ok(task("Fix the typo."))
        );

        let named = cleared(Ok(Visibility::Public), NAMING).expect_err("names two terms");
        assert_eq!(
            named,
            Withheld::Named {
                repo: repo(),
                lines: NonZeroUsize::new(2).expect("two"),
            }
        );
        let said = named.to_string();
        assert!(said.contains("2 line(s)"), "{said}");
        assert!(
            !said.contains("Ada") && !said.contains("example.test"),
            "{said}"
        );

        assert!(matches!(
            cleared(Err("GitHub answered 502".to_owned()), "Fix the typo."),
            Err(Withheld::Unread { .. })
        ));
        assert!(matches!(
            Cleared::of(
                &repo(),
                &task("Fix the typo."),
                Ok(Visibility::Public),
                || Err("the lists are missing".to_owned())
            ),
            Err(Withheld::Unlisted { .. })
        ));
    }
}
