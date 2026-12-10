//! `suzatary migrate-objectives`: the one-time move of a store's `objectives.toml` into the store
//! as todos (`suzatary_plan::migration`).

use std::path::PathBuf;

use anyhow::{Context, bail};
use suzatary_base::capability::Clock;
use suzatary_io_local::clock::SystemClock;
use suzatary_plan::listed::{Store, Units, listed};
use suzatary_plan::migration::migrated;
use suzatary_plan::wait::Kept;
use suzatary_record::decoration::records_of;
use suzatary_signatures::believed::Preview;
use suzatary_signatures::chain_set::Read;
use suzatary_store::store::{Prodrome as _, Reads as _};

use crate::instance::Instance;

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The `objectives.toml` to move into the store it names.
    file: PathBuf,
    /// The chain whose store the file is about; absent is the instance file's first.
    #[arg(long)]
    chain: Option<String>,
    /// Append the records. Without it, print each open todo's price under them and write nothing.
    #[arg(long)]
    write: bool,
    /// Who is authoring; the chain's owner when absent.
    #[arg(long)]
    actor: Option<String>,
}

/// # Errors
/// The file does not move into its store (`migration::Unmigrated`), or the store does not read
/// or take the records.
pub fn run(path: &std::path::Path, args: &Args) -> anyhow::Result<()> {
    let instance = &Instance::open(path)?;
    let chain = instance.chain(args.chain.as_deref())?;
    let actor = super::todo::named(chain, args.actor.as_deref())?;
    let store = super::todo::writer(chain, &instance.signers(), &actor)?;
    let text = std::fs::read_to_string(&args.file)
        .with_context(|| format!("reading {}", args.file.display()))?;
    let now = SystemClock.now();
    let _held = store.locked().context("taking the chain's write lock")?;
    let objects = store.objects().context("reading the chain")?;
    let name = &chain.policy.name;
    let untrusted = &chain.policy.untrusted;
    let before = Read::of_objects([(name.clone(), untrusted.clone(), objects.clone())]);
    let set = before.set(now);
    let held = set.held(name)?;
    let Some(genesis) = set.home(name)? else {
        bail!("{name}: a store with no genesis holds no objectives");
    };
    let entries = set.entries(name)?;
    let moved = migrated(
        &text,
        &genesis,
        &entries,
        &records_of(&held.sides.0),
        now,
        &actor,
    )?;
    for objective in &moved.empty {
        eprintln!("{objective}: declares no todo, so it is not recorded");
    }
    let mut after = Preview::of(objects.clone()).context("reading the chain")?;
    for record in &moved.records {
        after.ahead(record.clone())?;
    }
    let read = Read::of_objects([(name.clone(), untrusted.clone(), after.objects().to_vec())]);
    let stores = [Store {
        chain: name,
        kept: Kept::Public,
        units: Units::Unknown,
    }];
    for row in listed(&read.set(now), &stores).rows {
        println!(
            "{}",
            serde_json::json!({ "todo": row.row.id, "reading": row.reading })
        );
    }
    if !args.write {
        return Ok(());
    }
    let mut preview = Preview::of(objects).context("reading the chain")?;
    super::todo::appended(&store, untrusted, &mut preview, moved.records, now)
}
