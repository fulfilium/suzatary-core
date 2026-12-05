//! `suzatary plugin fetches` and `suzatary plugin admit`: what a deploy fetches of the declared
//! plugins, and the check it holds each bundle to before it moves any unit.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use suzatary_health::health::plugin::PluginName;
use suzatary_services::plugin::{Digest, Found, Manifest, Repin, Roots, repin};

use super::bundled::Files;
use super::{AdmitArgs, roots};
use crate::instance::Instance;

/// Print `plugin-<name> <flake output>` for each plugin whose bundle comes from the public
/// plugins repository; the link is what `--fetched`'s prefix is followed by.
///
/// # Errors
/// An instance file that does not read.
pub fn fetches(path: &Path) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    for manifest in &instance.plugins.manifests {
        if let Some(output) = manifest.pin().from.fetched(manifest.name()) {
            println!("plugin-{} {output}", manifest.name());
        }
    }
    Ok(())
}

/// What admitting one bundle made of its table's pin.
struct Admission {
    contract: &'static str,
    tapes: usize,
    /// The component digests the table pinned and the bundle has, when they differ.
    repinned: Option<(Digest, Digest)>,
}

/// Hold each declared plugin's bundle to the digests its table pins and to the host's laws over
/// the bundle's tapes, one line each; every plugin is checked, and any refusal fails the whole.
/// A bundle whose component alone differs is admitted when `--live` names a running bundle at
/// the same contract, and the instance with its new digest is written to `--repin-to`.
///
/// # Errors
/// The plugins refused, after each is named on its line; the repinned instance not written.
pub fn admit(path: &Path, args: &AdmitArgs) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    let roots = roots(&instance, &args.bundles);
    let live = args
        .live
        .as_deref()
        .map(|prefix| live_roots(&instance, prefix));
    let mut refused = Vec::new();
    let mut repinned = Vec::new();
    for manifest in &instance.plugins.manifests {
        let name = manifest.name();
        match admission(manifest, &roots, live.as_ref()) {
            Ok(admission) => {
                let moved = admission.repinned.map(|(from, to)| {
                    repinned.push((name.clone(), to));
                    format!("; component re-pinned from {from} to {to}")
                });
                println!(
                    "plugin {name}: {} admitted, contract {}, {} tape(s){}",
                    manifest.pin().from,
                    admission.contract,
                    admission.tapes,
                    moved.unwrap_or_default()
                );
            }
            Err(why) => {
                println!("plugin {name}: {} REFUSED: {why}", manifest.pin().from);
                refused.push(name.to_string());
            }
        }
    }
    if instance.plugins.manifests.is_empty() {
        println!("plugin: none declared in {}", instance.path.display());
    }
    if !refused.is_empty() {
        bail!(
            "plugin admit refused {}: the lines above say why",
            refused.join(", ")
        )
    }
    match (&args.repin_to, repinned.is_empty()) {
        (Some(to), false) => write_repinned(&instance.path, to, &repinned),
        (Some(_) | None, _) => Ok(()),
    }
}

fn admission(
    manifest: &Manifest,
    roots: &Roots,
    live: Option<&Roots>,
) -> Result<Admission, String> {
    let pinned = manifest.pin();
    let dir = pinned.from.dir(roots, manifest.name());
    let files = Files::read(&dir)?;
    let admitted = super::check::admitted(&dir, &files).map_err(|why| format!("{why:#}"))?;
    let found = Found {
        component: admitted.component,
        schema: admitted.schema,
        contract: admitted.contract,
    };
    let live_contract = || {
        let roots = live?;
        let dir = pinned.from.dir(roots, manifest.name());
        let files = Files::pinned(manifest, roots).ok()?;
        super::check::admitted(&dir, &files)
            .ok()
            .map(|a| a.contract)
    };
    let repinned = match repin(pinned, live_contract, &found) {
        Repin::Same => None,
        Repin::Component { from, to } => Some((from, to)),
        Repin::Refused(why) => return Err(why.says(&dir)),
    };
    Ok(Admission {
        contract: admitted.contract,
        tapes: admitted.tapes.len(),
        repinned,
    })
}

/// The running release's bundles: its prefix's `plugins` directory and its fetched links.
fn live_roots(instance: &Instance, prefix: &Path) -> Roots {
    let mut release = prefix.as_os_str().to_owned();
    release.push("plugins");
    Roots {
        release: PathBuf::from(release),
        fetched: prefix.to_path_buf(),
        data: instance.data().to_path_buf(),
    }
}

fn write_repinned(from: &Path, to: &Path, repinned: &[(PluginName, Digest)]) -> anyhow::Result<()> {
    let text =
        std::fs::read_to_string(from).with_context(|| format!("reading {}", from.display()))?;
    let text = repinned.iter().try_fold(text, |text, (name, digest)| {
        crate::instance::repin::repinned(&text, name.as_str(), *digest)
    });
    let text = text.map_err(anyhow::Error::msg)?;
    std::fs::write(to, text).with_context(|| format!("writing {}", to.display()))
}

#[cfg(test)]
mod tests {
    use suzatary_services::plugin::{Pin, Whence};

    use super::*;

    /// A bundle the host's laws refuse is refused, whatever its pin says: this one is pinned to
    /// its own bytes and holds no tape.
    #[test]
    fn a_bundle_the_laws_refuse_is_refused_though_it_is_pinned() {
        let scratch = suzatary_testkit::scratch("admit");
        let dir = scratch.path().join("release/mine");
        std::fs::create_dir_all(&dir).expect("a bundle directory");
        std::fs::write(
            dir.join(super::super::bundled::MANIFEST),
            "name = \"mine\"\ncomponent = \"mine.wasm\"\nschema = \"mine.schema\"\n",
        )
        .expect("a manifest");
        std::fs::write(dir.join("mine.wasm"), b"component").expect("a component");
        std::fs::write(dir.join("mine.schema"), "schema").expect("a schema");
        let roots = Roots {
            release: scratch.path().join("release"),
            fetched: scratch.path().join("fetched-"),
            data: scratch.path().to_path_buf(),
        };
        let from = Whence::parse("release:mine").expect("a whence");
        let pin: Pin = Files::read(&dir).expect("the bundle").pin(from);
        let manifest = Manifest::declare("mine", pin, &[]).expect("a manifest");
        let refused = admission(&manifest, &roots, None).err();
        assert!(
            refused.is_some_and(|why| why.contains("no tape")),
            "a bundle with no tape is refused by its laws"
        );
    }
}
