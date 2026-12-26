/// A size in bytes, in words: "812 B", "48.2 KB", "3.1 MB".
#[must_use]
pub fn bytes(size: u64) -> String {
    const KB: u64 = 1024;
    // Integer tenths; a document's size is never near u64's limit.
    let tenths = |unit: u64| {
        let scaled = size.saturating_mul(10) / unit;
        format!("{}.{}", scaled / 10, scaled % 10)
    };
    if size < KB {
        format!("{size} B")
    } else if size < KB * KB {
        format!("{} KB", tenths(KB))
    } else {
        format!("{} MB", tenths(KB * KB))
    }
}

#[must_use]
pub fn capitalised(words: &str) -> String {
    let mut chars = words.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// `one` when `n` is 1, `many` for any other count: `plural(n, "file", "files")`.
#[must_use]
pub fn plural<'a, N: Copy + PartialEq + From<u8>>(n: N, one: &'a str, many: &'a str) -> &'a str {
    if n == N::from(1) { one } else { many }
}

/// The items as a sentence names them: "a", "a and b", "a, b and c".
#[must_use]
pub fn listed<S: AsRef<str>>(items: &[S]) -> String {
    let items: Vec<&str> = items.iter().map(AsRef::as_ref).collect();
    match items.as_slice() {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// `noun` with its indefinite article: "an act", "a line".
#[must_use]
pub fn with_article(noun: &str) -> String {
    let article = if noun.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {noun}")
}

/// `text` cut to at most `chars` characters, on a char boundary, never panicking.
#[must_use]
pub fn shorten(text: &str, chars: usize) -> &str {
    match text.char_indices().nth(chars) {
        Some((at, _)) => &text[..at],
        None => text,
    }
}

/// `text` cut to `cap` characters, and whether it was cut.
#[must_use]
pub fn clip(text: &str, cap: usize) -> (String, bool) {
    let short = shorten(text, cap);
    let truncated = short.len() != text.len();
    (short.to_owned(), truncated)
}

/// Whether a character of `text` ends the line or is a control character.
#[must_use]
pub fn breaks_line(text: &str) -> bool {
    text.chars()
        .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

/// A rule's why as one sentence, capitalised and ended with one full stop.
#[must_use]
pub fn said(why: &str) -> String {
    let trimmed = why.trim().trim_end_matches('.');
    let mut chars = trimmed.chars();
    chars.next().map_or_else(String::new, |first| {
        format!("{}.", first.to_uppercase().chain(chars).collect::<String>())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// `shorten` never panics or splits a `char`, and answers at most `chars` characters.
        #[test]
        fn shorten_never_panics_and_never_splits_a_char(text: String, chars in 0usize..200) {
            let short = shorten(&text, chars);
            prop_assert!(text.is_char_boundary(short.len()));
            prop_assert!(short.chars().count() <= chars);
        }

        /// `clip`'s flag is exactly whether `shorten` cut anything.
        #[test]
        fn clip_flags_truncation_exactly_when_shorten_cuts(text: String, cap in 0usize..200) {
            let (clipped, truncated) = clip(&text, cap);
            prop_assert_eq!(truncated, clipped != text);
            prop_assert_eq!(clipped.as_str(), shorten(&text, cap));
        }
    }
}
