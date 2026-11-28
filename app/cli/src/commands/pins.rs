//! `suzatary verify --pins` and `suzatary prodrome record --pins`: SPEC §9's claims about each
//! chain of the instance, held to the pins recorded beside the instance file (`pins.toml`).
//!
//! For each chain, at the instant of the run: every file in `objects/` parses, prints back to its
//! own bytes and is named by their SHA-256 (§2, §3); the chain reads clean as a DAG; every head
//! its pin recorded is still read, and it prices at least as many todos as then; and every
//! function links and prices in [0, 1], a resolved todo at exactly 1.0 (§6). A finding names its
//! chain and the file, object, head or todo it is about, never what that holds: the output
//! reaches a log, and the chains are the owner's.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use prodrome_dag::dag::Dag;
use prodrome_data::event::{Envelope, Hash, parents_of};
use prodrome_data::instant::instant_of;
use prodrome_data::literal::{Datetime, Open, parse_literal, print_literal};
use prodrome_fpl::fpl::{fulfillment, link};
use sha2::{Digest as _, Sha256};
use suzatary_base::capability::Clock as _;
use suzatary_base::chains::ChainName;
use suzatary_conversations::nonempty::NonEmpty;
use suzatary_signatures::believed::Believed;
use suzatary_store::store::{Reads as _, linearised};

use crate::instance::{ChainDir, Instance};

/// The pins' file, beside the instance file: the deployment's data, never the code's.
const FILE: &str = "pins.toml";

const HEADER: &str = "# Each chain's heads and priced todos when `suzatary prodrome record --pins` \
                      last ran;\n# `suzatary verify --pins` holds the chain to them.\n";

/// What a deployment recorded of one chain: its heads then, and how many todos it priced.
#[derive(Debug)]
struct Pin {
    heads: NonEmpty<Hash>,
    priced: usize,
}

/// A pin as `pins.toml` spells it.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Spelled {
    heads: NonEmpty<String>,
    priced: usize,
}

/// Every pin the file holds, by chain; `None` where no file was ever recorded.
fn read(path: &Path) -> anyhow::Result<Option<BTreeMap<ChainName, Pin>>> {
    if !path.exists() {
        return Ok(None);
    }
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let spelled: BTreeMap<ChainName, Spelled> =
        toml::from_str(&text).with_context(|| format!("{} is not a pins file", path.display()))?;
    spelled
        .into_iter()
        .map(|(chain, pin)| {
            let named = |head: &String| {
                Hash::new(head.as_str()).with_context(|| {
                    format!("{}: a head of {chain} is no object's name", path.display())
                })
            };
            let heads = NonEmpty::new(
                named(pin.heads.first())?,
                pin.heads.as_slice()[1..]
                    .iter()
                    .map(named)
                    .collect::<anyhow::Result<_>>()?,
            );
            Ok((
                chain,
                Pin {
                    heads,
                    priced: pin.priced,
                },
            ))
        })
        .collect::<anyhow::Result<_>>()
        .map(Some)
}

fn write(path: &Path, pins: &BTreeMap<ChainName, Pin>) -> anyhow::Result<()> {
    let spelled: BTreeMap<&ChainName, Spelled> = pins
        .iter()
        .map(|(chain, pin)| {
            (
                chain,
                Spelled {
                    heads: pin.heads.map(|head| head.as_str().to_owned()),
                    priced: pin.priced,
                },
            )
        })
        .collect();
    let text = format!("{HEADER}{}", toml::to_string(&spelled)?);
    suzatary_os::durable::replace(path, text.as_bytes(), suzatary_os::durable::Mode::Readable)
        .with_context(|| format!("writing {}", path.display()))
}

fn beside(instance: &Instance) -> PathBuf {
    instance.path.with_file_name(FILE)
}

fn now() -> Datetime {
    suzatary_io_local::clock::SystemClock.now()
}

/// `verify --pins`: every chain held to its pin; non-zero on any finding, or where no pins were
/// ever recorded, since a deployment that never recorded has pinned nothing.
pub(crate) fn check(instance: &Instance) -> anyhow::Result<()> {
    let path = beside(instance);
    let Some(pins) = read(&path)? else {
        bail!(
            "no pins recorded at {}: `suzatary prodrome record --pins` records them",
            path.display()
        );
    };
    let at = now();
    let mut found = strays(instance, &pins);
    for chain in instance.chains.iter() {
        let name = &chain.policy.name;
        let pin = pins.get(name);
        let findings = match (held(chain, pin, at), pin) {
            (Ok(reading), Some(_)) => {
                println!(
                    "pins: {name} OK — {} head(s) read, {} todo(s) priced",
                    reading.heads.as_slice().len(),
                    reading.priced
                );
                Vec::new()
            }
            (Ok(_), None) => vec![Finding::Unpinned],
            (Err(findings), Some(_)) => findings,
            (Err(findings), None) => with(findings, Finding::Unpinned),
        };
        found.extend(findings.into_iter().map(|f| (name.clone(), f)));
    }
    reported(&found)
}

/// `prodrome record --pins`: each chain's heads and priced count written as its pin, only where
/// every chain holds its present pin, so a new pin always holds the old one.
pub(crate) fn record(instance: &Instance) -> anyhow::Result<()> {
    let path = beside(instance);
    let pins = read(&path)?.unwrap_or_default();
    let at = now();
    let mut found = strays(instance, &pins);
    let mut recorded = BTreeMap::new();
    for chain in instance.chains.iter() {
        let name = &chain.policy.name;
        match held(chain, pins.get(name), at) {
            Ok(reading) => {
                recorded.insert(name.clone(), reading);
            }
            Err(findings) => found.extend(findings.into_iter().map(|f| (name.clone(), f))),
        }
    }
    reported(&found).context("no pins recorded")?;
    write(&path, &recorded)?;
    for (name, pin) in &recorded {
        println!(
            "pins: {name} recorded — {} head(s), {} todo(s) priced",
            pin.heads.as_slice().len(),
            pin.priced
        );
    }
    Ok(())
}

/// A pin of a chain the instance does not serve: a lost chain, or one renamed.
fn strays(instance: &Instance, pins: &BTreeMap<ChainName, Pin>) -> Vec<(ChainName, Finding)> {
    let served: BTreeSet<&ChainName> = instance.chains.iter().map(|c| &c.policy.name).collect();
    pins.keys()
        .filter(|chain| !served.contains(chain))
        .map(|chain| (chain.clone(), Finding::NoSuchChain))
        .collect()
}

fn reported(found: &[(ChainName, Finding)]) -> anyhow::Result<()> {
    for (chain, finding) in found {
        eprintln!("pins: {chain}: {finding}");
    }
    if found.is_empty() {
        return Ok(());
    }
    bail!("{} pin finding(s) across the chains", found.len())
}

/// One claim about a chain that does not hold, and the entity it is about.
#[derive(Debug)]
enum Finding {
    /// A file or directory of `objects/` that does not read.
    Unreadable {
        what: String,
        why: String,
    },
    NotAnObject {
        file: String,
    },
    Unparsed {
        object: String,
    },
    Reprinted {
        object: String,
    },
    Misnamed {
        object: String,
    },
    /// The chain does not read as a DAG, so nothing after it is claimed.
    Unread(String),
    /// One of the app's fsck findings (`Objects::verify`).
    Fsck(String),
    Headless,
    HeadUnread(Hash),
    MergeOfOne(Hash),
    EventOfMany(Hash),
    PinLost(Hash),
    FewerPriced {
        now: usize,
        pinned: usize,
    },
    Unpinned,
    NoSuchChain,
    Unfolded(String),
    Unlinked {
        todo: String,
        why: String,
    },
    OutOfRange {
        todo: String,
        value: f64,
    },
    ResolvedNotOne {
        todo: String,
        value: Option<f64>,
    },
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Finding::Unreadable { what, why } => write!(f, "stored format: {what} reads: {why}"),
            Finding::NotAnObject { file } => {
                write!(f, "stored format: {file} is not an object's `.py`")
            }
            Finding::Unparsed { object } => write!(f, "stored format: {object} does not parse"),
            Finding::Reprinted { object } => {
                write!(
                    f,
                    "stored format: print(parse(..)) of {object} is not its file"
                )
            }
            Finding::Misnamed { object } => {
                write!(
                    f,
                    "stored format: the SHA-256 of {object}'s bytes is not its name"
                )
            }
            Finding::Unread(why) => write!(f, "dag: the chain does not read: {why}"),
            Finding::Fsck(found) => write!(f, "dag: {found}"),
            Finding::Headless => write!(f, "dag: the chain has no head"),
            Finding::HeadUnread(head) => write!(f, "dag: head {head} is no object it reads"),
            Finding::MergeOfOne(object) => {
                write!(f, "dag: {object} is a merge of fewer than two parents")
            }
            Finding::EventOfMany(object) => {
                write!(
                    f,
                    "dag: {object} is an event sealed on more than one parent"
                )
            }
            Finding::PinLost(head) => write!(f, "pin: pinned head {head} is no object it reads"),
            Finding::FewerPriced { now, pinned } => write!(
                f,
                "pin: it prices {now} todo(s), fewer than the {pinned} pinned"
            ),
            Finding::Unpinned => write!(
                f,
                "pin: no pin for this chain: `suzatary prodrome record --pins` records one"
            ),
            Finding::NoSuchChain => write!(
                f,
                "pin: the instance serves no such chain; remove its table from the pins file \
                 if the chain is gone"
            ),
            Finding::Unfolded(why) => write!(f, "price: the chain does not fold: {why}"),
            Finding::Unlinked { todo, why } => {
                write!(f, "price: the function of {todo} does not link: {why}")
            }
            Finding::OutOfRange { todo, value } => {
                write!(f, "price: {todo} prices at {value}, outside [0, 1]")
            }
            Finding::ResolvedNotOne { todo, value } => {
                write!(
                    f,
                    "price: {todo} is resolved and prices at {value:?}, not 1.0"
                )
            }
        }
    }
}

/// Every claim about `chain` at `at`, against `pin` where it has one: when they all hold, the
/// chain's heads and priced count, its pin if recorded now; else each claim that does not.
fn held(chain: &ChainDir, pin: Option<&Pin>, at: Datetime) -> Result<Pin, Vec<Finding>> {
    let mut found = stored(&chain.events.join("objects"));
    let objects = super::chain_at(chain.events.clone(), chain.policy.untrusted.clone());
    let (read, heads) = match (linearised(objects.inner()), objects.tips()) {
        (Ok(read), Ok(heads)) => (read, heads),
        (Err(why), _) => return Err(with(found, Finding::Unread(why.to_string()))),
        (_, Err(why)) => return Err(with(found, Finding::Unread(why.to_string()))),
    };
    found.extend(objects.verify().into_iter().map(Finding::Fsck));
    let names: BTreeSet<&Hash> = read.iter().map(|(name, _)| name).collect();
    found.extend(
        heads
            .iter()
            .filter(|head| !names.contains(head))
            .cloned()
            .map(Finding::HeadUnread),
    );
    found.extend(read.iter().filter_map(|(name, object)| arity(name, object)));
    if let Some(pin) = pin {
        found.extend(
            pin.heads
                .as_slice()
                .iter()
                .filter(|head| !names.contains(head))
                .cloned()
                .map(Finding::PinLost),
        );
    }
    let priced = match priced(read, chain, at) {
        Ok((priced, findings)) => {
            found.extend(findings);
            priced
        }
        Err(why) => return Err(with(found, why)),
    };
    if let Some(pin) = pin.filter(|pin| priced < pin.priced) {
        found.push(Finding::FewerPriced {
            now: priced,
            pinned: pin.priced,
        });
    }
    match NonEmpty::of(heads) {
        Some(heads) if found.is_empty() => Ok(Pin { heads, priced }),
        Some(_) => Err(found),
        None => Err(with(found, Finding::Headless)),
    }
}

fn with(mut found: Vec<Finding>, finding: Finding) -> Vec<Finding> {
    found.push(finding);
    found
}

/// SPEC §9 law 1 over a directory of objects, read through the open vocabulary (any constructor
/// in keyword form) because this is §2 alone. It names no type of this application, so it can
/// join the Prodrome's store.
fn stored(dir: &Path) -> Vec<Finding> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(why) => {
            return vec![Finding::Unreadable {
                what: dir.display().to_string(),
                why: why.to_string(),
            }];
        }
    };
    entries
        .filter_map(|entry| match entry {
            Ok(entry) => object(&entry.path()),
            Err(why) => Some(Finding::Unreadable {
                what: dir.display().to_string(),
                why: why.to_string(),
            }),
        })
        .collect()
}

/// The claim of law 1 about one file, where it does not hold.
fn object(path: &Path) -> Option<Finding> {
    let file = path.file_name()?.to_string_lossy().into_owned();
    let Some(name) = file.strip_suffix(".py") else {
        return Some(Finding::NotAnObject { file });
    };
    let object = name.to_owned();
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(why) => {
            return Some(Finding::Unreadable {
                what: file,
                why: why.to_string(),
            });
        }
    };
    let Ok(value) = parse_literal(&text, &Open) else {
        return Some(Finding::Unparsed { object });
    };
    if print_literal(&value) != text {
        return Some(Finding::Reprinted { object });
    }
    (hex::encode(Sha256::digest(text.as_bytes())) != name).then_some(Finding::Misnamed { object })
}

/// A legacy object is an event on at most one parent or a merge of two or more with no event;
/// every other kind has its shape checked by the fsck.
fn arity(name: &Hash, object: &suzatary_record::record::Envelope) -> Option<Finding> {
    let legacy = matches!(object, Envelope::Sealed { .. } | Envelope::Woven { .. });
    let parents = parents_of(object).len();
    match (legacy, object.event()) {
        (true, None) if parents < 2 => Some(Finding::MergeOfOne(name.clone())),
        (true, Some(_)) if parents > 1 => Some(Finding::EventOfMany(name.clone())),
        _ => None,
    }
}

/// How many todos the chain prices at `at`, and each function that does not link or price in
/// [0, 1]; `Err` where it does not fold.
fn priced(
    read: Vec<(Hash, suzatary_record::record::Envelope)>,
    chain: &ChainDir,
    at: Datetime,
) -> Result<(usize, Vec<Finding>), Finding> {
    let nodes = read
        .into_iter()
        .collect::<Dag<_>>()
        .nodes()
        .map_err(|why| Finding::Unfolded(why.to_string()))?;
    let believed = Believed::of(&nodes, at, &chain.policy.untrusted)
        .map_err(|why| Finding::Unfolded(why.to_string()))?;
    let linkable = believed.linkable();
    let now = instant_of(at);
    let found = believed
        .functions
        .iter()
        .filter_map(|(todo, term)| {
            let todo = todo.as_str();
            let closed = match link(term, &linkable) {
                Ok(closed) => closed,
                Err(why) => {
                    return Some(Finding::Unlinked {
                        todo: todo.to_owned(),
                        why: why.to_string(),
                    });
                }
            };
            // `∅` where nothing in the function has a number (a `Conj` of only unpriced
            // subtodos).
            let value = fulfillment(&closed, now, &believed.env);
            if believed.env.outcomes.contains_key(todo) {
                // `fold::flatten` puts a literal `Flat(1.0)` there, and a tolerance would pass
                // a curve that merely approaches it.
                #[allow(
                    clippy::float_cmp,
                    reason = "the piece is a literal 1.0, not a computed value"
                )]
                let one = value == Some(1.0);
                return (!one).then(|| Finding::ResolvedNotOne {
                    todo: todo.to_owned(),
                    value,
                });
            }
            value
                .filter(|value| !(0.0..=1.0).contains(value))
                .map(|value| Finding::OutOfRange {
                    todo: todo.to_owned(),
                    value,
                })
        })
        .collect();
    Ok((believed.functions.len(), found))
}
