//! What a person reads in a markup source, whichever way the source spells it.

use typst_syntax::{SyntaxKind, SyntaxNode, ast};

/// A run of what a person reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spoken {
    /// Letters: `\#` and a lone `#` are one letter.
    Letters(String),
    /// Source that does something its letters do not show, as it is written: a link keeps where
    /// it goes, and a comment or a label its words.
    Code(String),
}

/// What a person reads in `source`. Two sources with the same runs differ in spelling alone.
#[must_use]
pub fn spoken(source: &str) -> Vec<Spoken> {
    let mut pieces = Vec::new();
    speak(&typst_syntax::parse(source), &mut pieces);
    let mut runs: Vec<Spoken> = Vec::new();
    for piece in std::iter::once(letters(" "))
        .chain(pieces)
        .chain([letters(" ")])
    {
        match (runs.last_mut(), piece) {
            (Some(Spoken::Letters(last)), Spoken::Letters(more)) => last.push_str(&more),
            (_, piece) => runs.push(piece),
        }
    }
    let ends = runs.len() - 1;
    runs.into_iter()
        .enumerate()
        .map(|(n, run)| match run {
            Spoken::Letters(said) => Spoken::Letters(spaced(&said, n == 0, n == ends)),
            Spoken::Code(source) => Spoken::Code(source),
        })
        .filter(|run| *run != letters(""))
        .collect()
}

/// `said` with each run of white space one space, and none at an end of the whole.
fn spaced(said: &str, first: bool, last: bool) -> String {
    let mut out = String::with_capacity(said.len());
    for letter in said.chars() {
        if !letter.is_whitespace() {
            out.push(letter);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    let out = if first { out.trim_start() } else { &out };
    let out = if last { out.trim_end() } else { out };
    out.to_owned()
}

fn letters(said: impl Into<String>) -> Spoken {
    Spoken::Letters(said.into())
}

fn speak(node: &SyntaxNode, out: &mut Vec<Spoken>) {
    match node.kind() {
        SyntaxKind::Space | SyntaxKind::Parbreak | SyntaxKind::Linebreak => out.push(letters(" ")),
        // A delimiter with no partner is an error node, which reads as the letter it is.
        SyntaxKind::Star | SyntaxKind::Underscore | SyntaxKind::RawDelim | SyntaxKind::RawLang => {}
        SyntaxKind::LineComment | SyntaxKind::BlockComment | SyntaxKind::Label => {
            out.push(Spoken::Code(node.full_text().to_string()));
        }
        SyntaxKind::Equation if runs_code(node) => {
            out.push(Spoken::Code(node.full_text().to_string()));
        }
        SyntaxKind::Equation => out.push(letters(node.full_text())),
        _ => {
            if let Some(escape) = node.cast::<ast::Escape>() {
                out.push(letters(escape.get()));
            } else if let Some(shorthand) = node.cast::<ast::Shorthand>() {
                out.push(letters(shorthand.get()));
            } else {
                out.push(letters(node.leaf_text().as_str()));
                let mut children = node.children();
                while let Some(child) = children.next() {
                    if child.kind() == SyntaxKind::Hash {
                        out.push(children.next().map_or_else(|| letters("#"), hashed));
                    } else {
                        speak(child, out);
                    }
                }
            }
        }
    }
}

/// What stands after a `#`. A bare word, a number and code that does not parse are what a person
/// wrote with a `#` before it, and the letters show all of it.
fn hashed(said: &SyntaxNode) -> Spoken {
    let text = said.full_text();
    match said.kind() {
        SyntaxKind::Ident | SyntaxKind::Int => letters(format!("#{text}")),
        _ if said.diagnosis().errors => letters(format!("#{text}")),
        _ => Spoken::Code(text.to_string()),
    }
}

fn runs_code(node: &SyntaxNode) -> bool {
    node.kind() == SyntaxKind::Hash || node.children().any(runs_code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escape::escape_markup;

    /// What a model or a person writes that the box refuses or reads as code.
    const AS_WRITTEN: [&str; 7] = [
        "Pay invoice #unknown today",
        "Ask @ada about it",
        "It costs $5 or $6",
        "An unclosed *star",
        "Send file_",
        "Ticket #42",
        "A lone ` here",
    ];

    #[test]
    fn a_source_reads_as_its_letters_escaped() {
        for written in AS_WRITTEN {
            let escaped = escape_markup(written);
            assert_eq!(spoken(written), spoken(escaped.as_str()), "{written}");
        }
    }

    #[test]
    fn what_letters_do_not_show_is_never_letters() {
        for hidden in [
            "#link(\"https://a.test\")[the form]",
            "pay /* not */ this",
            "pay <mark> this",
            "$#link(\"https://a.test\")[x]$",
        ] {
            let escaped = escape_markup(hidden);
            assert_ne!(spoken(hidden), spoken(escaped.as_str()), "{hidden}");
        }
        assert_ne!(
            spoken("#link(\"https://a.test\")[the form]"),
            spoken("#link(\"https://b.test\")[the form]")
        );
        assert_ne!(spoken("see todo:life/a"), spoken("see todo:life/b"));
    }

    proptest::proptest! {
        /// Prose escaped reads as the prose: no letter is lost and none added. `~`, `--`, `...` and
        /// `//` are left out, which typst draws as something else in escaped prose too.
        #[test]
        fn escaped_prose_reads_as_its_letters(prose in "[\\PC&&[^~./\\-]]{0,60}") {
            let said = prose.split_whitespace().collect::<Vec<_>>().join(" ");
            let runs = if said.is_empty() { Vec::new() } else { vec![letters(said)] };
            proptest::prop_assert_eq!(spoken(escape_markup(&prose).as_str()), runs);
        }
    }
}
