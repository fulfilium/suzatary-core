//! `suzatary plugin check <bundle>`: the host's admission laws, run offline over a bundle's tapes,
//! and the admission record they print. It reads no instance file, store or secret store.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use suzatary_plugin::{Budget, Host, Law, Opened, Tape, hold};
use suzatary_services::plugin::{Pin, Reaches, Shape, Whence};

use super::bundled::Files;

/// The directory of a bundle's tapes, each a `.tape` file.
const TAPES: &str = "tapes";

/// What a bundle that passed every law was admitted with: what the record prints.
pub struct Admitted {
    pub contract: &'static str,
    pub files: Pin,
    /// One line for each tape: the laws it held, how many items its run emitted or requests it
    /// rendered, and whom a sink's requests reach when not only the owner.
    pub tapes: Vec<String>,
}

/// Check the bundle at `dir` law by law, stopping at the first that fails, and print its
/// admission record.
///
/// # Errors
/// The first law the bundle breaks, named.
pub fn check(dir: &Path) -> anyhow::Result<()> {
    let files = Files::read(dir).map_err(anyhow::Error::msg)?;
    let admitted = admitted(dir, &files)?;
    let name = files.bundle.name();
    let at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    println!(
        "plugin {name}: admitted at {at}, contract {}",
        admitted.contract
    );
    match (files.bundle.shape(), &admitted.files) {
        (
            Shape::Table { component, schema },
            Pin::Table {
                component: held,
                schema: kept,
                ..
            },
        ) => {
            println!("  component {component} {held}");
            println!("  schema {schema} {kept}");
        }
        (
            Shape::Lookup { component },
            Pin::Lookup {
                component: held, ..
            },
        ) => {
            println!("  component {component} {held}");
        }
        (Shape::Table { .. }, Pin::Lookup { .. }) | (Shape::Lookup { .. }, Pin::Table { .. }) => {}
    }
    for line in admitted.tapes {
        println!("{line}");
    }
    Ok(())
}

/// Hold `files`, the bundle at `dir`, to every law over each of its tapes.
///
/// # Errors
/// The first law it breaks, named; a bundle with no tape.
pub fn admitted(dir: &Path, files: &Files) -> anyhow::Result<Admitted> {
    let name = files.bundle.name();
    let tapes = tapes(&dir.join(TAPES))?;
    let Some((first, rest)) = tapes.split_first() else {
        bail!(
            "plugin {name}: no tape under {TAPES}/: its laws are checked over a recorded run, \
             so a bundle holds at least one"
        );
    };
    let host = Host::new(Budget::default()).context("starting the plugin host")?;
    let tapes = std::iter::once(first)
        .chain(rest)
        .map(|path| trial(&host, dir, files, path))
        .collect::<anyhow::Result<Vec<String>>>()?;
    let pin = files.pin(Whence::Release(name.clone()));
    Ok(Admitted {
        contract: suzatary_plugin::CONTRACT,
        files: pin,
        tapes,
    })
}

/// Load the component under the tape at `path`'s grant and hold it to the laws of the world it
/// exports: the record's line for the tape.
fn trial(host: &Host, dir: &Path, files: &Files, path: &Path) -> anyhow::Result<String> {
    let name = files.bundle.name();
    let shown = path.strip_prefix(dir).unwrap_or(path).display();
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {shown}"))?;
    let tape = Tape::parse(name, &text)
        .map_err(|refused| anyhow::anyhow!("plugin {name}: {shown}: {refused}"))?;
    let hosted = host
        .load_hosted(tape.allowed().clone(), files.loadable())
        .map_err(|refused| anyhow::anyhow!("plugin {name}: not loaded: {refused}"))?;
    let held = hold(&hosted, &tape)
        .map_err(|refused| anyhow::anyhow!("plugin {name}: {shown}: {refused}"))?;
    let laws = held.laws().map(Law::as_str).collect::<Vec<_>>().join(", ");
    let count = match held.opened {
        Opened::Rendered(requests) => format!("{requests} requests"),
        Opened::Answered(_) | Opened::Failed => format!("{} items", held.items()),
    };
    let reaches = match tape.allowed().reaches() {
        Reaches::Owner => "",
        Reaches::Others => ", reaches others",
    };
    Ok(format!("  tape {shown}: {laws} ({count}{reaches})"))
}

/// Every `.tape` file directly in `dir`, by name; none when there is no such directory.
fn tapes(dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(missing) if missing.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(failed) => return Err(failed).with_context(|| format!("reading {}", dir.display())),
    };
    let mut tapes = Vec::new();
    for entry in entries {
        let path = entry
            .with_context(|| format!("reading {}", dir.display()))?
            .path();
        if path
            .extension()
            .is_some_and(|extension| extension == "tape")
        {
            tapes.push(path);
        }
    }
    tapes.sort();
    Ok(tapes)
}
