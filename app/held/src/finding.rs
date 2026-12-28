//! A finding of the secret scanner, and whether its value is a public key.
//!
//! The scanner's `generic-api-key` rule takes a field named `key` that holds 64 hex digits for a
//! secret, because every Ed25519 public key looks random. The guard admits a finding of that rule
//! exactly when its value is a key that a `Signed(object='…', key='…', signature='…')` or a
//! `KeyAdded(genesis='…', actor='…', key='…')` literal of the same file names, wherever in the
//! file the finding is. A value that no such literal names stands.

use std::num::NonZeroUsize;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

const GENERIC_API_KEY: &str = "generic-api-key";

/// The literals that name a public key, per quoting: bare in Rust's text, and inside a JSON string
/// with its quotes escaped. The `key` group is the public key.
static NAMING: LazyLock<[Regex; 4]> = LazyLock::new(|| {
    let hex = |digits: usize| format!("[0-9a-f]{{{digits}}}");
    let [name, signature] = [hex(64), hex(128)];
    let literals = |q: &str| {
        [
            format!(
                r"\bSigned\(object={q}{name}{q}, key={q}(?P<key>{name}){q}, signature={q}{signature}{q}\)"
            ),
            format!(
                r#"\bKeyAdded\(genesis={q}{name}{q}, actor={q}[^'"\\]+{q}, key={q}(?P<key>{name}){q}\)"#
            ),
        ]
    };
    let [signed, added] = literals("'");
    let [signed_in_json, added_in_json] = literals(r#"\\""#);
    [signed, added, signed_in_json, added_in_json]
        .map(|pattern| Regex::new(&pattern).expect("the literals' patterns are fixed"))
});

/// A field and its value of 64 hex digits, which is all that a finding of a public key holds.
static FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\w.\- \t]+\W+(?P<key>[0-9a-f]{64})\W*$").expect("the field's pattern is fixed")
});

/// What the guard does with a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// It is a secret, or cannot be shown to be anything else.
    Stands,
    /// Its value is a key that a `Signed` or a `KeyAdded` literal of the file names.
    PublicKey,
}

/// One row of the scanner's report, the file left to the caller: the line, the bytes of the line
/// it names, and the rule that fired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub line: NonZeroUsize,
    pub rule: String,
    columns: Range<usize>,
}

#[derive(Debug, thiserror::Error)]
#[error(
    "a row of the scanner's report is not <file> <line> <start column> <end column> <rule>: {0:?}"
)]
pub struct Unreadable(String);

impl Finding {
    /// A row `<file>\t<line>\t<start column>\t<end column>\t<rule>` of the scanner's template, as
    /// the file and the finding. The scanner counts columns from 1, the end included, and from
    /// the second line on counts the line break before the line as one more.
    pub fn parse(row: &str) -> Result<(&str, Self), Unreadable> {
        let unreadable = || Unreadable(row.to_owned());
        let mut cells = row.split('\t');
        let (Some(file), Some(line), Some(start), Some(end), Some(rule), None) = (
            cells.next(),
            cells.next(),
            cells.next(),
            cells.next(),
            cells.next(),
            cells.next(),
        ) else {
            return Err(unreadable());
        };
        let line: NonZeroUsize = line.parse().map_err(|_| unreadable())?;
        let skew = usize::from(line.get() > 1);
        let start: usize = start.parse().map_err(|_| unreadable())?;
        let end: usize = end.parse().map_err(|_| unreadable())?;
        let columns = start
            .checked_sub(1 + skew)
            .zip(end.checked_sub(skew))
            .map(|(start, end)| start..end)
            .filter(|columns| !columns.is_empty())
            .ok_or_else(unreadable)?;
        let rule = rule.to_owned();
        Ok((
            file,
            Finding {
                line,
                rule,
                columns,
            },
        ))
    }

    /// Whether the finding's value is a public key, read from `text`, the file the scanner read.
    /// It stands when the rule is another, when its columns hold more than one field of 64 hex
    /// digits, or when no whole and well formed literal of the file names that value.
    #[must_use]
    pub fn judge(&self, text: &str) -> Verdict {
        let value = text
            .split('\n')
            .nth(self.line.get() - 1)
            .and_then(|line| line.get(self.columns.clone()))
            .and_then(|found| FIELD.captures(found))
            .map(|field| field["key"].to_owned());
        let named = |value: String| {
            NAMING
                .iter()
                .any(|literal| literal.captures_iter(text).any(|by| by["key"] == value))
        };
        if self.rule == GENERIC_API_KEY && value.is_some_and(named) {
            Verdict::PublicKey
        } else {
            Verdict::Stands
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Finding, Verdict};

    const KEY: &str = "key=";

    fn signed(quote: &str, object: usize, signature: usize) -> String {
        let q = quote;
        format!(
            "Signed(object={q}{}{q}, {KEY}{q}{}{q}, signature={q}{}{q})",
            "a".repeat(object),
            "b".repeat(64),
            "c".repeat(signature),
        )
    }

    /// The row the scanner reports for the `needle` on line `line` of `text`.
    fn reported(text: &str, line: usize, needle: &str, rule: &str) -> Finding {
        let line_text = text.split('\n').nth(line - 1).expect("a line");
        let start = line_text.find(needle).expect("the needle is on the line");
        let skew = usize::from(line > 1);
        let row = format!(
            "1\t{line}\t{}\t{}\t{rule}",
            start + 1 + skew,
            start + needle.len() + skew
        );
        Finding::parse(&row).expect("a row").1
    }

    fn key_of(literal: &str) -> String {
        let at = literal.find(KEY).expect("the key");
        let field = &literal[at..];
        let quote = if field[KEY.len()..].starts_with('\'') {
            "'"
        } else {
            r#"\""#
        };
        format!("{KEY}{quote}{}{quote}", "b".repeat(64))
    }

    fn verdict(text: &str, line: usize, needle: &str) -> Verdict {
        reported(text, line, needle, "generic-api-key").judge(text)
    }

    #[test]
    fn the_key_of_a_whole_signed_literal_is_a_public_key_in_either_quoting() {
        for quote in ["'", r#"\""#] {
            let literal = signed(quote, 64, 128);
            let key = key_of(&literal);
            assert_eq!(verdict(&literal, 1, &key), Verdict::PublicKey, "{quote}");
            let json = format!("{{\"a\": \"{literal}\", \"b\": 1}}");
            assert_eq!(
                verdict(&json, 1, &key),
                Verdict::PublicKey,
                "{quote} in JSON"
            );
            let later = format!("first\n{json}");
            assert_eq!(
                verdict(&later, 2, &key),
                Verdict::PublicKey,
                "{quote} on line 2"
            );
        }
    }

    #[test]
    fn a_key_that_a_key_added_literal_names_is_public_wherever_the_file_holds_it() {
        let field = format!(r#"key":"{}""#, "b".repeat(64));
        let who = format!(r#"{{"actor":"ada","{field},"type":"Writes"}}"#);
        for quote in ["'", r#"\""#] {
            let added = format!(
                "KeyAdded(genesis={quote}{}{quote}, actor={quote}ada{quote}, {KEY}{quote}{}{quote})",
                "a".repeat(64),
                "b".repeat(64),
            );
            let text = format!("{{\"a\": \"{added}\"}}\n{who}");
            assert_eq!(verdict(&text, 1, &key_of(&added)), Verdict::PublicKey);
            assert_eq!(verdict(&text, 2, &field), Verdict::PublicKey);
            let another = text.replace(&"b".repeat(64), &"d".repeat(64));
            let text = format!("{another}\n{who}");
            assert_eq!(
                verdict(&text, 3, &field),
                Verdict::Stands,
                "a value that no literal names"
            );
        }
    }

    #[test]
    fn anything_else_stands() {
        let literal = signed("'", 64, 128);
        let key = key_of(&literal);
        let other = "api_key='abcdefghijklmnopqrstuvwxyz0123456789abcd'";
        let beside = format!("{literal} {other}");
        assert_eq!(
            verdict(&beside, 1, other),
            Verdict::Stands,
            "a secret beside it"
        );
        assert_eq!(
            verdict(&beside, 1, &key),
            Verdict::PublicKey,
            "and the key beside the secret"
        );
        let bare = format!("{KEY}'{}'", "b".repeat(64));
        assert_eq!(
            verdict(&bare, 1, &bare),
            Verdict::Stands,
            "a key outside a literal"
        );
        for (object, signature) in [(63, 128), (65, 128), (64, 127), (64, 129)] {
            let broken = signed("'", object, signature);
            assert_eq!(
                verdict(&broken, 1, &key),
                Verdict::Stands,
                "{object} {signature}"
            );
        }
        let mixed = signed("'", 64, 128).replace("signature='", "signature=\"");
        assert_eq!(
            verdict(&mixed, 1, &key),
            Verdict::Stands,
            "quotes that differ"
        );
        let upper = literal.replace('b', "B");
        assert_eq!(
            verdict(&upper, 1, &key_of(&upper).replace('b', "B")),
            Verdict::Stands,
            "capitals"
        );
        let object_field = format!("object='{}'", "a".repeat(64));
        assert_eq!(
            verdict(&literal, 1, &object_field),
            Verdict::Stands,
            "the object field"
        );
        let wider = format!("{key}, signature");
        assert_eq!(
            verdict(&literal, 1, &wider),
            Verdict::Stands,
            "more than the key"
        );
        assert_eq!(
            reported(&literal, 1, &key, "private-key").judge(&literal),
            Verdict::Stands
        );
    }

    #[test]
    fn a_row_that_is_not_the_report_is_refused() {
        for row in [
            "",
            "1\t1\t5\t9",
            "1\t1\t5\t9\trule\textra",
            "1\t0\t5\t9\trule",
            "1\t1\tx\t9\trule",
            "1\t1\t0\t9\trule",
            "1\t2\t1\t9\trule",
            "1\t1\t9\t8\trule",
        ] {
            assert!(Finding::parse(row).is_err(), "{row:?}");
        }
    }
}
