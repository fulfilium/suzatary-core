//! What a red half's logs say: the names of its failed steps and red scenes.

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

/// What a red half's logs say, read once; the names are of the whole logs.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Red {
    /// The steps whose summary row says `<step> FAILED`, each once.
    pub steps: Vec<String>,
    /// The red scenes (`<file>: <scene>`), each once, without their assertions.
    pub scenes: Vec<String>,
}

impl Red {
    #[must_use]
    pub(crate) fn of(log: &str) -> Red {
        let lines: Vec<String> = log.lines().map(plain).collect();
        Red {
            steps: once(lines.iter().filter_map(|line| failed_step(line))),
            scenes: once(lines.iter().filter_map(|line| red_scene(line))),
        }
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

#[cfg(test)]
mod tests {
    use super::{Red, plain};
    use proptest::prelude::*;

    #[test]
    fn escapes_are_removed() {
        assert_eq!(
            plain("\x1b[31;1mred\x1b[0m and \x1b[2K\x1b[1Gplain"),
            "red and plain"
        );
        assert_eq!(plain("\x1b]0;title\x07text\x1b(B"), "text");
        assert_eq!(plain("10%\r50%\r100%"), "100%");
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
