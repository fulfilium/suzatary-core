//! Where each tracked path stands: which programs' checks read it. A path under no place is read by
//! every step that lists what it skips, so nothing is skipped for it until it has one, and a guard
//! (`app/cli/tests/guards/merge_gate.rs`) names it.

/// Whose checks read what stands at a path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// The Rust workspace's and the web's.
    Built,
    /// The web's alone.
    Web,
    /// No program's: only the steps that read the whole tree, whatever is in it.
    Unbuilt,
}

/// Every place. An entry lies under another only where the other is `Built`. A new workflow or a
/// new file of `.claude/` has no place until it gets its own line.
pub const PLACES: &[(Place, &[&str])] = &[
    (
        Place::Built,
        &[
            // A model call's fence, which the program names and its tests read.
            ".claude/secretary-settings.json",
            // The gate's own workflow and action.
            ".github/actions/cargo-target",
            ".github/workflows/gate.yml",
            ".gitignore",
            "OPERATOR.md",
            "SECRETARY.md",
            "app",
            "flake.lock",
            "flake.nix",
            "instance.sample.toml",
            "nix",
            "scripts",
            "secretspec.toml",
            "tokens.typ",
            "web/static",
        ],
    ),
    (
        Place::Web,
        &[
            "web/README.md",
            "web/e2e",
            "web/src",
            "web/test",
            "web/tsconfig.json",
            "web/typst",
        ],
    ),
    (
        Place::Unbuilt,
        &[
            ".claude/mcp-suzatary.json",
            ".claude/settings.json",
            ".claude/triage-settings.json",
            ".cursor",
            ".git-blame-ignore-revs",
            ".github/pull_request_template.md",
            ".github/workflows/android.yml",
            ".github/workflows/anylinux.yml",
            ".github/workflows/gate-store.yml",
            ".github/workflows/publication.yml",
            ".github/workflows/update-flake-lock.yml",
            ".gitleaksignore",
            "AGENT.md",
            "AGENTS.md",
            "CHANGELOG.md",
            "CLAUDE.md",
            "CONTRIBUTING.md",
            "LICENSE-APACHE",
            "LICENSE-MIT",
            "README.md",
            "SECURITY.md",
            "android",
            "app/release.toml",
            "changelog.d",
            "context.toml",
            "docs",
            "memory",
            "templates",
        ],
    ),
];

/// The paths that stand at `place`.
pub fn at(place: Place) -> impl Iterator<Item = &'static str> {
    PLACES
        .iter()
        .filter(move |(p, _)| *p == place)
        .flat_map(|(_, paths)| paths.iter().copied())
}
