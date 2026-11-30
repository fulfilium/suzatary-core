//! `suzatary prodrome readings`: before a pin of the store library deploys, how many open rows of
//! a COPY of the deployment's stores the new binary reads otherwise than the deployed one, in
//! counts alone. Both binaries answer `todos open --json --at <instant>` at the present and at
//! the instant of each event the stores hold; the counts compare each row's own price. It prints
//! no id, title or value, and it fails where a row changed in a way the pin does not explain.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, bail};
use prodrome_fpl::fpl::{instant_of, iso};
use serde::Deserialize;
use suzatary_base::capability::Clock as _;
use suzatary_io_local::clock::SystemClock;

use crate::instance::Instance;

/// What `prodrome readings` takes.
#[derive(Debug, clap::Args)]
pub struct Reading {
    /// The binary of the release deployed now.
    #[arg(long, value_name = "PATH")]
    before: PathBuf,
    /// A copy of one store, read alone; absent is every store of the instance file, which names
    /// copies.
    #[arg(long, value_name = "DIR")]
    store: Option<PathBuf>,
}

/// One row's own price as `todos open --json` prints it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type")]
enum Priority {
    Percent { percent: String },
    Absent,
    OnLoop,
    Unlinked,
}

#[derive(Debug, Deserialize)]
struct Row {
    name: String,
    priority: Priority,
}

#[derive(Debug, Deserialize)]
struct Open {
    open: Vec<Row>,
}

/// How one row at one instant reads after the pin against before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Change {
    Same,
    /// It did not link, and it has a value.
    Valued,
    /// It did not link, and it is on a loop.
    OnLoop,
    /// It did not link, and it reads `∅` through a todo on a loop.
    ReadsALoop,
    /// Any other change, which the pin does not explain: the stop sign.
    Other,
}

impl Change {
    fn of(before: Option<&Priority>, after: Option<&Priority>) -> Change {
        match (before, after) {
            (Some(before), Some(after)) if before == after => Change::Same,
            (Some(Priority::Unlinked), Some(Priority::Percent { .. })) => Change::Valued,
            (Some(Priority::Unlinked), Some(Priority::OnLoop)) => Change::OnLoop,
            (Some(Priority::Unlinked), Some(Priority::Absent)) => Change::ReadsALoop,
            (Some(_) | None, Some(_) | None) => Change::Other,
        }
    }

    const fn said(self) -> &'static str {
        match self {
            Change::Same => "rows read the same",
            Change::Valued => "rows that did not link and read a value",
            Change::OnLoop => "rows that did not link and are on a loop",
            Change::ReadsALoop => "rows that did not link and read a todo on a loop as absent",
            Change::Other => "rows that changed in any other way",
        }
    }
}

pub(crate) fn run(path: &Path, reading: &Reading) -> anyhow::Result<()> {
    let mut instants: BTreeSet<String> = event_instants(path, reading.store.as_deref())?;
    instants.insert(iso(instant_of(SystemClock.now())));
    let mut counts: BTreeMap<Change, usize> = BTreeMap::new();
    let mut rows = 0;
    let this = std::env::current_exe().context("finding this binary")?;
    for at in &instants {
        let before = open(&reading.before, path, reading.store.as_deref(), at)?;
        let after = open(&this, path, reading.store.as_deref(), at)?;
        let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
        rows += names.len();
        for name in names {
            *counts
                .entry(Change::of(before.get(name), after.get(name)))
                .or_default() += 1;
        }
    }
    println!("{} instants, {rows} rows read", instants.len());
    for change in [
        Change::Same,
        Change::Valued,
        Change::OnLoop,
        Change::ReadsALoop,
        Change::Other,
    ] {
        println!(
            "{}: {}",
            change.said(),
            counts.get(&change).copied().unwrap_or_default()
        );
    }
    let other = counts.get(&Change::Other).copied().unwrap_or_default();
    if other > 0 {
        bail!("{other} rows changed in a way the pin does not explain");
    }
    Ok(())
}

/// The instant of every event the stores hold.
fn event_instants(path: &Path, store: Option<&Path>) -> anyhow::Result<BTreeSet<String>> {
    let (read, names) = if let Some(dir) = store {
        let (read, name) = super::super::store_at::by_path(dir)?;
        (read, vec![name])
    } else {
        let instance = Instance::open(path)?;
        let names = super::super::todos::kept(&instance)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        (super::super::plan_read(&instance), names)
    };
    let set = read.set(SystemClock.now());
    Ok(names
        .iter()
        .filter_map(|name| set.held(name).ok())
        .flat_map(|held| held.nodes)
        .filter_map(|node| node.event().map(|event| iso(instant_of(event.at()))))
        .collect())
}

/// Each open row's own price as `binary` reads it at `at`, by its name in every store.
fn open(
    binary: &Path,
    path: &Path,
    store: Option<&Path>,
    at: &str,
) -> anyhow::Result<BTreeMap<String, Priority>> {
    let mut command = Command::new(binary);
    command
        .arg("--instance")
        .arg(path)
        .args(["todos", "open", "--json", "--at", at]);
    if let Some(dir) = store {
        command.arg("--store").arg(dir);
    }
    let ran = command
        .output()
        .with_context(|| format!("running {}", binary.display()))?;
    if !ran.status.success() {
        bail!(
            "{} todos open at {at} failed ({}); its error is not repeated here, since it can name \
             a row",
            binary.display(),
            ran.status
        );
    }
    let listed: Open = serde_json::from_slice(&ran.stdout)
        .with_context(|| format!("{} todos open at {at} printed no list", binary.display()))?;
    Ok(listed
        .open
        .into_iter()
        .map(|row| (row.name, row.priority))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{Change, Priority};

    /// The stop sign: only a row that did not link may change, and only to what 0.11 reads.
    #[test]
    fn only_a_row_that_did_not_link_changes_without_the_stop_sign() {
        let percent = |text: &str| Priority::Percent {
            percent: text.to_owned(),
        };
        let unlinked = Priority::Unlinked;
        let cases = [
            (Some(&unlinked), Some(&percent("40.00%")), Change::Valued),
            (Some(&unlinked), Some(&Priority::OnLoop), Change::OnLoop),
            (Some(&unlinked), Some(&Priority::Absent), Change::ReadsALoop),
            (
                Some(&percent("40.00%")),
                Some(&percent("40.00%")),
                Change::Same,
            ),
            (
                Some(&percent("40.00%")),
                Some(&percent("41.00%")),
                Change::Other,
            ),
            (
                Some(&Priority::Absent),
                Some(&Priority::OnLoop),
                Change::Other,
            ),
            (
                Some(&percent("40.00%")),
                Some(&Priority::Unlinked),
                Change::Other,
            ),
            (None, Some(&Priority::Absent), Change::Other),
            (Some(&Priority::Absent), None, Change::Other),
        ];
        for (before, after, change) in cases {
            assert_eq!(Change::of(before, after), change, "{before:?} -> {after:?}");
        }
    }
}
