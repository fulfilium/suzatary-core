//! One message as a letter-size page to print: its headers, its words, its attachments' names.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ops::Bound::{Included, Unbounded};

use schemars::JsonSchema;
use serde::Serialize;

use suzatary_base::capability::Rejected;
use suzatary_base::spelling::{plural, shorten};
use suzatary_held::held_value::{self, Hint};
use suzatary_todo::printing::{Print, Printed};
use suzatary_todo::template::{Kept, Library, Output, Template, Unprintable};
use suzatary_triage::mail::verbs::Message;

/// The headers the page prints, in its order, each where the message has it.
const HEADERS: [&str; 5] = ["From", "To", "Cc", "Date", "Subject"];

/// Every string is a stranger's words, which the template places as text and never reads.
static PAGE: Template<MailPage> = Template::new(
    "/mail_page.typ",
    &[("/mail_page.typ", include_str!("mail_page.typ"))],
    Library::Closed,
    Output::Document,
    Kept::Nowhere,
    &[],
);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MailPage {
    headers: Vec<Header>,
    lines: Vec<String>,
    attachments: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
struct Header {
    name: String,
    value: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Unmade {
    #[error("the page could not be written down: {0}")]
    Unprintable(#[from] Unprintable),
    #[error("the typesetter refused the page: {0}")]
    Rejected(Rejected),
    #[error("no letter stands for {}", listed(.0))]
    Undrawn(BTreeSet<String>),
}

impl MailPage {
    /// The page of a message as a model reads it, and of its attachments' names. A held number is
    /// printed as its description, "[SSN ending 3456]".
    #[must_use]
    pub fn of<'a>(message: &Message, attachments: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            headers: HEADERS
                .into_iter()
                .filter_map(|name| {
                    let value = one_line(message.headers.get(name)?);
                    (!value.trim().is_empty()).then(|| Header {
                        name: name.to_owned(),
                        value,
                    })
                })
                .collect(),
            lines: held_value::described(message.body.trim_end())
                .replace("\r\n", "\n")
                .split(is_break)
                .map(lettered)
                .collect(),
            attachments: attachments
                .into_iter()
                .map(|name| one_line(&held_value::withheld(name)))
                .collect(),
        }
    }

    /// What the file is called: the message's subject, as a name every device takes.
    #[must_use]
    pub fn file_name(&self) -> String {
        // With ".pdf", the most characters a placeholder shows of a file's name.
        const LONGEST: usize = 76;
        let subject = self
            .headers
            .iter()
            .find(|header| header.name == "Subject")
            .map_or("", |header| header.value.as_str())
            .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], " ");
        let words = subject.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = shorten(words.trim_matches('.'), LONGEST).trim_end();
        format!("{}.pdf", if name.is_empty() { "email" } else { name })
    }

    /// The page as a file, and the characters no typeface holds. Each run of those is printed as
    /// a count of them, so the file never shows a box where a letter was.
    pub fn printed(&self, print: &dyn Print) -> Result<(Printed, BTreeSet<String>), Unmade> {
        let once = |page: &Self| {
            print
                .print(PAGE.call(page)?.job())
                .map_err(Unmade::Rejected)
        };
        let first = once(self)?;
        if first.undrawn.is_empty() {
            return Ok((first, BTreeSet::new()));
        }
        let second = once(&self.counting(&first.undrawn))?;
        if second.undrawn.is_empty() {
            Ok((second, first.undrawn))
        } else {
            Err(Unmade::Undrawn(second.undrawn))
        }
    }

    fn counting(&self, undrawn: &BTreeSet<String>) -> Self {
        let counted = |text: &String| counting(text, undrawn);
        Self {
            headers: self
                .headers
                .iter()
                .map(|header| Header {
                    name: header.name.clone(),
                    value: counted(&header.value),
                })
                .collect(),
            lines: self.lines.iter().map(counted).collect(),
            attachments: self.attachments.iter().map(counted).collect(),
        }
    }
}

/// Whether the page of `message` and `attachments` prints a held number or code as its description.
#[must_use]
pub fn describes_a_number<'a>(
    message: &'a Message,
    attachments: impl IntoIterator<Item = &'a str>,
) -> bool {
    HEADERS
        .into_iter()
        .filter_map(|name| message.headers.get(name))
        .chain([&message.body])
        .map(Cow::Borrowed)
        .chain(
            attachments
                .into_iter()
                .map(|name| Cow::Owned(held_value::withheld(name))),
        )
        .any(|text| {
            held_value::spellings(&text)
                .any(|(_, spelling)| matches!(spelling.hint, Hint::Number { .. }))
        })
}

/// The first of `characters`, and how many more there are.
#[must_use]
pub fn listed(characters: &BTreeSet<String>) -> String {
    const SHOWN: usize = 20;
    let shown: Vec<String> = characters.iter().take(SHOWN).cloned().collect();
    let shown = shown.join(" ");
    match characters.len().saturating_sub(SHOWN) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// `text` with each run of `undrawn` characters written as "[3 characters not drawn]". A character
/// is taken with its marks, so "1" with a mark no typeface holds leaves every plain "1" standing.
fn counting(text: &str, undrawn: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(next) = rest.chars().next() {
        let mut count = 0_usize;
        while let Some(after) = without_one(rest, undrawn) {
            count += 1;
            rest = after;
        }
        if count == 0 {
            out.push(next);
            rest = &rest[next.len_utf8()..];
        } else {
            let noun = plural(count, "character", "characters");
            out.extend(["[", &count.to_string(), " ", noun, " not drawn]"]);
        }
    }
    out
}

/// What follows the longest of `undrawn` that `text` starts with. A stranger chooses how many of
/// `undrawn` there are, so this looks them up in their order and never walks them all.
fn without_one<'t>(text: &'t str, undrawn: &BTreeSet<String>) -> Option<&'t str> {
    let mut upto = text;
    loop {
        let nearest = undrawn
            .range::<str, _>((Unbounded, Included(upto)))
            .next_back()?;
        if let Some(after) = text.strip_prefix(nearest.as_str()) {
            return Some(after);
        }
        let shared = upto
            .chars()
            .zip(nearest.chars())
            .take_while(|(one, other)| one == other)
            .map(|(one, _)| one.len_utf8())
            .sum();
        upto = &upto[..shared];
    }
}

/// The characters Unicode breaks a line at, which typst breaks one at too.
fn is_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// `text` without its control characters, which have no letter to draw, except a tab.
fn lettered(text: &str) -> String {
    text.chars()
        .filter(|c| *c == '\t' || !c.is_control())
        .collect()
}

/// `text` on one line, without the controls that turn a direction by hand: they would show a file
/// name or an address as another one. A right-to-left name needs none of them.
fn one_line(text: &str) -> String {
    lettered(&held_value::described(text).replace(is_break, " ")).replace(
        |c| matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'),
        "",
    )
}
