//! What an answer's Typst says in its words: the references it names there, and the letters typst
//! draws for them. Every kept render's name hashes `answer.rs`, so this reading stands apart.

use std::ops::Range;

use typst_syntax::{LinkedNode, SyntaxKind, SyntaxNode, ast};

use crate::reference::{self, Reference};

/// The references an answer names in its words, each beside its bytes in `source`: none in code,
/// an equation, a comment, a label, a string or a link the answer already makes.
#[must_use]
pub fn mentioned(source: &str) -> Vec<(Range<usize>, Reference)> {
    let mut quoted = Vec::new();
    quotes(&LinkedNode::new(&typst_syntax::parse(source)), &mut quoted);
    let starts = std::iter::once(0).chain(quoted.iter().map(|q| q.end));
    let ends = quoted.iter().map(|q| q.start).chain([source.len()]);
    starts
        .zip(ends)
        .flat_map(|(start, end)| {
            reference::mentioned(&source[start..end])
                .into_iter()
                .map(move |(place, r)| (start + place.start..start + place.end, r))
        })
        .collect()
}

/// The places under `node` whose words are quoted, in order.
fn quotes(node: &LinkedNode<'_>, out: &mut Vec<Range<usize>>) {
    match node.kind() {
        SyntaxKind::Raw
        | SyntaxKind::Equation
        | SyntaxKind::LineComment
        | SyntaxKind::BlockComment
        | SyntaxKind::Label
        | SyntaxKind::Ref
        | SyntaxKind::Str
        | SyntaxKind::Link => out.push(node.range()),
        SyntaxKind::FuncCall
            if node
                .children()
                .next()
                .is_some_and(|callee| callee.leaf_text() == "link") =>
        {
            out.push(node.range());
        }
        _ => node.children().for_each(|child| quotes(&child, out)),
    }
}

/// `words` as typst draws them: `--` is one dash, `...` one ellipsis.
#[must_use]
pub fn drawn(words: &str) -> String {
    fn leaves(node: &SyntaxNode, out: &mut String) {
        if let Some(shorthand) = node.cast::<ast::Shorthand>() {
            out.push(shorthand.get());
        } else {
            out.push_str(node.leaf_text());
            node.children().for_each(|child| leaves(child, out));
        }
    }
    let mut out = String::new();
    leaves(&typst_syntax::parse(words), &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What stands on each side of a reference that is quoted, and of one that is not.
    const QUOTED: [(&str, &str); 7] = [
        (" `", "` "),
        ("\n```\nسفر ", " \n``` "),
        (" $ \"", "\" $ "),
        (" #link(\"https://a.test\")[see ", "] "),
        (" https://a.test/", " "),
        (" /* ", " */ "),
        (" // ", "\n"),
    ];
    const OPEN: [(&str, &str); 5] = [
        (" ", " "),
        (" سفر (", "), "),
        ("\n= ", "\n"),
        ("\n- ", ". "),
        (" #emph[", "] "),
    ];

    proptest::proptest! {
        /// An answer's references are those in its words, each at the bytes that spell it.
        #[test]
        fn a_reference_is_named_in_words_and_never_in_a_quotation(
            pieces in proptest::collection::vec(
                (crate::arbitrary::reference_in_prose(), 0..QUOTED.len() + OPEN.len()),
                0..8,
            )
        ) {
            let mut source = String::new();
            let mut named = Vec::new();
            for (r, shape) in pieces {
                let text = r.to_string();
                let open = shape.checked_sub(QUOTED.len());
                let (before, after) = open.map_or_else(|| QUOTED[shape], |n| OPEN[n]);
                source.push_str(before);
                if open.is_some() {
                    named.push((source.len()..source.len() + text.len(), r));
                }
                source.push_str(&text);
                source.push_str(after);
            }
            proptest::prop_assert_eq!(mentioned(&source), named, "{}", source);
        }
    }
}
