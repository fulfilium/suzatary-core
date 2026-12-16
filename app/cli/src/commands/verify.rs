//! `suzatary verify`: the stores' fsck, non-zero on a problem, on which `train data-push`
//! aborts before committing, since a bad object in a Merkle log must not reach the remote. It
//! prints every object of every prodrome again with this build, so the deploy's preflight, which
//! runs the new build's `verify`, refuses a build that prints a stored object as another.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::bail;
use suzatary_base::chains::ChainName;
use suzatary_stores::stores::{Database, Kind};

use super::store_at::StoreAt;
use super::store_of;
use crate::instance::Instance;
use crate::interpreters::{file_store, upload_store};
use prodrome_data::event::Hash;
use suzatary_base::capability::Clock as _;
use suzatary_io_chains::objects::Objects;
use suzatary_io_local::clock::SystemClock;
use suzatary_io_local::texts::Texts;
use suzatary_lines::first_read;
use suzatary_lines::secretary::prune;
use suzatary_record::moves;
use suzatary_signatures::believed::Preview;
use suzatary_store::store::{Prodrome, Reads as _};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Check instead each line this directory holds, `<name>.py` as the last commit held it,
    /// against the lines' store: the commit held the whole its name hashes, the store keeps that
    /// whole's husk, and no key opens a word of it, now or later.
    #[arg(long, conflicts_with = "store")]
    husked: Option<std::path::PathBuf>,
    /// Check instead each chain against SPEC §9 and the pins beside the instance file
    /// (`pins.toml`): its objects' stored format, its DAG, every pinned head still read, and
    /// every todo priced in [0, 1].
    #[arg(long, conflicts_with_all = ["store", "husked"])]
    pins: bool,
    #[command(flatten)]
    store: StoreAt,
}

pub fn run(path: &Path, args: &Args) -> anyhow::Result<()> {
    args.store.or_instance(
        path,
        |dir| {
            let store = super::chain_at(dir.to_owned(), prodrome_data::policy::Untrusted::none());
            let what = Kind::Chain.name().to_owned();
            reported(
                &[(what.clone(), store.verify())],
                &BTreeMap::from([(what, dir.to_owned())]),
                &BTreeMap::new(),
            )
        },
        |instance| match (&args.husked, args.pins) {
            (_, true) => super::pins::check(&instance),
            (Some(was), false) => husked(&instance, was),
            (None, false) => every_store(&instance),
        },
    )
}

/// The plugins' stores are cache tier, never pushed, so they are not checked.
fn every_store(instance: &Instance) -> anyhow::Result<()> {
    let mut findings: Vec<(String, Vec<String>)> = Vec::new();
    let mut reprinted = BTreeMap::new();
    let stores: Vec<_> = instance
        .chains
        .iter()
        .map(|chain| (chain.policy.name.clone(), store_of(chain)))
        .collect();
    let inbox = instance.inbox_store();
    let conversations = instance.conversation_stores();
    let memory = instance.memory_store();
    let memory_texts = Texts::open(instance.secretary.memory_texts());
    let digests = instance.digest_store();
    let digest_texts = Texts::open(instance.secretary.digest_texts());
    let decisions = Objects::open(instance.decisions());
    let topics = instance.secretary.topics.open();
    let asks = Objects::open(instance.asks());
    let triage = suzatary_io_local::state::State::open(instance.mail.state.clone());
    let triage_local = suzatary_io_local::state::Local::open(instance.local.mail());
    let devices = suzatary_io_chains::devices::Devices::open(instance.paths.devices.clone());
    let uploads = upload_store(instance);
    let kept = file_store(instance);
    let chains: BTreeMap<ChainName, &dyn Prodrome<_>> = stores
        .iter()
        .map(|(name, store)| (name.clone(), store as &dyn Prodrome<_>))
        .collect();
    let database = Database {
        chains,
        inbox: &inbox,
        conversations: &conversations.lines,
        line_keys: &conversations.keys,
        memory: &memory,
        memory_texts: &memory_texts,
        digests: &digests,
        digest_texts: &digest_texts,
        decisions: &decisions,
        topics: &topics.memberships,
        topic_aliases: &topics.aliases,
        asks: &asks,
        plugins: BTreeMap::new(),
        triage: &triage,
        triage_local: &triage_local,
        devices: &devices,
        uploads: &uploads,
        kept: &kept,
    };
    let requests = suzatary_io_local::requests::Requests::open(
        instance.requests(),
        instance.paths.answers.clone(),
    );
    let stray = first_read::first("stores", || {
        for checked in database.verify() {
            reprinted.insert(checked.store.clone(), checked.reprinted);
            findings.push((checked.store, checked.findings));
        }
        prune::stray(conversations.conversations())
    })
    .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    if let Some((_, lines)) = findings.iter_mut().find(|(what, _)| what == "lines") {
        lines.extend(stray);
    }
    for (what, stale) in stale_moves(instance)? {
        match findings.iter_mut().find(|(held, _)| *held == what) {
            Some((_, lines)) => lines.extend(stale),
            None => findings.push((what, stale)),
        }
    }
    findings.push(("requests".to_owned(), requests.verify()));

    let roots: BTreeMap<String, PathBuf> = Kind::ALL
        .iter()
        .flat_map(|kind| instance.directories(*kind))
        .collect();
    reported(&findings, &roots, &reprinted)
}

/// Each chain's moves whose situation can no longer take one, under the chain's name as
/// `Database::verify` keys it.
fn stale_moves(instance: &Instance) -> anyhow::Result<Vec<(String, Vec<String>)>> {
    let now = SystemClock.now();
    instance
        .chains
        .iter()
        .map(|chain| {
            let preview = Preview::of(store_of(chain).objects()?)?;
            Ok((
                format!("{} {}", chain.policy.name, Kind::Chain.name()),
                moves::stale(&preview.sides().0, now, &chain.policy.untrusted),
            ))
        })
        .collect()
}

/// Each store's findings, and an OK line naming its root, and how many of its objects were
/// printed again where `reprinted` counts them, for a store with none; an error when there is a
/// finding.
fn reported(
    findings: &[(String, Vec<String>)],
    roots: &BTreeMap<String, PathBuf>,
    reprinted: &BTreeMap<String, usize>,
) -> anyhow::Result<()> {
    let mut total = 0;
    for (what, problems) in findings {
        total += problems.len();
        if problems.is_empty() {
            let ok = match reprinted.get(what) {
                Some(objects) => format!("{what} OK, {objects} object(s) print as stored"),
                None => format!("{what} OK"),
            };
            match roots.get(what) {
                Some(root) => println!("{ok} — {}", root.display()),
                None => println!("{ok}"),
            }
        }
        for problem in problems {
            eprintln!("{what}: {problem}");
        }
    }
    if total == 0 {
        return Ok(());
    }
    bail!("{total} problem(s) across the stores checked")
}

fn husked(instance: &Instance, was: &Path) -> anyhow::Result<()> {
    let stores = instance.conversation_stores();
    let objects = stores.lines.inner().root().join("objects");
    let mut committed = Vec::new();
    for file in std::fs::read_dir(was)? {
        let file = file?.path();
        let name = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        committed.push((Hash::new(name)?, std::fs::read(&file)?));
    }
    let now = |name: &Hash| std::fs::read(objects.join(format!("{}.py", name.to_hex()))).ok();
    let findings = first_read::first("husked lines", || {
        prune::admitted(stores.conversations(), &committed, now)
    })
    .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    for finding in &findings {
        println!("husked FAIL — {finding}");
    }
    if !findings.is_empty() {
        bail!("{} line(s) are not the husks of dead lines", findings.len());
    }
    println!("husked OK — {} line(s)", committed.len());
    Ok(())
}
