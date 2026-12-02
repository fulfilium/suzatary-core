//! A coding session in the cloud, started by the owner's tap: the box never runs a shell over
//! a repository for the secretary, a routine with no route to the tailnet does.
//!
//! The routine's saved prompt is the containment, so the payload is the [`Task`] text and the
//! session's [`Link`], and nothing else.

use std::fmt;

use serde::{Deserialize, Serialize};

use suzatary_base::capability::Entropy;
use suzatary_base::repo_ids::CommitId;
use suzatary_connect::parsed;
use suzatary_memory::coding_report::{FileStat, Report};
use suzatary_memory::secretary::words;

pub mod cleared;

pub(crate) const MAX_TASK_BYTES: usize = 4096;

/// The prefix every branch a routine may push carries.
pub const BRANCH_PREFIX: &str = "claude/";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CodingError {
    #[error("a task says what to do, in plain text; this one is empty")]
    EmptyTask,
    #[error("a task is at most {MAX_TASK_BYTES} bytes; this one is {0}")]
    LongTask(usize),
    #[error("a task is plain text: no control characters but newlines and tabs")]
    ControlInTask,
    #[error(
        "a session id is cse_ or session_ then up to 256 letters, digits, '_' and '-', got {0:?}"
    )]
    Session(String),
    #[error("a session URL is https://claude.ai/…, got {0:?}")]
    Url(String),
    #[error("a session's branch is claude/…, a plain git ref, got {0:?}")]
    Branch(String),
    #[error("a session's link is {LINK_DIGITS} lowercase hex digits, got {0:?}")]
    Link(String),
}

/// What a session is asked to do: plain text, trimmed, at most
/// `MAX_TASK_BYTES`, with no control character but `\n` and `\t`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Task(String);

impl Task {
    /// The text, exactly as the person's card holds it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn headline(&self) -> &str {
        self.0.lines().next().unwrap_or_default()
    }
}

impl TryFrom<String> for Task {
    type Error = CodingError;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            Err(CodingError::EmptyTask)
        } else if trimmed.len() > MAX_TASK_BYTES {
            Err(CodingError::LongTask(trimmed.len()))
        } else if trimmed
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
        {
            Err(CodingError::ControlInTask)
        } else {
            Ok(Self(trimmed.to_owned()))
        }
    }
}

impl From<Task> for String {
    fn from(task: Task) -> Self {
        task.0
    }
}

/// Whether `text` is one token: non-empty, at most `max` characters, and no
/// whitespace or control character in it.
fn token(text: &str, max: usize) -> bool {
    !text.is_empty()
        && text.chars().count() <= max
        && !text.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-')
}

parsed!(
    /// A session's id as the routine API answers it: `cse_…` or `session_…`, then up to 256 id
    /// characters.
    SessionId,
    CodingError,
    CodingError::Session,
    |text| {
        ["cse_", "session_"].into_iter().any(|prefix| {
            text.strip_prefix(prefix).is_some_and(|body| {
                !body.is_empty() && body.len() <= 256 && body.chars().all(id_char)
            })
        })
    }
);

parsed!(
    /// `claude_code_session_url`: an https URL on claude.ai, one token. Only the owner's card
    /// shows it; no payload or branch carries it.
    SessionUrl,
    CodingError,
    CodingError::Url,
    |text| text.starts_with("https://claude.ai/") && token(text, 512)
);

/// How a fire's payload begins: the routine's prompt names this line.
pub const LINK_LINE: &str = "Link: ";

/// How many bytes of entropy a [`Link`] holds, and how many hex digits spell it.
const LINK_BYTES: usize = 6;
const LINK_DIGITS: usize = 2 * LINK_BYTES;

/// The word that ties a fired session to the branch it pushes: 12 lowercase hex digits the box
/// draws when it fires. It is not secret, and it says nothing about the person or the session,
/// so a branch of a public repository may carry it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Link(String);

impl Link {
    /// A fresh link from `entropy`.
    ///
    /// # Errors
    /// The generator's failure, in words.
    pub fn drawn(entropy: &dyn Entropy) -> Result<Self, String> {
        let mut bytes = [0u8; LINK_BYTES];
        entropy.fill(&mut bytes)?;
        Ok(Self(hex::encode(bytes)))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// What the fire sends: [`LINK_LINE`] and the link, a blank line, then the task. The
    /// routine's prompt reads the first line and names the branch `claude/<link>-<slug>`.
    #[must_use]
    pub fn payload(&self, task: &Task) -> String {
        format!("{LINK_LINE}{}\n\n{}", self.0, task.as_str())
    }
}

impl TryFrom<String> for Link {
    type Error = CodingError;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text.len() == LINK_DIGITS && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            Ok(Self(text))
        } else {
            Err(CodingError::Link(text))
        }
    }
}

impl From<Link> for String {
    fn from(link: Link) -> Self {
        link.0
    }
}

impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

parsed!(
    /// A branch a routine pushed: `claude/…`, a ref `git` reads as a name and
    /// never as an option or a range.
    Branch,
    CodingError,
    CodingError::Branch,
    |text| {
        text.len() <= 200
            && text
                .strip_prefix(BRANCH_PREFIX)
                .is_some_and(|rest| !rest.is_empty())
            && !text.contains("..")
            && text
                .split('/')
                .all(|part| !part.is_empty() && !part.starts_with('.') && part.strip_suffix(".lock").is_none())
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.'))
    }
);

impl Branch {
    /// Whether the branch carries `link` as one whole word of its name after `claude/`, the
    /// words split at `/`, `-`, `_` and `.`, so `claude/<link>-<slug>` carries it wherever a
    /// session put it, and a link is never read out of a longer word.
    #[must_use]
    pub fn carries(&self, link: &Link) -> bool {
        self.as_str()[BRANCH_PREFIX.len()..]
            .split(['/', '-', '_', '.'])
            .any(|word| word == link.as_str())
    }
}

/// What the routine API answered to one fire, and the link the fire sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fired {
    pub id: SessionId,
    pub url: SessionUrl,
    pub link: Link,
}

/// Stored beside the proposal that started it; the poll finds its branch by the link alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Session {
    Fired {
        id: SessionId,
        url: SessionUrl,
        /// The word its branch's name carries.
        link: Link,
        at: String,
    },
    Reported {
        id: SessionId,
        branch: Branch,
        report: words::Words<Report>,
    },
    /// The branch is on the default branch.
    Merged {
        id: SessionId,
        /// The branch's tip, as merged.
        sha: CommitId,
    },
    Dropped {
        id: SessionId,
        reason: words::Words<String>,
    },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Report {
        branch: Branch,
        report: Report,
    },
    Merge {
        /// At this commit.
        sha: CommitId,
    },
    Drop {
        /// Why.
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a {state} session cannot be {step}")]
pub struct NotAStep {
    pub state: &'static str,
    pub step: &'static str,
}

impl Session {
    #[must_use]
    pub fn id(&self) -> &SessionId {
        match self {
            Self::Fired { id, .. }
            | Self::Reported { id, .. }
            | Self::Merged { id, .. }
            | Self::Dropped { id, .. } => id,
        }
    }

    /// The state's one word, as the wire and a refusal say it.
    #[must_use]
    pub const fn word(&self) -> &'static str {
        match self {
            Self::Fired { .. } => "fired",
            Self::Reported { .. } => "reported",
            Self::Merged { .. } => "merged",
            Self::Dropped { .. } => "dropped",
        }
    }

    /// The one transition: Fired reports or drops, Reported merges or drops, Merged and Dropped
    /// are final, and the id is carried, never replaced.
    pub fn step(self, step: Step) -> Result<Self, NotAStep> {
        match (self, step) {
            (Self::Fired { id, .. }, Step::Report { branch, report }) => Ok(Self::Reported {
                id,
                branch,
                report: words::Words::kept(report),
            }),
            (Self::Reported { id, .. }, Step::Merge { sha }) => Ok(Self::Merged { id, sha }),
            (Self::Fired { id, .. } | Self::Reported { id, .. }, Step::Drop { reason }) => {
                Ok(Self::Dropped {
                    id,
                    reason: words::Words::kept(reason),
                })
            }
            (session, step) => Err(NotAStep {
                state: session.word(),
                step: match step {
                    Step::Report { .. } => "reported",
                    Step::Merge { .. } => "merged",
                    Step::Drop { .. } => "dropped",
                },
            }),
        }
    }
}

/// One `claude/` branch as the poll saw it on the repository's mirror.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub branch: Branch,
    pub tip: CommitId,
    pub merged: bool,
    /// The branch's own commits, oldest first, as `git log` prints each one's message.
    pub commits: String,
    /// Its diff against the default branch.
    pub stat: Vec<FileStat>,
}

/// How the poll reads one session: the step it takes, or why it takes none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading<'a> {
    /// A fired session's link is on this branch.
    Reported { found: &'a Seen },
    /// A reported session's branch is on the default branch.
    Merged { found: &'a Seen },
    /// A fired session, and no branch the poll saw carries its link.
    Unpushed,
    /// A reported session whose branch the poll did not see.
    NotSeen,
    /// A reported session whose branch is not on the default branch yet.
    NotMerged,
    /// A merged or dropped session, which the poll never moves.
    Ended,
}

impl fmt::Display for Reading<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reported { found } => write!(f, "reported by {}", found.branch),
            Self::Merged { found } => {
                write!(f, "merged: {} is on the default branch", found.branch)
            }
            Self::Unpushed => f.write_str("no branch carries its link"),
            Self::NotSeen => f.write_str("its branch is not among the branches seen"),
            Self::NotMerged => f.write_str("its branch is not on the default branch yet"),
            Self::Ended => f.write_str("it has ended, so the poll leaves it"),
        }
    }
}

/// How the poll reads `session` against `seen`: a fired one is reported by the first branch
/// that carries its link; a reported one is merged once its own branch's tip is on the
/// default branch.
#[must_use]
pub fn read<'a>(session: &Session, seen: &'a [Seen]) -> Reading<'a> {
    match session {
        Session::Fired { link, .. } => seen
            .iter()
            .find(|found| found.branch.carries(link))
            .map_or(Reading::Unpushed, |found| Reading::Reported { found }),
        Session::Reported { branch, .. } => match seen.iter().find(|found| &found.branch == branch)
        {
            None => Reading::NotSeen,
            Some(found) if found.merged => Reading::Merged { found },
            Some(_) => Reading::NotMerged,
        },
        Session::Merged { .. } | Session::Dropped { .. } => Reading::Ended,
    }
}

#[must_use]
pub fn next(session: &Session, seen: &[Seen]) -> Option<Step> {
    match read(session, seen) {
        Reading::Reported { found } => Some(Step::Report {
            branch: found.branch.clone(),
            report: Report::new(&found.commits, found.stat.clone()),
        }),
        Reading::Merged { found } => Some(Step::Merge {
            sha: found.tip.clone(),
        }),
        Reading::Unpushed | Reading::NotSeen | Reading::NotMerged | Reading::Ended => None,
    }
}

// The literal of each is its text, as an inbox act stores it.
prodrome_data::text_literal!(
    Task => |task| String::from(task.clone()),
);

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use suzatary_base::repo_ids::RepoPath;

    fn task(text: &str) -> Result<Task, CodingError> {
        Task::try_from(text.to_owned())
    }

    fn link(text: &str) -> Link {
        text.to_owned().try_into().expect("a link")
    }

    const OURS: &str = "0123456789ab";

    fn fired() -> Session {
        Session::Fired {
            id: "cse_01abc".parse().expect("an id"),
            url: "https://claude.ai/code/cse_01abc".parse().expect("a url"),
            link: link(OURS),
            at: "2026-09-27T09:00:00".to_owned(),
        }
    }

    fn report() -> Report {
        Report::new(
            "Fix the README's typo\n\nGates: green",
            vec![FileStat {
                path: RepoPath::try_from("README.md".to_owned()).expect("a path"),
                lines: suzatary_memory::coding_report::Lines::Text {
                    added: 3,
                    removed: 1,
                },
            }],
        )
    }

    fn branch() -> Branch {
        format!("claude/{OURS}-readme-typo")
            .parse()
            .expect("a branch")
    }

    fn sha() -> CommitId {
        CommitId::try_from("a".repeat(40)).expect("a commit")
    }

    #[test]
    fn a_task_is_trimmed_and_parsing_it_again_changes_nothing() {
        let once = task("  Fix the README's typo.\n\n").expect("a task");
        assert_eq!(once.as_str(), "Fix the README's typo.");
        assert_eq!(task(once.as_str()), Ok(once.clone()));
        let line = serde_json::to_string(&once).expect("serialises");
        assert_eq!(
            serde_json::from_str::<Task>(&line).expect("reads back"),
            once
        );
    }

    #[test]
    fn a_task_is_at_most_four_kilobytes() {
        assert!(task(&"x".repeat(MAX_TASK_BYTES)).is_ok());
        assert_eq!(
            task(&"x".repeat(MAX_TASK_BYTES + 1)),
            Err(CodingError::LongTask(MAX_TASK_BYTES + 1))
        );
        // Two bytes a character: the count is bytes, not characters.
        assert!(task(&"é".repeat(MAX_TASK_BYTES / 2 + 1)).is_err());
    }

    #[test]
    fn a_task_is_plain_text() {
        assert!(task("one\n\ttwo").is_ok());
        assert_eq!(task(" \n "), Err(CodingError::EmptyTask));
        assert_eq!(task("a\u{1b}[2Jb"), Err(CodingError::ControlInTask));
        assert_eq!(task("a\rb"), Err(CodingError::ControlInTask));
        assert!(serde_json::from_str::<Task>("\"\"").is_err());
    }

    #[test]
    fn names_refuse_what_git_or_a_url_path_could_misread() {
        assert!("a b".parse::<SessionId>().is_err());
        assert!("https://evil.test/code/x".parse::<SessionUrl>().is_err());
        assert!("claude/fix-typo.2".parse::<Branch>().is_ok());
        for bad in [
            "claude/",
            "main",
            "claude/a..b",
            "claude/a/",
            "claude/a.lock",
            "claude/-x y",
            "secretary/x",
        ] {
            assert!(bad.parse::<Branch>().is_err(), "{bad}");
        }
        for bad in [
            "01abc",
            "cse_",
            "session_",
            "sess_01abc",
            "cse_01 abc",
            "cse_01/abc",
        ] {
            assert!(bad.parse::<SessionId>().is_err(), "{bad}");
        }
    }

    /// A link is 12 lowercase hex digits, drawn from the entropy it is given, and it reads back
    /// from its stored text; the payload leads with it and then carries the task unchanged.
    #[test]
    fn a_link_is_drawn_parsed_and_sent_before_the_task() {
        struct Fixed;
        impl Entropy for Fixed {
            fn fill(&self, bytes: &mut [u8]) -> Result<(), String> {
                bytes.copy_from_slice(&[0x01, 0x23, 0x45, 0x67, 0x89, 0xab]);
                Ok(())
            }
        }
        let drawn = Link::drawn(&Fixed).expect("drawn");
        assert_eq!(drawn, link(OURS));
        let line = serde_json::to_string(&drawn).expect("serialises");
        assert_eq!(serde_json::from_str::<Link>(&line).expect("reads"), drawn);
        for bad in [
            "",
            "0123456789a",
            "0123456789abc",
            "0123456789AB",
            "0123456789ag",
        ] {
            assert!(Link::try_from(bad.to_owned()).is_err(), "{bad:?}");
        }
        let task = task("Fix the typo.\nRun the gates.").expect("a task");
        assert_eq!(
            drawn.payload(&task),
            "Link: 0123456789ab\n\nFix the typo.\nRun the gates."
        );
    }

    /// A branch carries a link only as a whole word of its name, wherever the session put it.
    #[test]
    fn a_branch_carries_a_link_only_whole() {
        let ours = link(OURS);
        let carries = |name: &str| name.parse::<Branch>().expect("a branch").carries(&ours);
        assert!(carries("claude/0123456789ab-readme-typo"));
        assert!(carries("claude/0123456789ab"));
        assert!(carries("claude/readme-typo-0123456789ab"));
        assert!(carries("claude/readme/0123456789ab.2"));
        assert!(!carries("claude/0123456789abc-readme"));
        assert!(!carries("claude/x0123456789ab-readme"));
        assert!(!carries("claude/readme-typo"));
        assert!(!carries("claude/ba9876543210-readme"));
    }

    #[test]
    fn a_session_round_trips_and_says_its_state() {
        for session in [
            fired(),
            fired()
                .step(Step::Report {
                    branch: branch(),
                    report: report(),
                })
                .expect("reports"),
        ] {
            let line = serde_json::to_string(&session).expect("serialises");
            assert!(
                line.contains(&format!("\"state\":\"{}\"", session.word())),
                "{line}"
            );
            assert_eq!(
                serde_json::from_str::<Session>(&line).expect("reads"),
                session
            );
        }
    }

    fn seen(branch: &str, merged: bool) -> Seen {
        Seen {
            branch: branch.parse().expect("a branch"),
            tip: sha(),
            merged,
            commits: "Fix the README's typo\n".to_owned(),
            stat: Vec::new(),
        }
    }

    /// The poll reports a fired session only by the branch carrying its own link, never by
    /// another session's or by a branch carrying none, and merges a reported one only on its
    /// own branch's merge.
    #[test]
    fn the_poll_reports_by_the_link_and_merges_by_the_branch() {
        let other = seen("claude/ba9876543210-readme-typo", false);
        let unlinked = seen("claude/readme-typo", false);
        let ours = seen(branch().as_str(), false);
        assert_eq!(next(&fired(), &[other.clone(), unlinked.clone()]), None);
        assert_eq!(
            read(&fired(), &[other.clone(), unlinked.clone()]),
            Reading::Unpushed
        );
        let Some(Step::Report {
            branch: found,
            report: told,
        }) = next(&fired(), &[other, unlinked, ours])
        else {
            panic!("the branch carrying the link reports it");
        };
        assert_eq!(found, branch());
        assert_eq!(told.text, "Fix the README's typo\n");
        let reported = fired()
            .step(Step::Report {
                branch: branch(),
                report: report(),
            })
            .expect("reports");
        assert_eq!(
            next(&reported, &[seen("claude/ba9876543210-other", true)]),
            None
        );
        assert_eq!(
            next(&reported, &[seen(branch().as_str(), true)]),
            Some(Step::Merge { sha: sha() })
        );
    }

    fn any_step() -> impl Strategy<Value = Step> {
        prop_oneof![
            Just(Step::Report {
                branch: branch(),
                report: report()
            }),
            Just(Step::Merge { sha: sha() }),
            "[a-z ]{1,20}".prop_map(|reason| Step::Drop { reason }),
        ]
    }

    proptest! {
        /// Laws over any sequence of steps: the id never changes, a refused
        /// step leaves the session as it was, and Merged and Dropped are final.
        #[test]
        fn steps_keep_the_id_and_the_final_states_absorb(steps in proptest::collection::vec(any_step(), 0..8)) {
            let mut session = fired();
            let id = session.id().clone();
            for step in steps {
                let before = session.clone();
                match session.step(step) {
                    Ok(next) => {
                        let live = !matches!(before, Session::Merged { .. } | Session::Dropped { .. });
                        prop_assert!(live, "a final state stepped");
                        session = next;
                    }
                    Err(_) => session = before,
                }
                prop_assert_eq!(session.id(), &id);
            }
        }
    }
}
