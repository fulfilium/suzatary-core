// The palette's ranker: a query matches a text whose letters, folded to lower case, hold the query's
// letters in order. A match is better the more its letters start words, follow one another and come
// early in a short text: each letter earns 10, 8 more at a word start, 6 more after the previous
// letter and 4 more at the text's start; the first letter's place costs 0.4 and the length 0.02 a
// UTF-16 unit.

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Folded(Vec<u16>);

impl Folded {
    #[must_use]
    pub(crate) fn of(text: &str) -> Folded {
        Folded(text.to_lowercase().encode_utf16().collect())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Needle {
    Anything,
    Letters {
        /// Each letter in UTF-16 units, the spaces left out.
        letters: Vec<Vec<u16>>,
        /// The unit the first letter starts with.
        first: u16,
    },
}

impl Needle {
    /// The words typed, trimmed and folded; a space between letters is no letter.
    #[must_use]
    pub(crate) fn of(typed: &str) -> Needle {
        let words = typed
            .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
            .to_lowercase();
        let Some(first) = words.encode_utf16().next() else {
            return Needle::Anything;
        };
        let letters = words
            .chars()
            .filter(|c| *c != ' ')
            .map(|c| c.to_string().encode_utf16().collect())
            .collect();
        Needle::Letters { letters, first }
    }

    /// How well `text` answers, or `None` for no match; higher is better. Every text answers
    /// nothing typed alike.
    #[must_use]
    pub(crate) fn score(&self, text: &Folded) -> Option<f64> {
        let Needle::Letters { letters, first } = self else {
            return Some(0.0);
        };
        let hay = &text.0;
        let mut total = 0_i64;
        let mut at = 0;
        let mut previous: Option<usize> = None;
        for letter in letters {
            let found = at + find(&hay[at..], letter)?;
            total += 10;
            if found == 0 || !word_char(hay[found - 1]) {
                total += 8;
            }
            if previous.is_some_and(|p| found == p + 1) {
                total += 6;
            }
            if found == 0 {
                total += 4;
            }
            previous = Some(found);
            at = found + 1;
        }
        let early = hay.iter().position(|u| u == first)?;
        // Counts are far below 2^52, so the conversions are exact.
        #[allow(clippy::cast_precision_loss)]
        Some(total as f64 - early as f64 * 0.4 - hay.len() as f64 * 0.02)
    }
}

/// A letter or digit of ASCII, in a folded text.
fn word_char(unit: u16) -> bool {
    matches!(unit, 0x30..=0x39 | 0x61..=0x7a)
}

/// Where `letter` first stands in `hay`.
fn find(hay: &[u16], letter: &[u16]) -> Option<usize> {
    hay.windows(letter.len()).position(|w| w == letter)
}

/// The matching texts' places, best first; texts that rank alike keep their order, so a query of
/// nothing lists the texts as given. At most `limit`.
#[must_use]
pub(crate) fn rank<'a>(
    query: &Needle,
    texts: impl IntoIterator<Item = &'a Folded>,
    limit: usize,
) -> Vec<usize> {
    let mut scored: Vec<(usize, f64)> = texts
        .into_iter()
        .enumerate()
        .filter_map(|(at, t)| query.score(t).map(|s| (at, s)))
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    scored.into_iter().take(limit).map(|(at, _)| at).collect()
}

#[cfg(test)]
mod tests {
    //! What a match is, and what ranks one above another. `ranker.json` is what the TypeScript
    //! ranker answered over the fixture's places, todos and conversations before it was deleted;
    //! it is frozen and never written by this code.

    use std::cmp::Ordering;

    use proptest::prelude::*;
    use serde::Deserialize;

    use super::{Folded, Needle, rank};

    #[derive(Deserialize)]
    struct Frozen {
        lists: Vec<List>,
        cases: Vec<Case>,
    }

    /// The texts a list holds, or how many of the odd ones, which are spelled below since the
    /// corpus is plain printable ASCII.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum List {
        Texts { texts: Vec<String> },
        Odd { odd: usize },
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Query {
        Typed(String),
        Odd { odd: usize },
    }

    #[derive(Deserialize)]
    struct Case {
        list: usize,
        query: Query,
        /// As the browser printed each number, which a parse of JSON's floats could move by a bit.
        scores: Vec<Option<String>>,
        ranked: Vec<usize>,
        ranked5: Vec<usize>,
    }

    const ODD_TEXTS: [&str; 15] = [
        "",
        " ",
        "\u{130}stanbul trip",
        "\u{3a3}\u{391}\u{3a3} \u{3a3}\u{3af}\u{3c3}\u{3c5}\u{3c6}\u{3bf}\u{3c2}",
        "\u{dc}n\u{ef}c\u{f6}d\u{e9} caf\u{e9}",
        "\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{30c6}\u{30ad}\u{30b9}\u{30c8}",
        "a\u{1f600}b \u{1d4b3} c",
        "\u{1f600}\u{1f600}\u{1f600}",
        "UPPER lower MiXeD",
        "tab\tseparated\twords",
        "multi   space   gap",
        "x-y_z.w/v",
        "12 monkeys 7",
        "\u{feff}lead feff",
        "nbsp\u{a0}inside",
    ];

    const ODD_QUERIES: [&str; 12] = [
        "\t",
        "\u{130}",
        "i\u{307}",
        "\u{3c3}",
        "\u{3c2}",
        "\u{1f600}",
        "\u{1d4b3}",
        "\u{65e5}\u{672c}",
        "\u{8a9e}",
        "\u{e9}",
        "\u{feff}l",
        "\u{a0}x",
    ];

    /// The odd texts, then two long ones.
    fn odd_texts() -> Vec<String> {
        let mut all: Vec<String> = ODD_TEXTS.iter().map(|t| (*t).to_owned()).collect();
        all.push("a".repeat(80));
        all.push("Harrow".repeat(6));
        all
    }

    /// Every score and every order the TypeScript gave, to the bit.
    #[test]
    fn the_frozen_answers_hold() {
        let frozen: Frozen =
            serde_json::from_str(include_str!("../tests/ranker.json")).expect("frozen");
        assert!(frozen.cases.len() > 300);
        for case in &frozen.cases {
            let texts: Vec<Folded> = match &frozen.lists[case.list] {
                List::Texts { texts } => texts.iter().map(|t| Folded::of(t)).collect(),
                List::Odd { odd } => {
                    let all = odd_texts();
                    assert_eq!(all.len(), *odd);
                    all.iter().map(|t| Folded::of(t)).collect()
                }
            };
            let words = match &case.query {
                Query::Typed(w) => w.as_str(),
                Query::Odd { odd } => ODD_QUERIES[*odd],
            };
            let needle = Needle::of(words);
            let scores: Vec<Option<String>> = texts
                .iter()
                .map(|t| needle.score(t).map(|s| s.to_string()))
                .collect();
            assert_eq!(scores, case.scores, "scores of {words:?}");
            assert_eq!(rank(&needle, &texts, 12), case.ranked, "{words:?}");
            assert_eq!(rank(&needle, &texts, 5), case.ranked5, "{words:?}");
        }
    }

    /// Words with letters from a few scripts, case, spaces and a pair of UTF-16 units.
    fn typed() -> impl Strategy<Value = String> {
        "[abcA-C x-y.\u{e9}\u{3a3}\u{1f600}]{0,6}"
    }

    fn text() -> impl Strategy<Value = String> {
        "[abcA-C x-y.\u{e9}\u{3a3}\u{1f600}-]{0,14}"
    }

    /// The letters a query asks for: trimmed, lower case, with no space.
    fn letters(query: &str) -> Vec<char> {
        query
            .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
            .to_lowercase()
            .chars()
            .filter(|c| *c != ' ')
            .collect()
    }

    fn is_subsequence(letters: &[char], text: &str) -> bool {
        let mut rest = text.to_lowercase().chars().collect::<Vec<_>>().into_iter();
        letters.iter().all(|l| rest.any(|c| c == *l))
    }

    proptest! {
        /// A query matches a text exactly where its letters are a subsequence of the text's.
        #[test]
        fn a_match_is_a_subsequence(q in typed(), t in text()) {
            let got = Needle::of(&q).score(&Folded::of(&t)).is_some();
            prop_assert_eq!(got, is_subsequence(&letters(&q), &t), "{:?} in {:?}", q, t);
        }

        /// Nothing typed matches every text alike, and so lists them as given.
        #[test]
        fn nothing_typed_keeps_the_given_order(
            blank in "[ \t\u{a0}]{0,3}",
            texts in prop::collection::vec(text(), 0..8),
            limit in 0usize..10,
        ) {
            let folded: Vec<Folded> = texts.iter().map(|t| Folded::of(t)).collect();
            let want: Vec<usize> = (0..texts.len()).take(limit).collect();
            prop_assert_eq!(rank(&Needle::of(&blank), &folded, limit), want);
        }

        /// The list is every match, best first, a tie by position; the limit cuts its end.
        #[test]
        fn a_better_match_never_ranks_below_a_worse_one(
            q in typed(),
            texts in prop::collection::vec(text(), 0..10),
            limit in 0usize..12,
        ) {
            let needle = Needle::of(&q);
            let folded: Vec<Folded> = texts.iter().map(|t| Folded::of(t)).collect();
            let mut all: Vec<(usize, f64)> = folded
                .iter()
                .enumerate()
                .filter_map(|(i, t)| needle.score(t).map(|s| (i, s)))
                .collect();
            all.sort_by(|a, b| match b.1.total_cmp(&a.1) {
                Ordering::Equal => a.0.cmp(&b.0),
                by_score => by_score,
            });
            let want: Vec<usize> = all.iter().map(|(i, _)| *i).take(limit).collect();
            prop_assert_eq!(rank(&needle, &folded, limit), want);
        }

        /// Letters and texts are read in lower case: upper case answers as lower.
        #[test]
        fn case_makes_no_difference(q in "[a-c ]{0,4}", t in "[a-c -]{0,10}") {
            let lower = Needle::of(&q).score(&Folded::of(&t));
            prop_assert_eq!(Needle::of(&q.to_uppercase()).score(&Folded::of(&t)), lower);
            prop_assert_eq!(Needle::of(&q).score(&Folded::of(&t.to_uppercase())), lower);
        }

        /// Text after the last letter found cannot help: it only lengthens the text.
        #[test]
        fn a_longer_text_never_ranks_above_its_start(q in "[a-c]{1,3}", t in "[a-c -]{0,8}", more in "[a-c -]{1,4}") {
            let needle = Needle::of(&q);
            if let Some(short) = needle.score(&Folded::of(&t)) {
                let long = needle.score(&Folded::of(&format!("{t}{more}")));
                prop_assert!(long.is_some_and(|l| l < short), "{:?} then {:?}", t, more);
            }
        }

        /// Letters that follow one another beat the same letters with others between them.
        #[test]
        fn letters_in_a_row_beat_scattered_ones(q in "[a-m]{2,5}") {
            let needle = Needle::of(&q);
            let scattered: String = q.chars().flat_map(|c| [c, 'z']).collect();
            let together = needle.score(&Folded::of(&q));
            let apart = needle.score(&Folded::of(&scattered));
            prop_assert!(together > apart && apart.is_some(), "{:?}: {:?} against {:?}", q, together, apart);
        }
    }

    /// A letter that starts a word beats the same letter inside one, and an early one beats a late one.
    #[test]
    fn a_word_start_and_an_early_hit_rank_higher() {
        let score = |q: &str, t: &str| Needle::of(q).score(&Folded::of(t));
        assert!(score("r", "go reply") > score("r", "go prreply"));
        assert!(score("r", "reply") > score("r", "xxxxr"));
        assert!(score("hwr", "harrowreply") > score("hwr", "hxxxxxwxxxxxr"));
    }
}
