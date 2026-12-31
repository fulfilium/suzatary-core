//! `suzatary-dev fixture-copy`: a copy of the served stores, made a world the live
//! journeys write in; the fixture's root signs its trust registry, so a trusted device is trusted in the copy alone.

use std::path::{Component, Path, PathBuf};

use anyhow::Context as _;

use super::fixture::{HOST, fixture_signers};
use super::fixture_live::{COPY_LOGIN, Place, Who, retarget};
use crate::instance::Instance;

#[derive(Debug, clap::Args)]
pub struct Args {
    /// A data tree the deploy copied: its stores, its `instance.toml` as a file, and neither a
    /// record of heads nor a key of the lines. The copy is rewritten in place.
    #[arg(long)]
    copy_of: PathBuf,
    #[arg(long)]
    port: u16,
    #[arg(long)]
    repo: PathBuf,
}

/// Point the copy's instance file at the fixture, adopt the fixture's keys on every chain of the
/// copy, and print what the suite needs.
///
/// # Errors
/// The copy having no readable instance file, or a chain not adopting.
pub fn run(args: &Args) -> anyhow::Result<()> {
    let root = std::path::absolute(&args.copy_of)?;
    let instance = root.join("instance.toml");
    let text = std::fs::read_to_string(&instance)
        .with_context(|| format!("reading {}", instance.display()))?;
    let place = Place {
        root: &root,
        port: args.port,
        repo: &args.repo,
    };
    std::fs::write(&instance, retarget(&text, &place, &Who::Owner)?)
        .with_context(|| format!("writing {}", instance.display()))?;
    let opened = Instance::open(&instance)?;
    contained(&opened, &root)?;
    opened
        .adopt(&fixture_signers()?)
        .whole()
        .context("adopting the fixture's keys on every chain of the copy")?;
    println!(
        "{}",
        serde_json::json!({
            "base": format!("http://{HOST}:{}", args.port),
            "root": root.display().to_string(),
            "instance": instance.display().to_string(),
            "login": COPY_LOGIN,
        })
    );
    Ok(())
}

/// Refuses a copy whose server would write outside it: an absolute path, a `..` or a link in
/// the instance file or the tree can each name a store of the deployment's own.
fn contained(instance: &Instance, root: &Path) -> anyhow::Result<()> {
    let secretary = &instance.secretary;
    let stores = [
        secretary.conversations.clone(),
        secretary.line_store(),
        secretary.line_keys(),
        secretary.line_runs(),
        secretary.card_keys(),
        secretary.renders.clone(),
        secretary.inbox.clone(),
        secretary.memory.clone(),
        secretary.memory_texts(),
        secretary.digests.clone(),
        secretary.digest_texts(),
        secretary.topics.memberships.clone(),
        secretary.topics.aliases.clone(),
    ];
    let chains = instance.chains.iter().map(|chain| chain.events.clone());
    let root = root.canonicalize()?;
    for store in chains.chain(stores) {
        // A store nothing wrote yet is judged by the nearest directory that exists.
        let there = store
            .ancestors()
            .find(|at| at.symlink_metadata().is_ok())
            .context("a store with no directory above it")?;
        let rest = store.strip_prefix(there)?;
        anyhow::ensure!(
            there.canonicalize()?.starts_with(&root)
                && !rest.components().any(|part| part == Component::ParentDir),
            "{} is outside the copy at {}: the journeys would write the deployment's own store",
            store.display(),
            root.display()
        );
    }
    Ok(())
}
