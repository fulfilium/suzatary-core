//! The words of one block of an answer: typst's HTML or the source, with a hole where each
//! reference stands and the link that fills it.

use std::ops::Range;

use serde::Serialize;
use suzatary_base::reference::{Reference, mentions, word};
use suzatary_base::wording;
use suzatary_held::held_value::described;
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

/// `start`, then each link with what stands after it. The name a page holds is in the link alone,
/// so it never reaches the string the host parses.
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
    /// `source`'s block, as typst drew it.
    #[must_use]
    pub(crate) fn drawn(source: &str, html: &str, names: Names<'_>) -> Worded {
        Worded::Drawn(Holed::of(html, &in_words(source, html), names))
    }

    /// A block that has no HTML, with each held value's placeholder described.
    #[must_use]
    pub(crate) fn source(source: &str, names: Names<'_>) -> Worded {
        let source = described(source);
        Worded::Source(Holed::of(&source, &wording::mentioned(&source), names))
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
                    let mut reference = crate::named::run(reference, names);
                    if let Some(state) = &mut reference.state
                        && goes_on(&text[place.end..])
                    {
                        state.push(',');
                    }
                    Linked {
                        reference,
                        then: text[place.end..end].to_owned(),
                    }
                })
                .collect(),
        }
    }
}

/// The elements a sentence runs through.
const INLINE: [&str; 5] = ["a", "code", "em", "span", "strong"];

/// Whether the sentence goes on with a word after a space, through emphasis in either form, so
/// that a state set in it (", done") closes with a comma.
fn goes_on(mut rest: &str) -> bool {
    let mut spaced = false;
    loop {
        let words = rest.trim_start();
        spaced |= words.len() < rest.len();
        let mark = match words.chars().next() {
            Some('<') if INLINE.contains(&element(tag(words))) => tag(words).len(),
            Some('*' | '_') => 1,
            next => return spaced && next.is_some_and(char::is_alphanumeric),
        };
        rest = &words[mark..];
    }
}

/// The elements whose words stay as written: a link in a link is no link, and one in code or an
/// equation misquotes it.
const OPAQUE: [&str; 6] = ["a", "code", "math", "pre", "style", "svg"];

/// The references of `source` in the words of its `html`: none in a tag or in an `OPAQUE` element.
/// Each is looked for as typst draws it, because the drawn words of `todo:life/a--b` alone would
/// read as `todo:life/a`.
fn in_words(source: &str, html: &str) -> Vec<(Range<usize>, Reference)> {
    let named: Vec<(String, Reference)> = mentions(source)
        .into_iter()
        .map(|reference| (wording::drawn(&reference.to_string()), reference))
        .collect();
    let mut found = Vec::new();
    if named.is_empty() {
        return found;
    }
    let mut opaque = 0_i32;
    let mut at = 0;
    while at < html.len() {
        let end = html[at..].find('<').map_or(html.len(), |n| at + n);
        if opaque == 0 {
            found.extend(
                spelled(&html[at..end], &named)
                    .map(|(place, r)| (at + place.start..at + place.end, r.clone())),
            );
        }
        let tag = tag(&html[end..]);
        at = end + tag.len();
        if OPAQUE.contains(&element(tag)) {
            opaque += if tag.starts_with("</") { -1 } else { 1 };
        }
    }
    found
}

/// Where `words` spell one of `named`, the longest where several begin.
fn spelled<'a>(
    words: &'a str,
    named: &'a [(String, Reference)],
) -> impl Iterator<Item = (Range<usize>, &'a Reference)> {
    let mut free = 0;
    words.char_indices().filter_map(move |(at, _)| {
        if at < free || words[..at].bytes().next_back().is_some_and(word) {
            return None;
        }
        let (text, reference) = named
            .iter()
            .filter(|(text, _)| words[at..].starts_with(text))
            .max_by_key(|(text, _)| text.len())?;
        free = at + text.len();
        Some((at..free, reference))
    })
}

/// The name of the element that `tag` opens or closes.
fn element(tag: &str) -> &str {
    let name = tag.trim_start_matches(['<', '/']);
    &name[..name
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(name.len())]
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

    use suzatary_base::arbitrary::reference_in_prose;
    use suzatary_todo::wire::todo::EntryState;

    use crate::named::{Titled, Titles};

    /// A piece of typst's HTML.
    #[derive(Debug, Clone)]
    enum Piece {
        Words(&'static str),
        Named(&'static str, Reference, &'static str),
        /// A reference that is all of its element.
        Alone(&'static str, &'static str, Reference),
        Element(&'static str, &'static str, Vec<Piece>),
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
                reference_in_prose(),
                prop::sample::select(vec!["", " ", ". ", ")", ", and", "&#39;"]),
            )
                .prop_map(|(before, r, after)| Piece::Named(before, r, after)),
            (name(), attribute(), reference_in_prose()).prop_map(|(n, a, r)| Piece::Alone(n, a, r)),
        ];
        leaf.prop_recursive(4, 24, 4, |inner| {
            (name(), attribute(), prop::collection::vec(inner, 0..4))
                .prop_map(|(n, a, inner)| Piece::Element(n, a, inner))
        })
    }

    /// What `print` writes: the drawn block, its source's references, and those of them that no
    /// opaque element holds.
    #[derive(Default)]
    struct Printed {
        html: String,
        source: String,
        named: Vec<Reference>,
    }

    impl Printed {
        fn reference(&mut self, r: &Reference, open: bool) {
            self.html.push_str(&wording::drawn(&r.to_string()));
            write!(self.source, "{r} ").expect("a string takes words");
            self.named.extend(open.then(|| r.clone()));
        }
    }

    fn print(pieces: &[Piece], open: bool, out: &mut Printed) {
        for piece in pieces {
            match piece {
                Piece::Words(words) => out.html.push_str(words),
                Piece::Named(before, r, after) => {
                    out.html.push_str(before);
                    out.reference(r, open);
                    out.html.push_str(after);
                }
                Piece::Alone(name, attribute, r) => {
                    write!(out.html, "<{name}{attribute}>").expect("a string takes words");
                    out.reference(r, open && !OPAQUE.contains(name));
                    write!(out.html, "</{name}>").expect("a string takes words");
                }
                Piece::Element(name, attribute, inner) => {
                    write!(out.html, "<{name}{attribute}>").expect("a string takes words");
                    print(inner, open && !OPAQUE.contains(name), out);
                    write!(out.html, "</{name}>").expect("a string takes words");
                }
            }
        }
    }

    proptest! {
        /// The links of a block are its references outside code, equations and links, in order,
        /// each with the name the page holds; and the block with each link taken back to its text
        /// form is the block as typst drew it.
        #[test]
        fn a_block_with_its_links_taken_back_is_the_block(
            pieces in prop::collection::vec(piece(), 0..6),
            state in prop::sample::select(vec![EntryState::Open, EntryState::Completed]),
        ) {
            let mut printed = Printed::default();
            print(&pieces, true, &mut printed);
            let Printed { html, source, named } = printed;
            let titles: Titles = named
                .iter()
                .filter_map(|r| match r {
                    Reference::Todo(todo) => {
                        let title = "<b>todo:life/y</b>".to_owned();
                        Some((todo.id.as_str().to_owned(), Titled { title, state }))
                    }
                    _ => None,
                })
                .collect();
            let names = Names::of(&titles, None);

            let Worded::Drawn(holed) = Worded::drawn(&source, &html, names) else {
                panic!("typst's HTML is drawn as HTML");
            };

            let runs: Vec<_> = named.iter().map(|r| crate::named::run(r, names)).collect();
            let links: Vec<_> = holed
                .links
                .iter()
                .map(|l| ReferenceRun {
                    state: l.reference.state.as_ref().map(|s| s.trim_end_matches(',').to_owned()),
                    ..l.reference.clone()
                })
                .collect();
            prop_assert_eq!(links, runs, "{}", &html);
            let back = named.iter().zip(&holed.links).fold(
                holed.start.clone(),
                |back, (r, link)| back + &wording::drawn(&r.to_string()) + &link.then,
            );
            prop_assert_eq!(back, html);
        }
    }
}
