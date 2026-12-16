//! `suzatary-dev fixture-copy`: the deploy's copy of the served stores, made a world the live
//! journeys write in; the fixture's root signs its trust registry, so a trusted device is trusted in the copy alone.

use std::path::PathBuf;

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
    Instance::open(&instance)?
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
