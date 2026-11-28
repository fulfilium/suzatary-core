//! What a red half's logs say: the names of its failed steps and red scenes, and the lines to show.

/// The most lines a failed job prints.
pub(crate) const MOST: usize = 40;

/// The gate's own summary of its failed steps, which ends at the first line of a [`TAIL`].
const BLOCK: &str = "==> the failing steps' last lines";
const TAIL: [&str; 3] = ["size: ", "free after the gate: ", "##["];
/// Lines under a failed e2e test that are read for its reason.
const UNDER: usize = 6;

/// A line without its escape sequences and without what a carriage return overwrote.
#[must_use]
pub(crate) fn plain(line: &str) -> String {
    let line = line
        .rsplit('\r')
        .find(|part| !part.is_empty())
        .unwrap_or("");
    let mut out = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match chars.next() {
            // CSI: parameters, intermediates, then one final byte.
            Some('[') => {
                while chars.next_if(|c| ('\x20'..='\x3f').contains(c)).is_some() {}
                chars.next_if(|c| ('\x40'..='\x7e').contains(c));
            }
            // OSC: up to a bell or a string terminator.
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\x07' || (c == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            // A two-byte escape, or one with intermediates (`ESC ( B`).
            Some(c) if ('\x20'..='\x2f').contains(&c) => {
                while chars.next_if(|c| ('\x20'..='\x2f').contains(c)).is_some() {}
                chars.next();
            }
            _ => {}
        }
    }
    out
}

/// A word of the line, without punctuation around it.
fn has_word(line: &str, words: &[&str]) -> bool {
    line.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .any(|w| words.contains(&w))
}

/// A line that says by itself that something failed.
fn fails(line: &str) -> bool {
    line.contains("FAILED")
        || line.contains("panicked at")
        || line.starts_with("error")
        || line.starts_with("##[error]")
        || line.trim_start().starts_with("-->")
        || ((line.starts_with("train:") || line.starts_with("merge-gate"))
            && has_word(line, &["red", "refused"]))
}

/// A failed test of an e2e scene or of TAP.
fn test_failed(line: &str) -> bool {
    line.contains('✖') || line.contains("not ok")
}

/// What a red half's logs say, read once. The names are of the whole logs and are not capped; the
/// lines to show are what a person reads, and alone are capped.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Red {
    /// The steps whose summary row says `<step> FAILED`, each once.
    pub steps: Vec<String>,
    /// The red scenes (`<file>: <scene>`), each once, without their assertions.
    pub scenes: Vec<String>,
    pub shown: Vec<String>,
}

impl Red {
    #[must_use]
    pub fn of(log: &str) -> Red {
        let lines: Vec<String> = log.lines().map(plain).collect();
        Red {
            steps: once(lines.iter().filter_map(|line| failed_step(line))),
            scenes: once(lines.iter().filter_map(|line| red_scene(line))),
            shown: failing_lines(log),
        }
    }

    /// `self` and then `later`: names each once, the lines of both.
    pub(crate) fn then(&mut self, later: Red) {
        self.steps = once(self.steps.drain(..).chain(later.steps));
        self.scenes = once(self.scenes.drain(..).chain(later.scenes));
        self.shown.extend(later.shown);
    }
}

fn once(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut once: Vec<String> = Vec::new();
    for name in names {
        if !once.contains(&name) {
            once.push(name);
        }
    }
    once
}

/// The step of a summary row `<step> FAILED (<status>)`.
fn failed_step(line: &str) -> Option<String> {
    let (step, rest) = line.split_once(char::is_whitespace)?;
    let named = step.starts_with(|c: char| c.is_ascii_lowercase())
        && step
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    (named && rest.trim_start().starts_with("FAILED")).then(|| step.to_owned())
}

/// The scene of a line `✖ <file>: <scene> (<n>ms)`.
fn red_scene(line: &str) -> Option<String> {
    let rest = line.trim_start().strip_prefix("✖ ")?;
    let (name, took) = rest.rsplit_once(" (")?;
    let (file, scene) = name.split_once(": ")?;
    let named = !file.is_empty() && file.chars().all(|c| c.is_ascii_lowercase());
    let timed = took
        .strip_suffix("ms)")
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '.'));
    (named && timed && !scene.is_empty()).then(|| name.replace('`', ""))
}

/// The lines of `log` that say why it failed, in its order, each once, at most [`MOST`]: the gate's
/// own block of failing steps where the log holds one, else a test's `FAILED` and `panicked at`
/// lines, a compiler's `error` with its `-->` place, an e2e test's name with its `Error:` and the
/// lines under it up to the stack, and a `train:` or `merge-gate` line that says red or refused.
#[must_use]
pub(crate) fn failing_lines(log: &str) -> Vec<String> {
    let lines: Vec<String> = log.lines().map(plain).collect();
    let picked = match lines.iter().position(|line| line == BLOCK) {
        Some(at) => {
            let block = &lines[at..];
            let end = block[1..]
                .iter()
                .position(|line| TAIL.iter().any(|p| line.starts_with(p)));
            block[..end.map_or(block.len(), |n| n + 1)].to_vec()
        }
        None => scan(&lines),
    };
    let mut once: Vec<String> = Vec::new();
    for line in picked {
        if !once.contains(&line) {
            once.push(line);
        }
    }
    once.truncate(MOST);
    once
}

fn scan(lines: &[String]) -> Vec<String> {
    let mut picked = Vec::new();
    let mut under = 0;
    for line in lines {
        if under > 0
            && line.starts_with(char::is_whitespace)
            && !line.trim_start().starts_with("at ")
        {
            picked.push(line.clone());
            under -= 1;
            continue;
        }
        under = 0;
        if test_failed(line) {
            picked.push(line.clone());
            under = UNDER;
        } else if fails(line) {
            picked.push(line.clone());
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::{MOST, Red, failing_lines, plain};
    use proptest::prelude::*;

    fn lines(log: &str) -> Vec<String> {
        failing_lines(log)
    }

    #[test]
    fn escapes_are_removed() {
        assert_eq!(
            plain("\x1b[31;1mred\x1b[0m and \x1b[2K\x1b[1Gplain"),
            "red and plain"
        );
        assert_eq!(plain("\x1b]0;title\x07text\x1b(B"), "text");
        assert_eq!(plain("10%\r50%\r100%"), "100%");
    }

    #[test]
    fn a_failed_test_and_its_panic() {
        let log = "running 2 tests\ntest a ... ok\ntest b ... FAILED\n\nfailures:\n\n---- b stdout ----\nthread 'b' panicked at src/x.rs:3:5:\nassertion failed\n\ntest result: FAILED. 1 passed; 1 failed\n";
        assert_eq!(
            lines(log),
            [
                "test b ... FAILED",
                "thread 'b' panicked at src/x.rs:3:5:",
                "test result: FAILED. 1 passed; 1 failed"
            ]
        );
    }

    #[test]
    fn a_compiler_error_with_its_place() {
        let log = "   Compiling x v0.1.0\nerror[E0308]: mismatched types\n  --> src/x.rs:4:9\n   |\n4  |     let a: u8 = \"s\";\nwarning: unused\n";
        assert_eq!(
            lines(log),
            ["error[E0308]: mismatched types", "  --> src/x.rs:4:9"]
        );
    }

    #[test]
    fn an_e2e_scene_stops_at_the_stack() {
        let log = "\x1b[32m✔ list: a row (12ms)\x1b[39m\n\x1b[31m✖ inbox: it opens (240ms)\x1b[39m\n  Error: waited for it\n    last: false\n      at Context.<anonymous> (file:///b.mjs:1:1)\n  Error: not read\nnext line\n";
        assert_eq!(
            lines(log),
            [
                "✖ inbox: it opens (240ms)",
                "  Error: waited for it",
                "    last: false"
            ]
        );
    }

    #[test]
    fn a_train_line_says_red_or_refused() {
        let log = "train: building\ntrain: tree half is red\nmerge-gate: clippy refused\nmerge-gate: tired\n";
        assert_eq!(
            lines(log),
            ["train: tree half is red", "merge-gate: clippy refused"]
        );
    }

    #[test]
    fn the_gates_block_stands_alone() {
        let log = "error[E1]: early\n==> the failing steps' last lines\n--- clippy\nerror[E1]: early\nsize: rust 1\nerror[E2]: after\n";
        assert_eq!(
            lines(log),
            [
                "==> the failing steps' last lines",
                "--- clippy",
                "error[E1]: early"
            ]
        );
    }

    #[test]
    fn lines_are_once_and_at_most_forty() {
        let names: Vec<String> = (0..100)
            .map(|n| format!("t{} ... FAILED", n % 60))
            .collect();
        let log = names.join("\nt0 ... FAILED\n");
        let got = lines(&log);
        assert_eq!(got.len(), MOST);
        assert_eq!(
            (got[0].as_str(), got[1].as_str()),
            ("t0 ... FAILED", "t1 ... FAILED")
        );
    }

    /// A line of a generated log: noise, a failing line, an assertion of a scene, a summary row.
    fn line() -> impl Strategy<Value = String> {
        prop_oneof![
            Just("ok line".to_owned()),
            (0..9u8).prop_map(|n| format!("t{n} ... FAILED")),
            (0..9u8).prop_map(|n| format!("error[E{n}]: early")),
            (0..9u8).prop_map(|n| format!("\u{1b}[31m✖ page: scene {n} (12ms)\u{1b}[39m")),
            (0..9u8).prop_map(|n| format!("  Error: ASSERT{n} quoted")),
        ]
    }

    fn log(before: &[String], rows: &[u8], block: bool) -> String {
        let mut parts = before.to_vec();
        parts.extend(rows.iter().map(|n| format!("step-{n}   FAILED (1)")));
        let mut log = parts.join("\n");
        if block {
            log += "\n==> the failing steps' last lines\n--- step-1\nsize: rust 1\n";
        }
        log
    }

    proptest! {
        #[test]
        fn every_failed_row_is_a_step_whatever_stands_before_it(
            before in prop::collection::vec(line(), 0..120),
            rows in prop::collection::vec(0..9u8, 1..5),
            block in any::<bool>(),
        ) {
            let red = Red::of(&log(&before, &rows, block));
            for n in rows {
                let name = format!("step-{n}");
                prop_assert!(red.steps.contains(&name), "{name}");
            }
        }

        #[test]
        fn the_lines_shown_never_exceed_the_cap(
            before in prop::collection::vec(line(), 0..200),
            block in any::<bool>(),
        ) {
            prop_assert!(Red::of(&log(&before, &[], block)).shown.len() <= MOST);
        }

        #[test]
        fn no_assertion_is_in_a_name(before in prop::collection::vec(line(), 0..120)) {
            let red = Red::of(&log(&before, &[1], false));
            for name in red.steps.iter().chain(&red.scenes) {
                prop_assert!(!name.contains("ASSERT") && !name.contains('`'), "{name}");
            }
        }
    }

    #[test]
    fn names_are_of_the_whole_log() {
        let red = Red::of(
            "\u{1b}[31m✖ page: a scene (12ms)\u{1b}[39m\n  Error: quoted\nclippy   FAILED (101)\n",
        );
        assert_eq!(red.steps, ["clippy"]);
        assert_eq!(red.scenes, ["page: a scene"]);
    }
}
