//! The door: what the box posts to a public repository, and the one check before it.
//!
//! A push to core takes a `Commit`, which only a [`Checked`] tree and a [`Checked`] message
//! make, and only [`publishable`] makes a `Checked`.

use crate::admitted::Admitted;
use crate::gate_branch::GateBranch;
use crate::known::Fresh;
use crate::leak::{InText, Leak, Line, Of, TreeLeak};
use crate::matcher::{Matcher, Said};
use crate::oid::Oid;
use crate::public_tree::Written;
use crate::publication::AUTHOR;
use crate::repo_path::RepoPath;
use crate::scratch::Scratch;
use crate::{Error, Outcome, git, process, queue};
use std::fmt;
use std::num::NonZeroUsize;

/// What the box may post to a public repository once the door passes it.
pub(crate) trait Outbound: Sized {
    /// What the door can find in it.
    type Found;

    /// The guard over it, then any rule of its kind.
    fn check(&self, matcher: &Matcher) -> Result<(), Leak<Self::Found>>;
}

/// An outbound the door passed. Its field is private to this module, so only [`publishable`] makes
/// one.
#[derive(Debug)]
pub(crate) struct Checked<O>(O);

/// What the door says of an `O`.
pub(crate) type Verdict<O> = Result<Checked<O>, Leak<<O as Outbound>::Found>>;

/// The door: `outbound` checked against the deployment's lists, every rule and none skipped. A
/// guard that could not run is a refusal, never a pass.
pub(crate) fn publishable<O: Outbound>(matcher: &Matcher, outbound: O) -> Verdict<O> {
    outbound.check(matcher).map(|()| Checked(outbound))
}

/// A text through the door, a refusal as the tool's error: status 1 where the guard found
/// something and 3 where it could not run, its words ended by `then`.
pub(crate) fn text(matcher: &Matcher, text: Text, then: &str) -> Result<Checked<Text>, Error> {
    publishable(matcher, text).map_err(|leak| match leak {
        Leak::Found(found) => Error::Said(format!("{found}. {then}")),
        Leak::Unchecked(why) => Error::Unrun(format!("{why}. {then}")),
    })
}

impl<O> Checked<O> {
    #[must_use]
    pub(crate) fn get(&self) -> &O {
        &self.0
    }
}

/// Where a public tree is pushed: both publish it, since a deleted branch's commit stays served by
/// its name and a fork shares its objects.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Push {
    /// A row of core's master, which a deployment runs.
    Row,
    /// A gate branch, which the runners gate and the train deletes.
    GateBranch,
}

impl Push {
    /// Whether the push may hold `fresh` with no person's word: a new plain-text file passes both
    /// checks wherever it goes, so only a row needs it admitted; a new admission changes what
    /// the checks pass, so every push does.
    fn may_hold(self, fresh: &Fresh) -> bool {
        match (self, fresh) {
            (Push::GateBranch, Fresh::Path(_)) => true,
            (Push::Row | Push::GateBranch, Fresh::Admission(_)) | (Push::Row, Fresh::Path(_)) => {
                false
            }
        }
    }

    /// The paths of `fresh` this push may not hold without an admission, sorted, each once.
    #[must_use]
    pub(crate) fn held(self, fresh: &[Fresh], admits: &[Admitted]) -> Vec<RepoPath> {
        let mut held: Vec<RepoPath> = fresh
            .iter()
            .filter(|f| !self.may_hold(f) && !admits.iter().any(|a| a.path() == f.path()))
            .map(|f| f.path().clone())
            .collect();
        held.sort();
        held.dedup();
        held
    }
}

impl fmt::Display for Push {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Push::Row => "core's master",
            Push::GateBranch => "a gate branch",
        })
    }
}

/// A commit's public tree, written out, for `to`, with the paths it holds that no person admitted
/// for there.
#[derive(Debug)]
pub(crate) struct Tree {
    written: Written,
    to: Push,
    held: Vec<RepoPath>,
}

impl Tree {
    /// `written` for `to`, beside what is `fresh` against core's rows and what a person admitted.
    #[must_use]
    pub(crate) fn new(written: Written, to: Push, fresh: &[Fresh], admits: &[Admitted]) -> Tree {
        let held = to.held(fresh, admits);
        Tree { written, to, held }
    }

    #[must_use]
    pub(crate) fn source(&self) -> &Oid {
        self.written.source()
    }
}

impl Outbound for Tree {
    type Found = TreeLeak;

    /// The leak guard first, so a held path is always one the guard passed.
    fn check(&self, matcher: &Matcher) -> Result<(), Leak<TreeLeak>> {
        match matcher.shown(&self.written.dir(), &Of::Tree(self.source().clone())) {
            Err(why) => Err(Leak::Unchecked(why)),
            Ok(Said::Found(())) => Err(Leak::Found(TreeLeak::Guard)),
            Ok(Said::Clean) if self.held.is_empty() => Ok(()),
            Ok(Said::Clean) => Err(Leak::Found(TreeLeak::Held(self.held.clone()))),
        }
    }
}

/// Where a text is posted.
#[derive(Clone, Debug)]
pub(crate) enum Post {
    /// The message of a commit pushed to `0`.
    Message(Push),
    /// The description of the status [`queue::CONTEXT`] on a merge group's head, `success` for
    /// green and `failure` for red.
    Status(Oid, Outcome),
}

impl fmt::Display for Post {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Post::Message(to) => write!(f, "the message of a commit for {to}"),
            Post::Status(head, _) => write!(f, "the {} status of {}", queue::CONTEXT, head.short()),
        }
    }
}

/// Words to post. A `String`, so it is decoded before it is made; one body, with no path, mode or
/// manifest, so it carries no opaque file, link or structure, and nothing in it is admitted.
#[derive(Debug)]
pub(crate) struct Text {
    words: String,
    to: Post,
}

/// The one file a text is written to for the guard; a name no path rule reads.
const TEXT: &str = "text";

impl Text {
    #[must_use]
    pub(crate) fn new(words: String, to: Post) -> Text {
        Text { words, to }
    }

    /// A commit message as `git commit-tree -m <subject> -m <trailers>` writes it.
    #[must_use]
    pub(crate) fn message(subject: &str, trailers: &str, to: Push) -> Text {
        Text::new(format!("{subject}\n\n{trailers}\n"), Post::Message(to))
    }
}

impl Outbound for Text {
    type Found = InText;

    /// The tree's guard over a tree of one file that holds the words.
    fn check(&self, matcher: &Matcher) -> Result<(), Leak<InText>> {
        let of = Of::Text(self.to.clone());
        let unwritten = |why: String| {
            Leak::Unchecked(crate::leak::CheckError::Unwritten {
                of: of.clone(),
                why,
            })
        };
        let scratch = Scratch::new().map_err(|e| unwritten(e.to_string()))?;
        let dir = scratch.path().join("tree");
        std::fs::create_dir(&dir)
            .and_then(|()| std::fs::write(dir.join(TEXT), &self.words))
            .map_err(|e| unwritten(e.to_string()))?;
        match matcher.kept(&dir, &of) {
            Err(why) => Err(Leak::Unchecked(why)),
            Ok(Said::Clean) => Ok(()),
            Ok(Said::Found(hits)) => Err(Leak::Found(InText {
                to: self.to.clone(),
                lines: lines(&hits),
            })),
        }
    }
}

impl Checked<Text> {
    /// The arguments of `gh` that post this status on `repo`: the one way the box writes a status.
    /// A commit message is posted only inside its commit.
    pub(crate) fn status(&self, repo: &str) -> Result<Vec<String>, Error> {
        let Text { words, to } = &self.0;
        let (head, state) = match to {
            Post::Status(head, state) => (head, state),
            Post::Message(_) => {
                return Err(Error::Unrun(format!("{to} is never posted as a status")));
            }
        };
        let field = |name: &str, value: &str| ["-f".to_owned(), format!("{name}={value}")];
        let mut args = vec!["api".to_owned(), "--silent".to_owned(), "-X".to_owned()];
        args.extend(["POST".to_owned(), format!("repos/{repo}/statuses/{head}")]);
        args.extend(field("state", queue::state(*state)));
        args.extend(field("context", queue::CONTEXT));
        args.extend(field("description", words));
        Ok(args)
    }
}

/// The lines `text:<n>` hits name, sorted, each once; a hit that names no line of the text, or
/// none at all, refuses it whole.
fn lines(hits: &[String]) -> Vec<Line> {
    let at = |hit: &String| {
        hit.strip_prefix(TEXT)
            .and_then(|rest| rest.strip_prefix(':'))
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(NonZeroUsize::new)
            .map_or(Line::Whole, Line::At)
    };
    let mut lines: Vec<Line> = hits.iter().map(at).collect();
    if lines.is_empty() {
        lines.push(Line::Whole);
    }
    lines.sort();
    lines.dedup();
    lines
}

/// Where a [`Commit`] goes: core's master, or one gate branch.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Onto<'a> {
    Master,
    Gate(&'a GateBranch),
}

/// A commit of a checked tree and a checked message: the one thing a push to core takes.
#[derive(Debug)]
pub(crate) struct Commit {
    oid: Oid,
    to: Push,
}

impl Checked<Tree> {
    /// The commit of the tree on `parent`, dated `when`. A commit step that names no commit stops
    /// here, before a push of an empty name could delete core's master.
    pub(crate) fn commit(
        &self,
        message: &Checked<Text>,
        parent: Option<&Oid>,
        when: &str,
    ) -> Result<Commit, Error> {
        let tree = &self.0;
        let tree_id = git_tree(&tree.written)?;
        let scratch = Scratch::new()?;
        let file = scratch.path().join("message");
        std::fs::write(&file, &message.0.words).map_err(|source| Error::Io {
            path: file.clone(),
            source,
        })?;
        let mut cmd = git::cmd(&["commit-tree", &tree_id.to_string(), "-F"]);
        cmd.arg(&file);
        if let Some(parent) = parent {
            cmd.args(["-p", &parent.to_string()]);
        }
        cmd.envs(AUTHOR)
            .env("GIT_AUTHOR_DATE", when)
            .env("GIT_COMMITTER_DATE", when);
        let said = process::out(&mut cmd)?;
        let oid = Oid::parse(&said).map_err(|_| {
            Error::Unrun(format!(
                "committing the public tree of {} named no commit ({said:?}), and pushing it \
                 would delete core's master. Nothing published.",
                tree.source().short()
            ))
        })?;
        Ok(Commit { oid, to: tree.to })
    }
}

impl Commit {
    #[must_use]
    pub(crate) fn oid(&self) -> &Oid {
        &self.oid
    }

    /// The commit pushed to core `onto` what its tree was checked for: a row onto master, which
    /// must climb, or a gate branch, forced. Whether core took it.
    pub(crate) fn push(&self, onto: Onto<'_>) -> Result<bool, Error> {
        let refspec = match (self.to, onto) {
            (Push::Row, Onto::Master) => format!("{}:refs/heads/master", self.oid),
            (Push::GateBranch, Onto::Gate(branch)) => {
                format!("+{}:refs/heads/{branch}", self.oid)
            }
            (Push::Row, Onto::Gate(_)) | (Push::GateBranch, Onto::Master) => {
                return Err(Error::Unrun(format!(
                    "a tree checked for {} is never pushed elsewhere. Nothing published.",
                    self.to
                )));
            }
        };
        git::act(&["push", "--quiet", "core", &refspec])
    }
}

/// The tree as a git tree of this repository, through an index of its own, past any `.gitignore`.
fn git_tree(written: &Written) -> Result<Oid, Error> {
    let git_dir = process::out(&mut git::cmd(&["rev-parse", "--absolute-git-dir"]))?;
    let index = Scratch::new()?;
    let in_tree = |args: &[&str]| {
        let mut cmd = git::cmd(args);
        cmd.current_dir(written.dir())
            .env("GIT_DIR", &git_dir)
            .env("GIT_WORK_TREE", ".")
            .env("GIT_INDEX_FILE", index.path().join("index"));
        process::out(&mut cmd)
    };
    in_tree(&["add", "--all", "--force", "."])?;
    Oid::parse(&in_tree(&["write-tree"])?)
}

#[cfg(test)]
mod tests {
    use super::{Outbound, Post, Push, Text, Tree, Verdict, publishable};
    use crate::known::Fresh;
    use crate::leak::{Leak, Line, TreeLeak};
    use crate::matcher::Matcher;
    use crate::oid::Oid;
    use crate::public_tree::Script;
    use crate::repo_path::RepoPath;
    use crate::scratch::Scratch;
    use proptest::prelude::*;
    use std::num::NonZeroUsize;

    /// A guard over invented fixtures, in `public-tree.sh`'s shape: `<out> <rev>` writes the tree
    /// kept under `trees/<rev>`; `--check --strict <dir>` exits 2 where a file holds `zzunrun`,
    /// else prints `file:line` for each line holding `zzterm` and `file:0` for each `.bin` file
    /// and each path holding `zzterm`, and exits 1 where it printed any.
    const GUARD: &str = r#"#!/bin/sh
if [ "$1" = --check ]; then
  [ "$2" = --strict ] || exit 64
  ! grep -rq zzunrun "$3" || exit 2
  hits="$(cd "$3" && { grep -rn zzterm . | cut -d: -f1,2; find . -name '*.bin' -o -name '*zzterm*' | sed 's/$/:0/'; } | sed 's#^\./##')"
  [ -n "$hits" ] || exit 0
  printf '%s\n' "$hits"
  exit 1
fi
mkdir -p "$1" && cp -R "$(dirname "$0")/trees/$2/." "$1"
"#;

    struct Fixture {
        scratch: Scratch,
        script: Script,
        matcher: Matcher,
    }

    impl Fixture {
        fn new() -> Fixture {
            let scratch = Scratch::new().expect("a scratch");
            let path = scratch.path().join("guard");
            // Written by a child: a write handle in this process would be inherited by another
            // test's fork, and exec of the guard would then fail with ETXTBSY.
            let mut child = std::process::Command::new("sh")
                .args(["-c", "cat >\"$1\" && chmod 755 \"$1\"", "sh"])
                .arg(&path)
                .stdin(std::process::Stdio::piped())
                .spawn()
                .expect("sh starts");
            std::io::Write::write_all(
                &mut child.stdin.take().expect("its stdin"),
                GUARD.as_bytes(),
            )
            .expect("the guard reaches the child");
            assert!(child.wait().expect("sh ends").success(), "the guard writes");
            let script = Script::stub(path);
            let matcher = Matcher::stub("/bin/false".into(), &script);
            Fixture {
                scratch,
                script,
                matcher,
            }
        }

        /// The commit `n`, whose public tree holds `files`.
        fn commit(&self, n: usize, files: &[(&str, &str)]) -> Oid {
            let oid = Oid::parse(&format!("{n:040x}")).expect("an oid");
            let dir = self.scratch.path().join("trees").join(oid.to_string());
            for (path, words) in files {
                let at = dir.join(path);
                std::fs::create_dir_all(at.parent().expect("a parent")).expect("a dir");
                std::fs::write(at, words).expect("a file");
            }
            oid
        }
    }

    /// THE JUDGE, for this pull request alone: the door before `Outbound`, as it was, over what
    /// the guard says. The next stage deletes it.
    mod judge {
        use crate::known::Fresh;
        use crate::repo_path::RepoPath;
        use std::path::Path;
        use std::process::Command;

        #[derive(Clone, Copy, Debug)]
        pub(crate) enum Push {
            Row,
            GateBranch,
        }

        #[derive(Clone, Copy)]
        pub(crate) enum LeakCheck {
            Clean,
            Hits,
            CouldNotRun,
        }

        #[derive(Debug, PartialEq, Eq)]
        pub(crate) enum Publishable {
            Passes,
            Leak,
            CouldNotRun,
            Held(Vec<RepoPath>),
        }

        impl Publishable {
            pub(crate) fn status(&self) -> u8 {
                match self {
                    Publishable::Passes => 0,
                    Publishable::Leak => 1,
                    Publishable::CouldNotRun => 3,
                    Publishable::Held(_) => 4,
                }
            }
        }

        pub(crate) fn guard(script: &Path, dir: &Path) -> LeakCheck {
            let status = Command::new(script)
                .args(["--check", "--strict"])
                .arg(dir)
                .output()
                .map(|out| out.status.code());
            match status {
                Ok(Some(0)) => LeakCheck::Clean,
                Ok(Some(1)) => LeakCheck::Hits,
                Ok(_) | Err(_) => LeakCheck::CouldNotRun,
            }
        }

        fn may_hold(push: Push, fresh: &Fresh) -> bool {
            match (push, fresh) {
                (Push::GateBranch, Fresh::Path(_)) => true,
                (Push::Row | Push::GateBranch, Fresh::Admission(_))
                | (Push::Row, Fresh::Path(_)) => false,
            }
        }

        pub(crate) fn publishable(check: LeakCheck, push: Push, fresh: &[Fresh]) -> Publishable {
            match check {
                LeakCheck::Clean => {
                    let mut held: Vec<RepoPath> = fresh
                        .iter()
                        .filter(|f| !may_hold(push, f))
                        .map(|f| f.path().clone())
                        .collect();
                    held.sort();
                    held.dedup();
                    if held.is_empty() {
                        Publishable::Passes
                    } else {
                        Publishable::Held(held)
                    }
                }
                LeakCheck::Hits => Publishable::Leak,
                LeakCheck::CouldNotRun => Publishable::CouldNotRun,
            }
        }
    }

    fn new_status<O: Outbound>(verdict: &Verdict<O>) -> u8 {
        match verdict {
            Ok(_) => 0,
            Err(Leak::Unchecked(_)) => 3,
            Err(Leak::Found(_)) => 1,
        }
    }

    fn path(name: &str) -> RepoPath {
        RepoPath::parse(name).expect("a path")
    }

    /// Trees and texts that each hold one kind of leak, and clean ones: the door answers each as
    /// the judge does, with the statuses the train reads (0 publishable, 1 a leak, 3 no verdict,
    /// 4 held), the same held paths, and a text never held.
    #[test]
    fn the_door_answers_as_the_old_check_did() {
        let f = Fixture::new();
        let trees: [(&[(&str, &str)], u8); 5] = [
            (&[("a.txt", "plain words\n")], 0),
            (&[("a.txt", "one\na zzterm line\n")], 1),
            (&[("a.txt", "plain\n"), ("t/blob.bin", "bytes")], 1),
            (&[("zzterm.txt", "plain\n")], 1),
            (&[("a.txt", "zzunrun\n")], 3),
        ];
        let fresh = [
            vec![],
            vec![Fresh::Path(path("new.txt"))],
            vec![Fresh::Admission(path("new.txt"))],
        ];
        let pushes = [
            (Push::Row, judge::Push::Row),
            (Push::GateBranch, judge::Push::GateBranch),
        ];
        for (n, (files, found)) in trees.iter().enumerate() {
            let source = f.commit(n, files);
            for (push, old_push) in pushes {
                for fresh in &fresh {
                    let written = f.script.write(&source).expect("written");
                    let old = judge::publishable(
                        judge::guard(f.script.path(), &written.dir()),
                        old_push,
                        fresh,
                    );
                    let new = publishable(&f.matcher, Tree::new(written, push, fresh, &[]));
                    let status = new.as_ref().map_or_else(Leak::status, |_| 0);
                    assert_eq!(
                        status,
                        old.status(),
                        "{files:?} {push:?} {fresh:?}: {new:?}"
                    );
                    let held = match &new {
                        Err(Leak::Found(TreeLeak::Held(held))) => held.clone(),
                        Ok(_) | Err(_) => Vec::new(),
                    };
                    if *found != 0 {
                        assert_eq!(status, *found, "{files:?} {push:?} {fresh:?}");
                    }
                    let old_held = match old {
                        judge::Publishable::Held(held) => held,
                        judge::Publishable::Passes
                        | judge::Publishable::Leak
                        | judge::Publishable::CouldNotRun => Vec::new(),
                    };
                    assert_eq!(held, old_held, "{files:?} {push:?} {fresh:?}");
                }
            }
        }
        for (words, found) in [
            ("Publish 0123\n\nSource: 0123\n", 0),
            ("a subject\n\na zzterm trailer\n", 1),
            ("zzunrun\n", 3),
        ] {
            let dir = f.scratch.path().join(format!("text{found}"));
            std::fs::create_dir_all(&dir).expect("a dir");
            std::fs::write(dir.join("text"), words).expect("a text");
            let old = judge::publishable(
                judge::guard(f.script.path(), &dir),
                judge::Push::GateBranch,
                &[],
            );
            let text = Text::new(words.to_owned(), Post::Message(Push::GateBranch));
            let new = publishable(&f.matcher, text);
            assert_eq!(new_status(&new), old.status(), "{words:?}: {new:?}");
            assert_eq!(new_status(&new), found);
        }
    }

    proptest! {
        /// A refusal names the place of each leak and never the term: texts built around a
        /// marker, which the guard finds on each line that holds it, for a commit message and for a
        /// status; a status passed is posted with its words whole.
        #[test]
        fn no_refusal_holds_what_it_found(
            lines in prop::collection::vec(("[a-z ]{0,12}", any::<bool>()), 1..8),
            status in any::<bool>(),
        ) {
            let f = Fixture::new();
            let words: String = lines
                .iter()
                .map(|(words, marked)| if *marked { format!("{words} zzterm\n") } else { format!("{words}\n") })
                .collect();
            let marked: Vec<Line> = lines
                .iter()
                .enumerate()
                .filter(|(_, (_, marked))| *marked)
                .map(|(n, _)| Line::At(NonZeroUsize::new(n + 1).expect("a line")))
                .collect();
            let to = if status {
                Post::Status(Oid::parse(&format!("{:040x}", 7)).expect("an oid"), crate::Outcome::Red)
            } else {
                Post::Message(Push::Row)
            };
            let verdict = publishable(&f.matcher, Text::new(words.clone(), to));
            match verdict {
                Ok(checked) => {
                    prop_assert!(marked.is_empty());
                    if status {
                        let args = checked.status("example/core").expect("a status");
                        let description = format!("description={words}");
                        prop_assert!(args.contains(&description));
                    }
                }
                Err(Leak::Found(found)) => {
                    prop_assert_eq!(&found.lines, &marked);
                    let said = Leak::Found(found).to_string();
                    prop_assert!(!said.contains("zzterm"), "{}", said);
                }
                Err(Leak::Unchecked(why)) => prop_assert!(false, "{why}"),
            }
        }
    }

    /// A text the guard refused without naming a line of it is refused whole.
    #[test]
    fn a_hit_that_names_no_line_refuses_the_whole_text() {
        let lines =
            |hits: &[&str]| super::lines(&hits.iter().map(|h| (*h).to_owned()).collect::<Vec<_>>());
        assert_eq!(lines(&[]), vec![Line::Whole]);
        assert_eq!(lines(&["text:0"]), vec![Line::Whole]);
        assert_eq!(lines(&["elsewhere:3"]), vec![Line::Whole]);
        assert_eq!(
            lines(&["text:2", "text:2"]),
            vec![Line::At(NonZeroUsize::MIN.saturating_add(1))]
        );
    }
}
