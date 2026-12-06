//! The merge gate's declarations as `scripts/merge-gate.sh --list` prints them. Both test targets
//! of guards mount this file at their root, beside `scratch.rs`.

use crate::scratch::repo;
use std::collections::BTreeSet;
use std::process::Command;

/// One step of `scripts/merge-gate.sh --list`.
pub struct Step {
    pub half: String,
    /// What it reads beside the tree: `nothing`, or some of `stores`, `history` and `runners`.
    pub beside: String,
    /// The steps of one half and lane run one after another; the lanes run side by side.
    pub lane: String,
    pub name: String,
    /// `all`, `all-but:<path>,…`, `only:<path>,…` or `unkept`; a unit step's, `crates` or
    /// `files:<dir>`, then `~` and its reads as one unit.
    pub reads: String,
    pub command: String,
}

impl Step {
    /// The reads the step is kept by as one unit: a unit step's after its `~`.
    #[must_use]
    pub fn whole(&self) -> &str {
        self.reads
            .split_once('~')
            .map_or(self.reads.as_str(), |(_, whole)| whole)
    }

    /// The paths the step declares it never reads, as one unit.
    #[must_use]
    pub fn skips(&self) -> Vec<&str> {
        self.all_but().filter(|p| !p.starts_with('!')).collect()
    }

    /// The paths the step reads though a path it skips holds them: of scripts/, those it runs.
    #[must_use]
    pub fn but(&self) -> Vec<&str> {
        self.all_but().filter_map(|p| p.strip_prefix('!')).collect()
    }

    fn all_but(&self) -> impl Iterator<Item = &str> {
        self.whole()
            .strip_prefix("all-but:")
            .into_iter()
            .flat_map(|paths| paths.split(','))
    }

    /// The paths an `only:` step reads, beside the flake and, unless it names a script, scripts/.
    #[must_use]
    pub fn only(&self) -> Option<Vec<&str>> {
        self.whole()
            .strip_prefix("only:")
            .map(|paths| paths.split(',').collect())
    }

    /// The scripts a step reads one by one: an `all-but:` step's exceptions or an `only:` step's
    /// entries under scripts/. None means it reads all of scripts/.
    #[must_use]
    pub fn named_scripts(&self) -> Vec<&str> {
        let only = self.only().unwrap_or_default();
        self.but()
            .into_iter()
            .chain(only.into_iter().filter(|p| p.starts_with("scripts/")))
            .collect()
    }

    /// Whether the step reads every file of scripts/.
    #[must_use]
    pub fn reads_all_scripts(&self) -> bool {
        self.named_scripts().is_empty()
    }

    /// Whether a kept step, as one unit, reads `path`.
    #[must_use]
    pub fn reads_path(&self, path: &str) -> bool {
        let under = |p: &&str| path == *p || path.starts_with(&format!("{p}/"));
        if let Some(only) = self.only() {
            ["flake.nix", "flake.lock"]
                .iter()
                .chain(self.reads_all_scripts().then_some(&"scripts"))
                .chain(only.iter())
                .any(under)
        } else {
            self.reads != "unkept"
                && (!self.skips().iter().any(under) || self.but().iter().any(under))
        }
    }
}

/// The lines `--list` prints.
fn list() -> Vec<String> {
    let out = Command::new(repo().join("scripts").join("merge-gate.sh"))
        .arg("--list")
        .output()
        .expect("merge-gate.sh runs");
    assert!(out.status.success(), "--list fails");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

#[must_use]
pub fn steps() -> Vec<Step> {
    list()
        .iter()
        .filter(|line| {
            !line.starts_with("together ")
                && !line.starts_with("heavy ")
                && !line.starts_with("keyed_by_outputs ")
                && !line.starts_with("cli_only ")
                && !line.starts_with("build ")
        })
        .map(|line| {
            let mut words = line.split_whitespace();
            let half = words.next().expect("a half").to_owned();
            let beside = words
                .next()
                .expect("what it reads beside the tree")
                .to_owned();
            let lane = words.next().expect("a lane").to_owned();
            let name = words.next().expect("a name").to_owned();
            let reads = words.next().expect("its reads").to_owned();
            let command = words.collect::<Vec<_>>().join(" ");
            Step {
                half,
                beside,
                lane,
                name,
                reads,
                command,
            }
        })
        .collect()
}

/// The groups `--list` declares: steps kept or run together.
#[must_use]
pub fn togethers() -> Vec<Vec<String>> {
    list()
        .iter()
        .filter_map(|line| line.strip_prefix("together "))
        .map(|names| names.split_whitespace().map(str::to_owned).collect())
        .collect()
}

/// The steps `--list` declares keyed by the content of web-inputs' outputs: they are not run
/// with it, but when what it made moved.
#[must_use]
pub fn keyed_by_outputs() -> BTreeSet<String> {
    list()
        .iter()
        .filter_map(|line| line.strip_prefix("keyed_by_outputs "))
        .flat_map(str::split_whitespace)
        .map(str::to_owned)
        .collect()
}

/// The steps `--list` declares heavy, in the order they take the machine: each waits until no
/// other heavy step runs.
#[must_use]
pub fn heavy_order() -> Vec<String> {
    list()
        .iter()
        .filter_map(|line| line.strip_prefix("heavy "))
        .flat_map(str::split_whitespace)
        .map(str::to_owned)
        .collect()
}

/// The heavy steps as a set.
#[must_use]
pub fn heavies() -> BTreeSet<String> {
    heavy_order().into_iter().collect()
}
