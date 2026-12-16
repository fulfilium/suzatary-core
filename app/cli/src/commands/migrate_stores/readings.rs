//! What `secretary readings` adds for the proof of `migrate-stores`: the settled cards by phase
//! and each store's trust, each as counts and the digest of those counts.

use std::collections::BTreeMap;

use prodrome_dag::sign::Registrar;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox_reading::Reading;
use suzatary_signatures::signatures::{Provenance, Trust, Unproven};
use suzatary_store::store::Prodrome;

use crate::instance::Instance;

/// The readings, each by its name and the counts it digests, one count to a line.
pub fn of(instance: &Instance) -> anyhow::Result<[(&'static str, String); 3]> {
    let inbox = instance.inbox_store();
    let fold = inbox::fold(&inbox).map_err(|refused| anyhow::anyhow!("{}", refused.message()))?;
    let mut settled: BTreeMap<String, usize> = BTreeMap::new();
    for card in fold.objects() {
        if let Reading::One(answer) = &card.reading {
            let phase = answer.response.phase();
            if phase.settled() {
                *settled.entry(format!("{phase:?}")).or_default() += 1;
            }
        }
    }
    let roots = Registrar::Roots([instance.root().clone()].into_iter().collect());
    Ok([
        ("settled", counted(&settled)),
        ("trust-inbox", trust(&inbox, &roots)?),
        (
            "trust-lines",
            trust(&instance.conversation_stores().lines, &roots)?,
        ),
    ])
}

/// How many objects of `store` each kind of provenance reads, one to a line.
fn trust<E: prodrome_data::schema::Schema>(
    store: &impl Prodrome<E>,
    roots: &Registrar,
) -> anyhow::Result<String> {
    let trust = Trust::held(store, roots)?;
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for (name, _) in store.graph()?.objects() {
        let kind = match trust.provenance(name) {
            Some(Provenance::Proven { .. }) => "proven",
            Some(Provenance::Vouched { .. }) => "vouched",
            Some(Provenance::Predates) => "predates",
            Some(Provenance::Unproven(Unproven::Unsigned)) => "unsigned",
            Some(Provenance::Unproven(
                Unproven::Forged | Unproven::Untrusted { .. } | Unproven::Revoked { .. },
            )) => "refused",
            None => "unread",
        };
        *counts.entry(kind).or_default() += 1;
    }
    Ok(counted(&counts))
}

/// The counts each reading digests, under its name.
pub fn print(
    readings: &[(&'static str, String)],
    out: &mut impl std::io::Write,
) -> std::io::Result<()> {
    for (name, counts) in readings {
        writeln!(out, "{name}: {}", counts.trim_end().replace('\n', ", "))?;
    }
    Ok(())
}

/// One `name count` to a line, in name order.
fn counted<K: std::fmt::Display>(counts: &BTreeMap<K, usize>) -> String {
    counts
        .iter()
        .map(|(name, count)| [name.to_string(), count.to_string()].join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}
