//! A text read once into the spans a reader is shown: words, held values, references and web
//! addresses. The page sends the spans as `ProseRun`s, and the host only draws them.

use std::ops::Range;

use suzatary_base::reference::{Reference, mentioned};
use suzatary_held::held_value::{Hint, Reach, spellings};

use crate::named::Names;
use crate::part::{HeldReach, ProseRun};

#[derive(Debug, Clone)]
pub(crate) enum Span<'a> {
    Text,
    /// A held value's placeholder, its handle as written: only the box reads a handle.
    Held(Hint, Reach<String>),
    Reference(Reference, Names<'a>),
    Url,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Grammar<'a> {
    Held,
    References(Names<'a>),
    Urls,
}

impl<'a> Grammar<'a> {
    fn find(self, text: &str) -> Vec<(Range<usize>, Span<'a>)> {
        match self {
            Grammar::Held => spellings(text)
                .map(|(place, spelling)| {
                    (
                        place,
                        Span::Held(spelling.hint, spelling.reach.map(str::to_owned)),
                    )
                })
                .collect(),
            Grammar::References(names) => mentioned(text)
                .into_iter()
                .map(|(place, reference)| (place, Span::Reference(reference, names)))
                .collect(),
            Grammar::Urls => urls(text)
                .into_iter()
                .map(|place| (place, Span::Url))
                .collect(),
        }
    }
}

/// `text` divided into spans whose places cover it in order. Each grammar reads only the text
/// the grammars before it left, so a placeholder is never split by a reference in its file's name.
#[must_use]
pub(crate) fn spans<'a>(text: &str, grammars: &[Grammar<'a>]) -> Vec<(Range<usize>, Span<'a>)> {
    grammars
        .iter()
        .fold(within(0..text.len(), Vec::new()), |spans, grammar| {
            spans
                .into_iter()
                .flat_map(|(place, span)| match span {
                    Span::Text => {
                        let found = grammar.find(&text[place.clone()]);
                        within(place, found)
                    }
                    found => vec![(place, found)],
                })
                .collect()
        })
}

/// `found`, read within `place`, moved to it, with the words between as text.
fn within(
    place: Range<usize>,
    found: Vec<(Range<usize>, Span<'_>)>,
) -> Vec<(Range<usize>, Span<'_>)> {
    let mut out = Vec::with_capacity(found.len() * 2 + 1);
    let mut at = place.start;
    for (at_found, span) in found {
        let moved = at_found.start + place.start..at_found.end + place.start;
        if moved.start > at {
            out.push((at..moved.start, Span::Text));
        }
        at = moved.end;
        out.push((moved, span));
    }
    if at < place.end {
        out.push((at..place.end, Span::Text));
    }
    out
}

/// Each `http://` or `https://` address of `text`: the scheme and every character after it up to
/// a space or one of `<>"'`, as the browser's `\s` and that class read it.
fn urls(text: &str) -> Vec<Range<usize>> {
    let ends = |c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '\u{feff}');
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find("http") {
        let start = from + found;
        let rest = &text[start + 4..];
        let scheme = if rest.starts_with("://") {
            7
        } else if rest.starts_with("s://") {
            8
        } else {
            from = start + 4;
            continue;
        };
        let body = &text[start + scheme..];
        let len = body.find(ends).unwrap_or(body.len());
        if len == 0 {
            from = start + scheme;
            continue;
        }
        out.push(start..start + scheme + len);
        from = start + scheme + len;
    }
    out
}

impl Span<'_> {
    #[must_use]
    pub(crate) fn run(self, text: &str, place: Range<usize>) -> ProseRun {
        let words = text[place].to_owned();
        match self {
            Span::Text => ProseRun::Text { text: words },
            Span::Reference(reference, names) => {
                ProseRun::Reference(crate::named::run(&reference, names))
            }
            Span::Url => ProseRun::Url { url: words },
            Span::Held(hint, reach) => {
                let reach = match reach {
                    Reach::Revealable(handle) => HeldReach::Revealable { handle },
                    Reach::Withheld => HeldReach::Withheld,
                };
                match hint {
                    Hint::Number { kind, digits } => ProseRun::HeldNumber {
                        kind: kind.name().to_owned(),
                        digits,
                        reach,
                    },
                    Hint::File { name, size } => ProseRun::HeldFile { name, size, reach },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;

    use crate::named::Known;

    /// The words around a reference: any script, punctuation, a placeholder and an address.
    fn around() -> impl Strategy<Value = String> {
        prop_oneof![
            Just(String::new()),
            Just(" ".to_owned()),
            Just("see ".to_owned()),
            Just("(".to_owned()),
            Just(", ".to_owned()),
            Just("سفر ".to_owned()),
            Just("[SSN ending 3456 · withheld] ".to_owned()),
            Just("https://example.test/a ".to_owned()),
        ]
    }

    fn after() -> impl Strategy<Value = String> {
        prop_oneof![
            Just(String::new()),
            Just(" ".to_owned()),
            Just(". ".to_owned()),
            Just(", and".to_owned()),
            Just(")".to_owned()),
            Just(" سفر".to_owned()),
            Just(" https://example.test/b".to_owned()),
        ]
    }

    proptest! {
        /// A reference `Reference` prints, set in a turn's words, is split back out of them as the
        /// same reference at the same place, whatever stands around it: the page links what the
        /// model wrote, and nothing else.
        #[test]
        fn a_printed_reference_is_split_back_as_itself(
            reference in suzatary_base::arbitrary::reference(),
            before in around(),
            behind in after(),
        ) {
            let printed = reference.to_string();
            // A thread id may begin or end with a dot, which prose reads as punctuation.
            prop_assume!(!matches!(&reference, Reference::Thread { id }
                if id.as_str().starts_with('.') || id.as_str().ends_with('.')));
            let text = format!("{before}{printed}{behind}");
            let known = Known::default();
            let grammars = [Grammar::Held, Grammar::References(known.names(None)), Grammar::Urls];
            let found: Vec<_> = spans(&text, &grammars)
                .into_iter()
                .filter_map(|(place, span)| match span {
                    Span::Reference(reference, _) => Some((place, reference)),
                    Span::Text | Span::Held(..) | Span::Url => None,
                })
                .collect();
            let at = before.len();
            prop_assert_eq!(found, vec![(at..at + printed.len(), reference)]);
        }

        /// The spans' places divide the text byte for byte, whoever wrote it and in whichever
        /// grammars it is read, so the page never misquotes a model.
        #[test]
        fn the_spans_divide_the_text(pieces in proptest::collection::vec(piece(), 0..8)) {
            let text: String = pieces.concat();
            let known = Known::default();
            let names = known.names(None);
            let all = [Grammar::Held, Grammar::References(names), Grammar::Urls];
            for grammars in [&all[..0], &all[..1], &all[1..2], &all[..]] {
                let mut at = 0;
                for (place, _) in spans(&text, grammars) {
                    prop_assert!(place.start == at && place.end > place.start, "{text:?}");
                    at = place.end;
                }
                prop_assert_eq!(at, text.len());
            }
        }
    }

    /// Pieces a model's words are made of: words in any script, references, placeholders and
    /// addresses, each whole or cut short, so a span can begin and end anywhere.
    fn piece() -> impl Strategy<Value = String> {
        prop_oneof![
            "[ a-z.,:/\\[\\]·-]{0,6}",
            Just("سفر ".to_owned()),
            Just("todo:life/x".to_owned()),
            Just("mail:0a1b2c3d".to_owned()),
            Just("thread:abc.".to_owned()),
            Just("note:a-b/3".to_owned()),
            Just("https://a.test/".to_owned()),
            Just("http".to_owned()),
            Just("[SSN ending 3456 · withheld]".to_owned()),
            Just(
                "[verification code · tap to show · held:Zm9ybS0xQGV4YW1wbGUudGVzdA.1]".to_owned()
            ),
            Just("[SSN ending 3456 · tap to show · held:bad base64!.0]".to_owned()),
            Just("[file w2.pdf, 4.0 KB · withheld]".to_owned()),
            Just("[SSN ending 3456 · tap to show ·".to_owned()),
        ]
    }

    /// Only an `http` or `https` address is linked, and the words around it stay as written.
    #[test]
    fn only_a_web_address_is_linked() {
        fn linked(text: &str) -> Vec<&str> {
            urls(text).into_iter().map(|at| &text[at]).collect()
        }
        assert_eq!(
            linked("Sign in at https://example.test/devicelogin and enter the code."),
            ["https://example.test/devicelogin"]
        );
        assert_eq!(
            linked("try http://example.test/x"),
            ["http://example.test/x"]
        );
        assert_eq!(
            linked("<https://a.test>\"https://b.test\""),
            ["https://a.test", "https://b.test"]
        );
        for text in [
            "run javascript:alert(1) now",
            "open data:text/html,<script>1</script> now",
            "https:// alone",
            "httpx://a.test",
            "http",
        ] {
            assert!(linked(text).is_empty(), "{text}");
        }
    }
}
