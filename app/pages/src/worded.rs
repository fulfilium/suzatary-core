//! The words of one block of an answer: typst's HTML or the source, with a hole where each
//! reference stands and the link that fills it.

use std::ops::Range;

use serde::Serialize;
use suzatary_base::reference::{Reference, mentioned};
use ts_rs::TS;

use crate::named::Names;
use crate::part::ReferenceRun;

/// How the host reads the strings of a block's words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Worded {
    /// Typst's HTML, through the tripwire.
    Drawn(Holed),
    /// The source, as text nodes.
    Source(Holed),
}

/// `start`, then each link with what stands after it. A name is only ever a link's, so it never
/// reaches the string the host parses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub(crate) struct Holed {
    start: String,
    links: Vec<Linked>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub(crate) struct Linked {
    reference: ReferenceRun,
    then: String,
}

impl Worded {
    #[must_use]
    pub(crate) fn drawn(html: &str, names: Names<'_>) -> Worded {
        Worded::Drawn(Holed::of(html, &in_words(html), names))
    }

    #[must_use]
    pub(crate) fn source(text: &str, names: Names<'_>) -> Worded {
        Worded::Source(Holed::of(text, &mentioned(text), names))
    }

    /// A source that quotes code or an equation, where a link would misquote it.
    #[must_use]
    pub(crate) fn verbatim(text: &str) -> Worded {
        Worded::Source(Holed {
            start: text.to_owned(),
            links: Vec::new(),
        })
    }
}

impl Holed {
    fn of(text: &str, found: &[(Range<usize>, Reference)], names: Names<'_>) -> Holed {
        let ends = found
            .iter()
            .skip(1)
            .map(|(place, _)| place.start)
            .chain([text.len()]);
        Holed {
            start: text[..found.first().map_or(text.len(), |(place, _)| place.start)].to_owned(),
            links: found
                .iter()
                .zip(ends)
                .map(|((place, reference), end)| {
                    let then = &text[place.end..end];
                    let mut reference = crate::named::run(reference, names);
                    if let Some(state) = &mut reference.state
                        && goes_on(then)
                    {
                        state.push(',');
                    }
                    Linked {
                        reference,
                        then: then.to_owned(),
                    }
                })
                .collect(),
        }
    }
}

/// Whether the sentence goes on with a word, so that a state set in it (", done") closes with a
/// comma.
fn goes_on(then: &str) -> bool {
    then.starts_with(char::is_whitespace) && then.trim_start().starts_with(char::is_alphanumeric)
}

/// The elements whose words stay as written: a link in a link is no link, and one in code or an
/// equation misquotes it.
const OPAQUE: [&str; 6] = ["a", "code", "math", "pre", "style", "svg"];

/// The references in the words of typst's `html`: none in a tag or in an `OPAQUE` element.
fn in_words(html: &str) -> Vec<(Range<usize>, Reference)> {
    let mut found = Vec::new();
    let mut opaque = 0_usize;
    let mut at = 0;
    while at < html.len() {
        let words = html[at..]
            .find('<')
            .map_or(&html[at..], |n| &html[at..at + n]);
        if opaque == 0 {
            found.extend(
                mentioned(words)
                    .into_iter()
                    .map(|(place, reference)| (at + place.start..at + place.end, reference)),
            );
        }
        at += words.len();
        let tag = tag(&html[at..]);
        at += tag.len();
        let (closes, name) = match tag.strip_prefix("</") {
            Some(name) => (true, name),
            None => (false, tag.strip_prefix('<').unwrap_or(tag)),
        };
        let name = name
            .split(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap_or(name);
        if OPAQUE.contains(&name) {
            opaque = if closes {
                opaque.saturating_sub(1)
            } else {
                opaque + 1
            };
        }
    }
    found
}

/// The tag `html` begins with, up to the `>` outside its attributes' quotes.
fn tag(html: &str) -> &str {
    let mut quoted = None;
    let end = html.find(|c| match (quoted, c) {
        (Some(quote), _) => {
            if c == quote {
                quoted = None;
            }
            false
        }
        (None, '"' | '\'') => {
            quoted = Some(c);
            false
        }
        (None, _) => c == '>',
    });
    end.map_or(html, |n| &html[..=n])
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fmt::Write as _;

    use proptest::prelude::*;

    use crate::named::Known;

    /// A piece of typst's HTML.
    #[derive(Debug, Clone)]
    enum Piece {
        Words(&'static str),
        Named(&'static str, Reference, &'static str),
        /// A reference that is all of its element.
        Alone(&'static str, &'static str, Reference),
        Element(&'static str, &'static str, Vec<Piece>),
    }

    fn reference() -> impl Strategy<Value = Reference> {
        // A thread id may begin or end with a dot, which prose reads as punctuation.
        suzatary_base::arbitrary::reference().prop_filter("a dot at an end", |r| {
            !matches!(r, Reference::Thread { id }
                if id.as_str().starts_with('.') || id.as_str().ends_with('.'))
        })
    }

    fn name() -> impl Strategy<Value = &'static str> {
        prop_oneof![
            prop::sample::select(vec!["p", "strong", "em", "h2", "li", "span", "aside"]),
            prop::sample::select(OPAQUE.to_vec()),
        ]
    }

    fn attribute() -> impl Strategy<Value = &'static str> {
        prop::sample::select(vec![
            "",
            " href=\"#todo:life/y\"",
            " title=\"a > todo:life/y\"",
            " title=\"<a todo:life/y\"",
        ])
    }

    fn piece() -> impl Strategy<Value = Piece> {
        let leaf = prop_oneof![
            prop::sample::select(vec![" ", " and ", " سفر ", " a &lt; b ", " x_todo:life/y "])
                .prop_map(Piece::Words),
            (
                prop::sample::select(vec![" ", "(", "&lt;", "&#39;"]),
                reference(),
                prop::sample::select(vec!["", " ", ". ", ")", ", and", "&#39;"]),
            )
                .prop_map(|(before, r, after)| Piece::Named(before, r, after)),
            (name(), attribute(), reference()).prop_map(|(n, a, r)| Piece::Alone(n, a, r)),
        ];
        leaf.prop_recursive(4, 24, 4, |inner| {
            (name(), attribute(), prop::collection::vec(inner, 0..4))
                .prop_map(|(n, a, inner)| Piece::Element(n, a, inner))
        })
    }

    /// Prints `pieces` into `html`, and into `named` each reference that no opaque element holds.
    fn print(pieces: &[Piece], open: bool, html: &mut String, named: &mut Vec<Reference>) {
        for piece in pieces {
            match piece {
                Piece::Words(words) => html.push_str(words),
                Piece::Named(before, r, after) => {
                    write!(html, "{before}{r}{after}").expect("a string takes words");
                    named.extend(open.then(|| r.clone()));
                }
                Piece::Alone(name, attribute, r) => {
                    write!(html, "<{name}{attribute}>{r}</{name}>").expect("a string takes words");
                    named.extend((open && !OPAQUE.contains(name)).then(|| r.clone()));
                }
                Piece::Element(name, attribute, inner) => {
                    write!(html, "<{name}{attribute}>").expect("a string takes words");
                    print(inner, open && !OPAQUE.contains(name), html, named);
                    write!(html, "</{name}>").expect("a string takes words");
                }
            }
        }
    }

    proptest! {
        /// The links of a block are its references outside code, equations and links, in order;
        /// and the block with each link taken back to its text form is the block as typst wrote it.
        #[test]
        fn a_block_with_its_links_taken_back_is_the_block(
            pieces in prop::collection::vec(piece(), 0..6),
        ) {
            let mut html = String::new();
            let mut named = Vec::new();
            print(&pieces, true, &mut html, &mut named);
            let known = Known::default();
            let names = known.names(None);

            let Worded::Drawn(holed) = Worded::drawn(&html, names) else {
                panic!("typst's HTML is drawn as HTML");
            };

            let runs: Vec<_> = named.iter().map(|r| crate::named::run(r, names)).collect();
            let links: Vec<_> = holed.links.iter().map(|l| l.reference.clone()).collect();
            prop_assert_eq!(links, runs, "{}", &html);
            let back = named.iter().zip(&holed.links).fold(
                holed.start.clone(),
                |back, (r, link)| format!("{back}{r}{}", link.then),
            );
            prop_assert_eq!(back, html);
        }
    }
}
