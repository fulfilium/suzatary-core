//! Parsing the query string, and every refusal it earns, as pure functions over `Option<&str>`.
//!
//! Capped work is the policy: asking for more than a cap gets the cap, not a slow answer that
//! ties up the one process a phone is waiting on. An empty value is absent, not malformed,
//! since a form sends `?t=` for a field nobody filled in.

use std::collections::BTreeSet;

use prodrome_term::fpl;

use prodrome_data::event::Hash;
use prodrome_store::store::frontier;
use suzatary_base::capability::Datetime;
use suzatary_base::reference::Reference;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_mail::mail::mailbox::Named;
use suzatary_store::replica::pulled::{MOST_TIPS, TIPS_PREFIX};

/// A phone screenful of mail and a bit.
pub(crate) const MAIL_LIMIT: usize = 50;
/// The most messages one request will read and hash.
pub(crate) const MAX_MAIL: usize = 200;
/// A notmuch query is a query and not a document.
pub const MAX_QUERY_CHARS: usize = 500;
/// The most rows a limited `/api/fold` will answer with.
pub const MAX_FOLD_ROWS: usize = 200;

/// An ISO instant, or the default when absent or empty.
pub fn moment(name: &str, raw: Option<&str>, default: Datetime) -> Result<Datetime, Refusal> {
    let Some(text) = raw.filter(|value| !value.is_empty()) else {
        return Ok(default);
    };
    let parsed = fpl::parse_iso(text).map_err(|_| {
        Refusal::bad_request(format!(
            "{name} must be an ISO datetime, got {}",
            shown(text)
        ))
    })?;
    fpl::datetime_of(parsed).map_err(|_| {
        Refusal::bad_request(format!(
            "{name} must be an ISO datetime, got {}",
            shown(text)
        ))
    })
}

/// A mail list's cap: capped, not obeyed, because the ceiling is what one request will read
/// and hash.
pub fn limit(raw: Option<&str>) -> Result<usize, Refusal> {
    let Some(text) = raw.filter(|value| !value.is_empty()) else {
        return Ok(MAIL_LIMIT);
    };
    match text.parse::<usize>() {
        Ok(asked) if asked >= 1 && text.chars().all(|c| c.is_ascii_digit()) => {
            Ok(asked.min(MAX_MAIL))
        }
        _ => Err(Refusal::bad_request(format!(
            "limit must be a positive integer, got {}",
            shown(text)
        ))),
    }
}

/// `/api/fold`'s `limit`, capped; unlike the mail's [`limit`], absent means the whole fold, so no
/// caller is quietly truncated.
pub fn fold_limit(raw: Option<&str>) -> Result<Option<usize>, Refusal> {
    let Some(text) = raw.filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    match text.parse::<usize>() {
        Ok(asked) if asked >= 1 && text.chars().all(|c| c.is_ascii_digit()) => {
            Ok(Some(asked.min(MAX_FOLD_ROWS)))
        }
        _ => Err(Refusal::bad_request(format!(
            "limit must be a positive integer, got {}",
            shown(text)
        ))),
    }
}

/// A pull's `since`, for every store's pull: absent or empty is a replica holding nothing;
/// `tips:` and up to [`MOST_TIPS`] names joined by commas are the replica's own tips, which it
/// sends after the box let its frontier go; anything else is the frontier an earlier answer named,
/// 64 hex digits, so a request names what a replica holds in the same few bytes however many tips
/// it has.
pub fn since(raw: Option<&str>) -> Result<frontier::Since, Refusal> {
    match raw.unwrap_or_default() {
        "" => Ok(frontier::Since::Nothing),
        text => match text.strip_prefix(TIPS_PREFIX) {
            Some(names) => tips(names).map(frontier::Since::Tips),
            None => frontier::Token::parse(text)
                .map(frontier::Since::Frontier)
                .map_err(|refused| Refusal::bad_request(format!("{refused}, got {}", shown(text)))),
        },
    }
}

fn tips(names: &str) -> Result<BTreeSet<Hash>, Refusal> {
    if names.is_empty() {
        return Ok(BTreeSet::new());
    }
    let listed: Vec<&str> = names.split(',').collect();
    if listed.len() > MOST_TIPS {
        return Err(Refusal::bad_request(format!(
            "since names at most {MOST_TIPS} tips, got {}",
            listed.len()
        )));
    }
    listed
        .into_iter()
        .map(|name| {
            Hash::new(name).map_err(|_| {
                Refusal::bad_request(format!("a tip is 64 hex digits, got {}", shown(name)))
            })
        })
        .collect()
}

/// The most hashes one `hashes=` may name: 64 names of 64 hex digits fit a URL of about 4 KiB.
pub const MOST_HASHES: usize = 64;

/// A content answer's `hashes`: one to [`MOST_HASHES`] object names, each 64 hex digits, in
/// ascending order with none twice, so one set of objects has one URL and a cache that kept its
/// answer answers every tab that asks for the same set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hashes(Vec<Hash>);

impl Hashes {
    pub fn parse(raw: Option<&str>) -> Result<Self, Refusal> {
        let names: Vec<&str> = raw.unwrap_or_default().split(',').collect();
        if names.len() > MOST_HASHES {
            return Err(Refusal::bad_request(format!(
                "hashes names at most {MOST_HASHES} objects, got {}",
                names.len()
            )));
        }
        let hashes = names
            .into_iter()
            .map(|name| {
                prodrome_data::event::Hash::new(name).map_err(|_| {
                    Refusal::bad_request(format!(
                        "hashes is object names of 64 hex digits, comma-separated, got {}",
                        shown(name)
                    ))
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if hashes.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(Refusal::bad_request(
                "hashes names each object once, in ascending order",
            ));
        }
        Ok(Self(hashes))
    }

    /// The names, in ascending order.
    pub fn iter(&self) -> impl Iterator<Item = &Hash> {
        self.0.iter()
    }
}

/// `/api/tree`'s `by`: groups when absent or empty, the list's default.
pub fn tree_by(raw: Option<&str>) -> Result<crate::wire::TreeBy, Refusal> {
    use crate::wire::TreeBy;
    match raw.unwrap_or_default() {
        "" | "groups" => Ok(TreeBy::Groups),
        "urgency" => Ok(TreeBy::Urgency),
        "flat" => Ok(TreeBy::Flat),
        other => Err(Refusal::bad_request(format!(
            "by must be groups, urgency or flat, got {}",
            shown(other)
        ))),
    }
}

/// The widest window of turns one conversation request will draw.
pub(crate) const MAX_TURN_WINDOW: usize = 200;

/// A conversation page's paging cursor: an absolute turn index, or `None` for the newest
/// window.
pub fn turn_before(raw: Option<&str>) -> Result<Option<usize>, Refusal> {
    let Some(text) = raw.filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    match text.parse::<usize>() {
        Ok(value) if text.chars().all(|c| c.is_ascii_digit()) => Ok(Some(value)),
        _ => Err(Refusal::bad_request(format!(
            "before must be a non-negative integer turn index, got {}",
            shown(text)
        ))),
    }
}

/// How many turns one window of a conversation carries, capped; `default` when absent.
pub fn turn_limit(raw: Option<&str>, default: usize) -> Result<usize, Refusal> {
    let Some(text) = raw.filter(|value| !value.is_empty()) else {
        return Ok(default);
    };
    match text.parse::<usize>() {
        Ok(asked) if asked >= 1 && text.chars().all(|c| c.is_ascii_digit()) => {
            Ok(asked.min(MAX_TURN_WINDOW))
        }
        _ => Err(Refusal::bad_request(format!(
            "limit must be a positive integer, got {}",
            shown(text)
        ))),
    }
}

/// `?about=<reference>` on a conversation window: only the rounds that touch one thing, or
/// `None` for the unfiltered window.
pub fn about(raw: Option<&str>) -> Result<Option<Reference>, Refusal> {
    let Some(text) = raw.filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    text.parse::<Reference>()
        .map(Some)
        .map_err(|failed| Refusal::bad_request(format!("about: {failed}")))
}

/// A mail page's cursor: the instant the last page ended at, or `None` for the newest mail.
pub fn before(raw: Option<&str>) -> Result<Option<Datetime>, Refusal> {
    let Some(text) = raw.filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let parsed = fpl::parse_iso(text).map_err(|_| {
        Refusal::bad_request(format!(
            "before must be an ISO datetime, got {}",
            shown(text)
        ))
    })?;
    fpl::datetime_of(parsed).map(Some).map_err(|_| {
        Refusal::bad_request(format!(
            "before must be an ISO datetime, got {}",
            shown(text)
        ))
    })
}

/// The notmuch query of `/api/mail/search`, passed through verbatim, so the only check is that it
/// is a query and not a document.
pub fn search_query(raw: Option<&str>) -> Result<String, Refusal> {
    let text = raw.unwrap_or_default().trim();
    if text.is_empty() {
        return Err(Refusal::bad_request(
            "q is required: a notmuch query (plain words, from:, subject:, date: …)",
        ));
    }
    if text.chars().count() > MAX_QUERY_CHARS {
        return Err(Refusal::bad_request(format!(
            "q is capped at {MAX_QUERY_CHARS} characters, got {}",
            text.chars().count()
        )));
    }
    Ok(text.to_owned())
}

/// `?of=`, the references a page labels, comma-separated: each a `mail:` or a `thread:` name.
pub fn named(raw: Option<&str>) -> Result<Vec<Named>, Refusal> {
    let Some(text) = raw.filter(|value| !value.is_empty()) else {
        return Ok(Vec::new());
    };
    let refused = |name: &str| {
        Refusal::bad_request(format!("of names a mail or a thread, got {}", shown(name)))
    };
    text.split(',')
        .map(
            |name| match name.parse::<Reference>().map_err(|_| refused(name))? {
                Reference::Mail { hash } => Ok(Named::Mail(hash)),
                Reference::Thread { id } => Ok(Named::Thread(id)),
                Reference::Todo(_)
                | Reference::Global(_)
                | Reference::Briefing { .. }
                | Reference::Batch { .. }
                | Reference::Proposal(_)
                | Reference::Target(_) => Err(refused(name)),
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_one_to_the_most_ascending_and_none_twice() {
        let names: Vec<String> = (0..=MOST_HASHES).map(|n| format!("{n:064x}")).collect();
        let parsed = Hashes::parse(Some(&names[..MOST_HASHES].join(","))).expect("the most");
        assert_eq!(parsed.iter().count(), MOST_HASHES);
        for refused in [
            None,
            Some(String::new()),
            Some(names.join(",")),
            Some(format!("{},{}", names[1], names[0])),
            Some(format!("{},{}", names[0], names[0])),
            Some(format!("{},", names[0])),
            Some("ABC".to_owned()),
        ] {
            let refusal = Hashes::parse(refused.as_deref()).expect_err("refused");
            assert_eq!(refusal.status().code(), 400, "{refused:?}");
        }
    }

    #[test]
    fn a_fold_limit_is_absent_by_default_and_capped_when_it_is_not() {
        assert_eq!(fold_limit(None), Ok(None));
        assert_eq!(fold_limit(Some("")), Ok(None));
        assert_eq!(fold_limit(Some("5")), Ok(Some(5)));
        assert_eq!(fold_limit(Some("100000")), Ok(Some(MAX_FOLD_ROWS)));
        for bad in ["0", "-1", "five", "1.5"] {
            assert_eq!(
                fold_limit(Some(bad)).unwrap_err().status().code(),
                400,
                "{bad}"
            );
        }
        assert_eq!(
            fold_limit(Some("five")).unwrap_err().message(),
            "limit must be a positive integer, got 'five'"
        );
    }

    #[test]
    fn a_turn_limit_defaults_and_is_capped_not_obeyed() {
        assert_eq!(turn_limit(None, 60), Ok(60));
        assert_eq!(turn_limit(Some(""), 60), Ok(60));
        assert_eq!(turn_limit(Some("10"), 60), Ok(10));
        assert_eq!(turn_limit(Some("100000"), 60), Ok(MAX_TURN_WINDOW));
        for bad in ["0", "-1", "ten", "1.5"] {
            assert_eq!(
                turn_limit(Some(bad), 60).unwrap_err().status().code(),
                400,
                "{bad}"
            );
        }
    }
}
