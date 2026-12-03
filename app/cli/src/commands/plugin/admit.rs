//! `suzatary plugin fetches` and `suzatary plugin admit`: what a deploy fetches of the declared
//! plugins, and the check it holds each bundle to before it moves any unit.

use std::path::Path;

use anyhow::bail;

use super::bundled::Files;
use super::{Bundles, roots};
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

/// Hold each declared plugin's bundle to the digests its table pins and to the host's laws over
/// the bundle's tapes, one line each; every plugin is checked, and any refusal fails the whole.
///
/// # Errors
/// The plugins refused, after each is named on its line.
pub fn admit(path: &Path, bundles: &Bundles) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    let roots = roots(&instance, bundles);
    let mut refused = Vec::new();
    for manifest in &instance.plugins.manifests {
        let name = manifest.name();
        let dir = manifest.pin().from.dir(&roots, name);
        let admitted = Files::pinned(manifest, &roots)
            .map_err(anyhow::Error::msg)
            .and_then(|files| super::check::admitted(&dir, &files));
        match admitted {
            Ok(admitted) => println!(
                "plugin {name}: {} admitted, contract {}, {} tape(s)",
                manifest.pin().from,
                admitted.contract,
                admitted.tapes.len()
            ),
            Err(why) => {
                println!("plugin {name}: {} REFUSED: {why:#}", manifest.pin().from);
                refused.push(name.to_string());
            }
        }
    }
    if instance.plugins.manifests.is_empty() {
        println!("plugin: none declared in {}", instance.path.display());
    }
    if refused.is_empty() {
        Ok(())
    } else {
        bail!(
            "plugin admit refused {}: the lines above say why",
            refused.join(", ")
        )
    }
}
