//! A finding of the secret scanner, and whether it is the public key of a signed object.
//!
//! The scanner's `generic-api-key` rule takes `key='<64 hex>'` of a `Signed(object='…', key='…',
//! signature='…')` literal for a secret, because every Ed25519 public key looks random. The guard
//! admits a finding of that rule exactly when the text at its columns is that field of that
//! literal, so a finding elsewhere on the same line stands.

use std::num::NonZeroUsize;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

const GENERIC_API_KEY: &str = "generic-api-key";

/// A `Signed` literal per quoting: bare in Rust's text, and inside a JSON string with its quotes
/// escaped. Its `key` group is the field the scanner reports.
static SIGNED: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    ["'", r#"\\""#].map(|quote| {
        Regex::new(&format!(
            r"\bSigned\(object={quote}[0-9a-f]{{64}}{quote}, (?P<key>key={quote}[0-9a-f]{{64}}{quote}), signature={quote}[0-9a-f]{{128}}{quote}\)"
        ))
        .expect("the Signed literal's pattern is fixed")
    })
});

/// What the guard does with a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// It is a secret, or cannot be shown to be anything else.
    Stands,
    /// It is the key field of a `Signed` literal: a public key.
    SignedKey,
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

    /// Whether the finding is the key field of a `Signed` literal, read from `text`, the file the
    /// scanner read. It stands when the rule is another, when its columns are not exactly that
    /// field, or when the literal is not whole and well formed.
    #[must_use]
    pub fn judge(&self, text: &str) -> Verdict {
        let Some(line) = text.split('\n').nth(self.line.get() - 1) else {
            return Verdict::Stands;
        };
        let signed_key = self.rule == GENERIC_API_KEY
            && SIGNED.iter().any(|literal| {
                literal.captures_iter(line).any(|found| {
                    found
                        .name("key")
                        .is_some_and(|key| key.range() == self.columns)
                })
            });
        if signed_key {
            Verdict::SignedKey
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
            assert_eq!(verdict(&literal, 1, &key), Verdict::SignedKey, "{quote}");
            let json = format!("{{\"a\": \"{literal}\", \"b\": 1}}");
            assert_eq!(
                verdict(&json, 1, &key),
                Verdict::SignedKey,
                "{quote} in JSON"
            );
            let later = format!("first\n{json}");
            assert_eq!(
                verdict(&later, 2, &key),
                Verdict::SignedKey,
                "{quote} on line 2"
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
            Verdict::SignedKey,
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
