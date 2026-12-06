//! The door: what the box posts to a public repository, and the one check before it.
//!
//! A status is written to GitHub only from a [`Checked`] text, and only [`publishable`] makes one.

use crate::leak::{CheckError, InText, Leak, Line};
use crate::matcher::{Matcher, Said};
use crate::oid::Oid;
use crate::scratch::Scratch;
use crate::{Error, Outcome, queue};
use std::fmt;
use std::num::NonZeroUsize;

/// The status [`queue::CONTEXT`] on a merge group's head, `success` for green and `failure` for
/// red: where a text is posted.
#[derive(Clone, Debug)]
pub(crate) struct Post {
    pub(crate) head: Oid,
    pub(crate) state: Outcome,
}

impl fmt::Display for Post {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the {} status of {}", queue::CONTEXT, self.head.short())
    }
}

/// Words to post. A `String`, so it is decoded before it is made; one body, with no path, mode or
/// manifest, so it carries no opaque file, link or structure, and nothing in it is admitted.
#[derive(Debug)]
pub(crate) struct Text {
    words: String,
    to: Post,
}

/// A text the door passed. Its field is private to this module, so only [`publishable`] makes
/// one.
#[derive(Debug)]
pub(crate) struct Checked(Text);

/// The one file a text is written to for the guard; a name no path rule reads.
const TEXT: &str = "text";

impl Text {
    #[must_use]
    pub(crate) fn new(words: String, to: Post) -> Text {
        Text { words, to }
    }
}

/// The door: `text` checked against the deployment's lists, every rule and none skipped. A guard
/// that could not run is a refusal, never a pass.
pub(crate) fn publishable(matcher: &Matcher, text: Text) -> Result<Checked, Leak> {
    let unwritten = |why: String| {
        Leak::Unchecked(CheckError::Unwritten {
            to: text.to.clone(),
            why,
        })
    };
    let scratch = Scratch::new().map_err(|e| unwritten(e.to_string()))?;
    let dir = scratch.path().join("tree");
    std::fs::create_dir(&dir)
        .and_then(|()| std::fs::write(dir.join(TEXT), &text.words))
        .map_err(|e| unwritten(e.to_string()))?;
    match matcher.kept(&dir, &text.to) {
        Err(why) => Err(Leak::Unchecked(why)),
        Ok(Said::Clean) => Ok(Checked(text)),
        Ok(Said::Found(hits)) => Err(Leak::Found(InText {
            to: text.to,
            lines: lines(&hits),
        })),
    }
}

/// A text through the door, a refusal as the tool's error: status 1 where the guard found
/// something and 3 where it could not run, its words ended by `then`.
pub(crate) fn text(matcher: &Matcher, text: Text, then: &str) -> Result<Checked, Error> {
    publishable(matcher, text).map_err(|leak| match leak {
        Leak::Found(found) => Error::Said(format!("{found}. {then}")),
        Leak::Unchecked(why) => Error::Unrun(format!("{why}. {then}")),
    })
}

impl Checked {
    /// The arguments of `gh` that post this status on `repo`: the one way the box writes a status.
    pub(crate) fn status(&self, repo: &str) -> Vec<String> {
        let Text { words, to } = &self.0;
        let field = |name: &str, value: &str| ["-f".to_owned(), format!("{name}={value}")];
        let mut args = vec!["api".to_owned(), "--silent".to_owned(), "-X".to_owned()];
        args.extend([
            "POST".to_owned(),
            format!("repos/{repo}/statuses/{}", to.head),
        ]);
        args.extend(field("state", queue::state(to.state)));
        args.extend(field("context", queue::CONTEXT));
        args.extend(field("description", words));
        args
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

#[cfg(test)]
mod tests {
    use super::{Post, Text, publishable};
    use crate::leak::{Leak, Line};
    use crate::matcher::Matcher;
    use crate::oid::Oid;
    use crate::public_tree::Script;
    use crate::scratch::Scratch;
    use proptest::prelude::*;
    use std::num::NonZeroUsize;

    /// A guard over invented fixtures, in `public-tree.sh`'s shape: `--check --strict <dir>` exits
    /// 2 where a file holds `zzunrun`, else prints `file:line` for each line holding `zzterm`,
    /// and exits 1 where it printed any.
    const GUARD: &str = r#"#!/bin/sh
[ "$1" = --check ] && [ "$2" = --strict ] || exit 64
! grep -rq zzunrun "$3" || exit 2
hits="$(cd "$3" && grep -rn zzterm . | cut -d: -f1,2 | sed 's#^\./##')"
[ -n "$hits" ] || exit 0
printf '%s\n' "$hits"
exit 1
"#;

    proptest! {
        /// A refusal names the place of each leak and never the term: texts built around a
        /// marker, which the guard finds on each line that holds it; a status passed is posted
        /// with its words whole.
        #[test]
        fn no_refusal_holds_what_it_found(
            lines in prop::collection::vec(("[a-z ]{0,12}", any::<bool>()), 1..8),
        ) {
            let scratch = Scratch::new().expect("a scratch");
            let script = Script::stub(scratch.program("guard", GUARD));
            let matcher = Matcher::stub("/bin/false".into(), &script);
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
            let to = Post {
                head: Oid::parse(&format!("{:040x}", 7)).expect("an oid"),
                state: crate::Outcome::Red,
            };
            match publishable(&matcher, Text::new(words.clone(), to)) {
                Ok(checked) => {
                    prop_assert!(marked.is_empty());
                    let description = format!("description={words}");
                    prop_assert!(checked.status("example/core").contains(&description));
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

    /// A guard that did not run says nothing, and nothing is posted on it.
    #[test]
    fn a_guard_that_could_not_run_is_a_refusal_never_a_pass() {
        let scratch = Scratch::new().expect("a scratch");
        let script = Script::stub(scratch.program("guard", GUARD));
        let matcher = Matcher::stub("/bin/false".into(), &script);
        let to = Post {
            head: Oid::parse(&format!("{:040x}", 7)).expect("an oid"),
            state: crate::Outcome::Green,
        };
        let unrun = publishable(&matcher, Text::new("zzunrun\n".into(), to));
        assert!(matches!(unrun, Err(Leak::Unchecked(_))), "{unrun:?}");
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
