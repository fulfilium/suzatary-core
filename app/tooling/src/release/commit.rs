//! The release commit and its tag: the one text and the one identity that reach the public
//! repository.

use super::claim::TodoId;
use crate::oid::Oid;

/// The author and committer of a public commit or tag, whatever the machine's git holds.
/// `scripts/public-identity.sh` names the same one for the roadmap's pushes.
pub(crate) const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "Suzatary"),
    ("GIT_AUTHOR_EMAIL", "publish@suzatary.invalid"),
    ("GIT_COMMITTER_NAME", "Suzatary"),
    ("GIT_COMMITTER_EMAIL", "publish@suzatary.invalid"),
];

/// A release commit: what it completes and advances on the public roadmap, and the roadmap
/// commit it was cut against.
pub(crate) struct Commit<'a> {
    pub(crate) version: &'a str,
    pub(crate) completes: &'a [TodoId],
    pub(crate) advances: &'a [TodoId],
    pub(crate) tasks: &'a Oid,
}

impl Commit<'_> {
    pub(crate) fn subject(&self) -> String {
        format!("release: {}", self.version)
    }

    /// The trailers, one to a line; `Completes:` and `Advances:` only when they name a todo.
    pub(crate) fn trailers(&self) -> String {
        let list = |todos: &[TodoId]| {
            todos
                .iter()
                .map(TodoId::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut lines = vec![format!("Release: {}", self.version)];
        if !self.completes.is_empty() {
            lines.push(format!("Completes: {}", list(self.completes)));
        }
        if !self.advances.is_empty() {
            lines.push(format!("Advances: {}", list(self.advances)));
        }
        lines.push(format!("Tasks: {}", self.tasks));
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trailers_name_only_the_todos_there_are() {
        let tasks = Oid::parse(&"a".repeat(40)).expect("an object name");
        let (alpha, beta) = (TodoId::parse("alpha"), TodoId::parse("beta"));
        let todos = [alpha.expect("an id"), beta.expect("an id")];
        let commit = Commit {
            version: "1.2.3",
            completes: &todos,
            advances: &[],
            tasks: &tasks,
        };
        assert_eq!(commit.subject(), "release: 1.2.3");
        assert_eq!(
            commit.trailers(),
            format!("Release: 1.2.3\nCompletes: alpha beta\nTasks: {tasks}")
        );
    }

    /// The roadmap's pushes take their identity from the script, a release's from here: a public
    /// commit under another name would give away whose machine cut it.
    #[test]
    fn the_release_and_the_roadmap_push_use_one_identity() {
        let script = include_str!("../../../../scripts/public-identity.sh");
        for (name, value) in IDENTITY {
            assert!(
                script.contains(&format!("{name}={value}")),
                "{name}={value} is not in scripts/public-identity.sh"
            );
        }
    }
}
