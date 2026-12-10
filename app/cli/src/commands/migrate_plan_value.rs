//! `suzatary migrate-plan-value`: the counts of what the Prodrome's plan value, form C, changes in
//! an instance's trees, and the translation of each todo's priority or deadline under an offset
//! (`suzatary_plan::plan_value`).

use anyhow::Context;
use suzatary_base::capability::Clock;
use suzatary_io_local::clock::SystemClock;
use suzatary_plan::plan_value::{Counts, counts, translations};
use suzatary_record::decoration::records_of;
use suzatary_signatures::believed::Preview;
use suzatary_signatures::chain_set::Read;
use suzatary_store::store::{Prodrome as _, Reads as _};

use crate::instance::Instance;

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The chain to read; absent is every chain of the instance.
    #[arg(long)]
    chain: Option<String>,
    /// Append the revisions. Without it, print the counts and write nothing.
    #[arg(long)]
    write: bool,
    /// Who is authoring; each chain's owner when absent.
    #[arg(long)]
    actor: Option<String>,
}

/// # Errors
/// A chain does not read, or does not take a revision.
pub fn run(path: &std::path::Path, args: &Args) -> anyhow::Result<()> {
    let instance = &Instance::open(path)?;
    let chains = match &args.chain {
        Some(name) => vec![instance.chain(Some(name))?],
        None => instance.chains.iter().collect(),
    };
    let now = SystemClock.now();
    let mut total = Counts::default();
    let mut translated = 0;
    for chain in chains {
        let actor = super::todo::named(chain, args.actor.as_deref())?;
        let store = super::todo::writer(chain, &instance.signers(), &actor)?;
        let _held = store.locked()?;
        let objects = store.objects()?;
        let name = &chain.policy.name;
        let untrusted = &chain.policy.untrusted;
        let before = Read::of_objects([(name.clone(), untrusted.clone(), objects.clone())]);
        let set = before.set(now);
        let held = set.held(name)?;
        let entries = set.entries(name)?;
        let records = records_of(&held.sides.0);
        total = total + counts(&entries, &records);
        let revisions = translations(&entries, &records, now, &actor)
            .map_err(|refusal| anyhow::anyhow!("{name}: {}", refusal.message()))?;
        translated += revisions.len();
        if args.write {
            let mut preview = Preview::of(objects)?;
            super::todo::appended(&store, untrusted, &mut preview, revisions, now)
                .with_context(|| format!("writing to {name}"))?;
        }
    }
    println!(
        "{}",
        serde_json::json!({
            "done_under_mean": total.done_under_mean,
            "todo_under_gate": total.todo_under_gate,
            "untranslated_prices": total.untranslated_prices,
            if args.write { "translated" } else { "to_translate" }: translated,
        })
    );
    Ok(())
}
