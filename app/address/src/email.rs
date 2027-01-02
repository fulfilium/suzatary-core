//! The one recogniser of an email address, parsed once into an [`Address`].
//!
//! It reads what a mail reader shows as an address: a local part (a run of letters, digits and
//! the characters RFC 5322 allows, in any script, or a quoted string), an at sign (`@`, `＠` or
//! `﹫`), and a dotted domain of letters in any script or an IP literal. Format characters
//! (zero-width spaces, joiners, soft hyphens) are invisible, so they may sit anywhere inside a
//! word or beside the at sign. White space beside the at sign is read, and the answer says so.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::LazyLock;

use regex::{Captures, Regex};

/// How the local part and the domain meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// The at sign touches both words, as a mail client needs it.
    Tight,
    /// White space stands beside the at sign: `ada @ example.test`.
    Spaced,
}

/// Where white space stands beside a reading's at sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Space {
    None,
    /// Only after it: the at sign still touches the local part.
    After,
    Before,
}

/// One address in a text, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address<'t> {
    range: Range<usize>,
    domain: &'t str,
    space: Space,
}

impl<'t> Address<'t> {
    /// The byte range of the whole address in the text.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// The domain as written: dotted names, or an IP literal in brackets.
    #[must_use]
    pub fn domain(&self) -> &'t str {
        self.domain
    }

    #[must_use]
    pub fn join(&self) -> Join {
        match self.space {
            Space::None => Join::Tight,
            Space::After | Space::Before => Join::Spaced,
        }
    }
}

static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    let word = r"\p{L}\p{M}\p{N}";
    let atext = format!(r"{word}!#$%&'*+=?^_`{{|}}~.\-．");
    let invisible = r"\p{Cf}";
    let white = r"\p{Z}\p{Cc}";
    let gap = format!("[{white}{invisible}]");
    let at = "[@＠﹫]";
    let local = format!(r#""(?:[^"\\]|\\(?s:.))*"|[{atext}][{atext}{invisible}]*"#);
    let label = format!(r"{invisible}*[{word}\-][{word}\-{invisible}]*");
    let names = format!(r"{label}(?:[.．。｡]{label})+");
    let literal = r"\[(?:[Ii][Pp][Vv]6:)?[0-9A-Fa-f]*[.:][0-9A-Fa-f:.]*\]";
    Regex::new(&format!(
        "(?:{local})(?:(?P<tight>{at})|(?P<before>{gap}*[{white}]{invisible}*{at}{gap}*)|(?P<after>{at}{invisible}*[{white}]{gap}*))(?P<domain>{names}|{literal})"
    ))
    .expect("a literal pattern")
});

fn read<'t>(found: &Captures<'t>) -> Address<'t> {
    let whole = found.get(0).expect("a match has a whole");
    let domain = found.name("domain").expect("the domain group takes part");
    Address {
        range: whole.range(),
        domain: domain.as_str(),
        space: if found.name("tight").is_some() {
            Space::None
        } else if found.name("after").is_some() {
            Space::After
        } else {
            Space::Before
        },
    }
}

/// Every address in `text`, in order, none over another.
///
/// A spaced reading gives way to one that begins inside its domain with no white space before
/// its at sign: the word the domain ends in is then a local part (`a@ b.c%@d.e` holds
/// `b.c%@d.e`). So `a@ b.c@ d.e@f.g` holds `d.e@f.g` alone, and in `a@ b.c. @ d.e` the first
/// reading stands.
pub fn addresses(text: &str) -> impl Iterator<Item = Address<'_>> {
    let first_from = move |from| EMAIL.captures_at(text, from).map(|found| read(&found));
    let mut ahead = first_from(0);
    std::iter::from_fn(move || {
        loop {
            let reading = ahead.take()?;
            let end = reading.range.end;
            let resume = match reading.join() {
                Join::Tight => end,
                Join::Spaced => end - reading.domain.len(),
            };
            ahead = match first_from(resume) {
                Some(over) if over.range.start < end => {
                    if over.space != Space::Before {
                        ahead = Some(over);
                        continue;
                    }
                    first_from(end)
                }
                clear => clear,
            };
            return Some(reading);
        }
    })
}

/// Whether `text` holds an address.
#[must_use]
pub fn holds_address(text: &str) -> bool {
    addresses(text).next().is_some()
}

/// `text` with every address replaced by `with`.
#[must_use]
pub fn replace_addresses<'t>(text: &'t str, with: &str) -> Cow<'t, str> {
    let mut found = addresses(text).peekable();
    if found.peek().is_none() {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for address in found {
        let range = address.range();
        out.push_str(&text[from..range.start]);
        out.push_str(with);
        from = range.end;
    }
    out.push_str(&text[from..]);
    Cow::Owned(out)
}
