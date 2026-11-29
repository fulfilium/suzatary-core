//! `CHANGELOG.md` as a cut reads it (`suzatary_release::release::Changelog`): one Unreleased
//! heading above releases whose versions fall and whose dates never rise.

use suzatary_release::release::{Changelog, ChangelogError, Version};

fn version(text: &str) -> Version {
    text.parse().expect("a version")
}

#[test]
fn a_changelog_holds_unreleased_above_falling_releases() {
    let read = Changelog::parse(
        "# Changelog\n\n## [Unreleased]\n\n## [1.1.0] - 2026-10-14\n\n### Added\n- a\n\n## [1.0.0] - 2026-10-14\n",
    )
    .expect("a changelog");
    assert_eq!(read.newest(), Some(version("1.1.0")));
    assert_eq!(
        Changelog::parse("## [Unreleased]\n").map(|c| c.newest()),
        Ok(None)
    );
    let day = |d: &str| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").expect("a day");
    for (text, refused) in [
        ("# Changelog\n", ChangelogError::NoUnreleased),
        (
            "## [Unreleased]\n## [Unreleased]\n",
            ChangelogError::SecondUnreleased(2),
        ),
        (
            "## [1.0.0] - 2026-10-01\n## [Unreleased]\n",
            ChangelogError::AboveUnreleased(1),
        ),
        (
            "## [Unreleased]\n## [0.1.0]\n",
            ChangelogError::Heading(2, "## [0.1.0]".to_owned()),
        ),
        (
            "## [Unreleased]\n## [1.0.0] - 2026-1-1\n",
            ChangelogError::Heading(2, "## [1.0.0] - 2026-1-1".to_owned()),
        ),
        (
            "## [Unreleased]\n## [1.0.0] - 2026-10-01\n## [1.0.0] - 2026-10-01\n",
            ChangelogError::Order(3, version("1.0.0"), version("1.0.0")),
        ),
        (
            "## [Unreleased]\n## [1.1.0] - 2026-10-01\n## [1.0.0] - 2026-10-02\n",
            ChangelogError::Dated(3, version("1.0.0"), day("2026-10-02"), day("2026-10-01")),
        ),
    ] {
        assert_eq!(Changelog::parse(text), Err(refused), "{text:?}");
    }
}
