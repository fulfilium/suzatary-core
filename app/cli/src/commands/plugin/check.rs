//! `suzatary plugin check <bundle>`: the host's admission laws, run offline over a bundle's tapes,
//! and the admission record they print. It reads no instance file, store or secret store.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use sha2::{Digest, Sha256};
use suzatary_plugin::{Budget, Host, Law, Tape, Trial};
use suzatary_services::plugin::Bundle;

/// The bundle's own manifest, at its directory's root.
const MANIFEST: &str = "plugin.toml";

/// The directory of its tapes, each a `.tape` file.
const TAPES: &str = "tapes";

/// Check the bundle at `dir` law by law, stopping at the first that fails, and print its
/// admission record.
///
/// # Errors
/// The first law the bundle breaks, named.
pub fn check(dir: &Path) -> anyhow::Result<()> {
    let manifest = dir.join(MANIFEST);
    let text = std::fs::read_to_string(&manifest)
        .with_context(|| format!("reading {}", manifest.display()))?;
    let bundle: Bundle = toml::from_str(&text)
        .map_err(|e| anyhow::anyhow!("{}: {}", manifest.display(), e.message()))?;
    let name = bundle.name();
    let component =
        std::fs::read(super::inside(dir, bundle.component().as_str()).map_err(anyhow::Error::msg)?)
            .with_context(|| format!("plugin {name}: reading its component"))?;
    let schema = std::fs::read_to_string(
        super::inside(dir, bundle.schema().as_str()).map_err(anyhow::Error::msg)?,
    )
    .with_context(|| format!("plugin {name}: reading its schema"))?;
    let tapes = tapes(&dir.join(TAPES))?;
    let Some((first, rest)) = tapes.split_first() else {
        bail!(
            "plugin {name}: no tape under {TAPES}/: its laws are checked over a recorded run, \
             so a bundle holds at least one"
        );
    };
    let host = Host::new(Budget::default()).context("starting the plugin host")?;
    let bundled = Bundled {
        dir,
        bundle: &bundle,
        component: &component,
        schema: &schema,
    };
    let (contract, line) = bundled.trial(&host, first)?;
    let held = std::iter::once(Ok(line))
        .chain(rest.iter().map(|path| Ok(bundled.trial(&host, path)?.1)))
        .collect::<anyhow::Result<Vec<String>>>()?;
    let at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    println!("plugin {name}: admitted at {at}, contract {contract}");
    println!(
        "  component {} sha256:{}",
        bundle.component(),
        hex::encode(Sha256::digest(&component))
    );
    println!(
        "  schema {} sha256:{}",
        bundle.schema(),
        hex::encode(Sha256::digest(schema.as_bytes()))
    );
    for line in held {
        println!("{line}");
    }
    Ok(())
}

/// A bundle's files, each read once.
struct Bundled<'b> {
    dir: &'b Path,
    bundle: &'b Bundle,
    component: &'b [u8],
    schema: &'b str,
}

impl Bundled<'_> {
    /// Load the component under the tape at `path`'s grant and hold it to the Trial laws: the
    /// contract it was linked at, and the record's line for the tape.
    fn trial(&self, host: &Host, path: &Path) -> anyhow::Result<(&'static str, String)> {
        let name = self.bundle.name();
        let shown = path.strip_prefix(self.dir).unwrap_or(path).display();
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {shown}"))?;
        let tape = Tape::parse(&text)
            .map_err(|refused| anyhow::anyhow!("plugin {name}: {shown}: {refused}"))?;
        let manifest = (self.bundle)
            .granted(tape.origins(), tape.credentials())
            .map_err(|refused| anyhow::anyhow!("plugin {name}: {shown}'s grant: {refused}"))?;
        let source = host
            .load(manifest, self.component, self.schema)
            .map_err(|refused| anyhow::anyhow!("plugin {name}: not loaded: {refused}"))?;
        let trial = Trial::of(&source, &tape.effects());
        let synced = trial
            .laws(&source)
            .map_err(|broken| anyhow::anyhow!("plugin {name}: {shown}: {broken}"))?;
        let laws = Law::ALL.map(Law::as_str).join(", ");
        let line = format!("  tape {shown}: {laws} ({} items)", synced.items.len());
        Ok((source.contract(), line))
    }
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
