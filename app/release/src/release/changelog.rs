//! `CHANGELOG.md` as a cut reads it: one Unreleased heading, then the releases, newest first.

use chrono::NaiveDate;

use super::Version;

/// The heading a release closes.
pub(super) const UNRELEASED: &str = "## [Unreleased]";

/// A changelog whose `##` headings are one `## [Unreleased]` and, below it, releases
/// `## [MAJOR.MINOR.PATCH] - YYYY-MM-DD` whose versions fall and whose dates never rise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changelog {
    pub(super) above: String,
    pub(super) below: String,
    newest: Option<Version>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChangelogError {
    #[error("CHANGELOG.md has no `## [Unreleased]` heading to close")]
    NoUnreleased,
    #[error("CHANGELOG.md line {0}: a second `## [Unreleased]` heading")]
    SecondUnreleased(usize),
    #[error("CHANGELOG.md line {0}: a release above `## [Unreleased]`")]
    AboveUnreleased(usize),
    #[error("CHANGELOG.md line {0}: `{1}` is no `## [MAJOR.MINOR.PATCH] - YYYY-MM-DD` heading")]
    Heading(usize, String),
    #[error("CHANGELOG.md line {0}: {1} stands below {2}, so the versions do not fall")]
    Order(usize, Version, Version),
    #[error("CHANGELOG.md line {0}: {1} is dated {2}, after {3} above it")]
    Dated(usize, Version, NaiveDate, NaiveDate),
}

impl Changelog {
    pub fn parse(text: &str) -> Result<Changelog, ChangelogError> {
        // The Unreleased line's byte range, and the releases, newest first.
        let mut unreleased: Option<(usize, usize)> = None;
        let mut releases: Vec<(Version, NaiveDate)> = Vec::new();
        let mut start = 0;
        for (at, line) in (1..).zip(text.split_inclusive('\n')) {
            let end = start + line.len();
            let heading = line.trim_end();
            if heading == UNRELEASED {
                if unreleased.is_some() {
                    return Err(ChangelogError::SecondUnreleased(at));
                }
                unreleased = Some((start, end));
            } else if let Some(rest) = heading.strip_prefix("## ") {
                let (version, day) =
                    release(rest).ok_or_else(|| ChangelogError::Heading(at, heading.into()))?;
                if unreleased.is_none() {
                    return Err(ChangelogError::AboveUnreleased(at));
                }
                if let Some(&(newer, newer_day)) = releases.last() {
                    if version >= newer {
                        return Err(ChangelogError::Order(at, version, newer));
                    }
                    if day > newer_day {
                        return Err(ChangelogError::Dated(at, version, day, newer_day));
                    }
                }
                releases.push((version, day));
            }
            start = end;
        }
        let (from, to) = unreleased.ok_or(ChangelogError::NoUnreleased)?;
        Ok(Changelog {
            above: text[..from].to_owned(),
            below: text[to..].to_owned(),
            newest: releases.first().map(|&(version, _)| version),
        })
    }

    /// `None` before the first release.
    #[must_use]
    pub fn newest(&self) -> Option<Version> {
        self.newest
    }
}

/// `[MAJOR.MINOR.PATCH] - YYYY-MM-DD`, a release heading after its `## `.
fn release(rest: &str) -> Option<(Version, NaiveDate)> {
    let (version, day) = rest.strip_prefix('[')?.split_once("] - ")?;
    (day.len() == "YYYY-MM-DD".len()).then_some(())?;
    Some((
        version.parse().ok()?,
        NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()?,
    ))
}
