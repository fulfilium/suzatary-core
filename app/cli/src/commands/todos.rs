//! `suzatary todos open`: the one list of every store the deployment reads, which the briefing
//! and the agent's dedup read; an unconfirmed triage-authored todo is marked where it stands,
//! never moved or sunk.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use clap::Subcommand;
use prodrome_data::event::TodoId;
use prodrome_data::instant::{datetime_of, instant_of};
use prodrome_data::literal::Datetime;
use prodrome_fpl::fpl::{self, Prodrome};
use suzatary_base::chains::ChainName;
use suzatary_base::reference::{GlobalTodo, Reference, TodoRef};
use suzatary_plan::came_true::DEFAULT_AFTER;
use suzatary_plan::gapped::gapped;
use suzatary_plan::grouped::{Placed, grouped};
use suzatary_plan::listed::{
    Calibration, Composition, ListRow, Listed, Store, Unresolved, Urgency, Value, Values, listed,
    todos,
};
use suzatary_plan::priced::{Objective, Rows};
use suzatary_plan::replay::{Frame, frame};
use suzatary_plan::trial::{Jitter, Reader, Study};
use suzatary_plan::wait::{Audience, Held, Kept, Missing, Wait, blocker};
use suzatary_record::decoration::records_of;
use suzatary_signatures::chain_set::{ChainSet, home};
use suzatary_signatures::chain_set::{NotAMember, Read};
use suzatary_todo::shown::{Priority, gain, percent};

mod migrate_links;
mod moves;

use super::at::At;
use super::store_at::StoreAt;
use crate::instance::{Charted, Copied, Instance, Since, Tree};

#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
    /// Only this store's rows; absent is every store, chains and followed stores alike.
    #[arg(long, global = true, value_name = "NAME")]
    chain: Option<String>,
    #[command(flatten)]
    store: StoreAt,
    #[command(flatten)]
    at: At,
}

#[derive(Debug, Subcommand)]
pub enum Action {
    /// The open todos by what they move: each group with the situations it names, each situation
    /// with the todos that move it, a todo that moves two under both, and last the todos that move
    /// no situation. A todo prints the gain of doing it; under a situation the highest gain stands first.
    ///
    /// With `--objective`, every store's actions are priced under that todo, and each row also
    /// shows its price under the root of its own store.
    Open {
        /// Print the rows as JSON instead of as a list.
        #[arg(long)]
        json: bool,
        /// Price every store's actions under this group: `todo:<chain>/<id>`, or
        /// `todo:+<genesis>/<id>` where the genesis prefix names one held store.
        #[arg(long, value_name = "REF")]
        objective: Option<Reference>,
    },
    /// The situations of each store's objective that may need actions nobody wrote down: one line
    /// each, `chain situation pull cover`, the largest pull first and, at one pull, the lowest
    /// cover first. The pull is the value of the plan with the situation raised by 0.2, over the
    /// value of the plan. The cover is the share of that rise that open actions already claim. A
    /// gap is a prompt to write two or three actions that move the situation. It has no price and
    /// never stands among the actions of `todos open`.
    Gaps,
    /// Replace the effects of the store `--chain` names by links, in one signed write under the
    /// chain's lock, and print counts only, never a title or an id. A chain with a cost move
    /// (`AtMost`) is refused with the count and nothing is written, unless `--drop-costs` removes
    /// those moves in the same write.
    MigrateLinks {
        /// Drop every cost move (`AtMost`) in the same write, and print how many.
        #[arg(long)]
        drop_costs: bool,
        /// The writer; the chain's owner when absent.
        #[arg(long)]
        actor: Option<String>,
    },
    /// The open todos of the store `--chain` names priced twice, by today's reading and by the
    /// links of `docs/CHORES-PLAN-2026-12-16.md`, and how the two lists differ. It prints counts
    /// only, never a title or an id, and writes nothing.
    ///
    /// With `--jitter`, it also moves each situation's level by a uniform draw in
    /// `[-SPREAD, +SPREAD]`, clamped to `[0, 1]`, `--draws` times from `--seed`, and prints for each
    /// reading in how many draws the first row stays first and how many of its top ten stay in the
    /// top ten. With `--against`, it also prints how many pairs of the ids in FILE (one a line, in a
    /// reader's order) each reading, and the order by date filed, puts in the same order.
    Trial {
        #[arg(long, value_name = "SPREAD", requires_all = ["draws", "seed"])]
        jitter: Option<f64>,
        #[arg(long, value_name = "N", requires = "jitter")]
        draws: Option<NonZeroU32>,
        #[arg(long, value_name = "U64", requires = "jitter")]
        seed: Option<u64>,
        #[arg(long, value_name = "FILE")]
        against: Option<PathBuf>,
    },
    /// The same readings at each instant from `--from` to `--at` (default now), `--every` apart:
    /// the value of each store's root and of each group, and the open rows by price. It only reads.
    /// With `--json`, one record per line.
    ///
    /// With `--moves`, no frames: each action closed done after `--from` is read `--after` days
    /// past its close, and the moves it predicted (a situation held at or above, or at or below, a
    /// level) are counted as came true, did not, or unknown where no level was written since.
    /// Only an action whose `--after` days have passed by `--at` is read. It prints counts and
    /// situation ids only.
    Replay {
        /// The first instant, an ISO date or instant (UTC).
        #[arg(long, value_name = "INSTANT", value_parser = super::at::instant)]
        from: Datetime,
        /// The step between instants: a count and `d`, `h` or `m`, as `1d`.
        #[arg(long, value_name = "STEP", value_parser = step, required_unless_present = "moves", conflicts_with = "moves")]
        every: Option<chrono::Duration>,
        /// Print each instant as one JSON record.
        #[arg(long, conflicts_with = "moves")]
        json: bool,
        /// Check the moves of closed actions against the levels the store later read.
        #[arg(long)]
        moves: bool,
        /// Days past each close at which the level is read; default 7.
        #[arg(long, value_name = "DAYS", requires = "moves")]
        after: Option<NonZeroU32>,
    },
}

struct Listing {
    read: Read,
    stores: Vec<(ChainName, Kept)>,
    follows: Vec<(ChainName, Copied)>,
}

/// A declared store that is absent is reported and the list succeeds; one that is there and does
/// not read, or the `--chain` store not read, fails the command after the rows that did read.
pub fn run(path: &Path, args: &Args) -> anyhow::Result<()> {
    let read = args.store.or_instance(
        path,
        |dir| {
            if let Some(name) = &args.chain {
                bail!("--chain {name} names a chain of an instance file; --store reads none");
            }
            let (read, name) = super::store_at::by_path(dir)?;
            Ok(Listing {
                read,
                stores: vec![(name, Kept::Followed)],
                follows: Vec::new(),
            })
        },
        |instance| Ok(of_instance(&instance)),
    )?;
    if let Some(name) = &args.chain
        && !read.stores.iter().any(|(chain, _)| chain.as_str() == name)
    {
        let names: Vec<&str> = read
            .stores
            .iter()
            .map(|(chain, _)| chain.as_str())
            .collect();
        bail!(
            "no store named {name:?}; the list reads {}",
            names.join(", ")
        );
    }
    match &args.action {
        Action::Open { json, objective } => {
            let shape = if *json { Shape::Json } else { Shape::Grouped };
            open_todos(
                &read,
                args.chain.as_deref(),
                args.at.or_now(),
                shape,
                objective.as_ref(),
            )
        }
        Action::MigrateLinks { actor, drop_costs } => migrate_links::run(
            path,
            args.chain.as_deref(),
            actor.as_deref(),
            if *drop_costs {
                migrate_links::OnCosts::Drop
            } else {
                migrate_links::OnCosts::Refuse
            },
        ),
        Action::Gaps => gaps(&read, args.chain.as_deref(), args.at.or_now()),
        Action::Trial {
            jitter,
            draws,
            seed,
            against,
        } => {
            let jitter = match (jitter, draws, seed) {
                (Some(spread), Some(draws), Some(seed)) => {
                    Some(Jitter::new(*spread, *draws, *seed)?)
                }
                _ => None,
            };
            trial(
                &read,
                args.chain.as_deref(),
                args.at.or_now(),
                jitter.as_ref(),
                against.as_deref(),
            )
        }
        Action::Replay {
            from,
            every,
            json,
            moves,
            after,
        } => match (every, *moves) {
            (None, true) => moves::run(
                &read,
                args.chain.as_deref(),
                *from,
                args.at.or_now(),
                after.unwrap_or(DEFAULT_AFTER),
            ),
            (Some(every), false) => replay(
                &read,
                args.chain.as_deref(),
                *from,
                *every,
                args.at.or_now(),
                *json,
            ),
            (None, false) | (Some(_), true) => {
                bail!("replay takes --every or --moves, not both or neither")
            }
        },
    }
}

/// The one list of every store `read` holds, read at `at`, each row under its own store's root.
fn listed_at(read: &Listing, at: Datetime) -> Listed {
    listed_under(&read.read.set(at), read, &Objective::Own)
}

fn listed_under(set: &ChainSet<'_>, read: &Listing, objective: &Objective) -> Listed {
    let stores: Vec<Store<'_>> = read
        .stores
        .iter()
        .map(|(chain, kept)| Store { chain, kept: *kept })
        .collect();
    listed(set, &stores, objective)
}

/// The node `--objective` names, by the rule that resolves a reference written in this deployment.
fn objective_of(
    set: &ChainSet<'_>,
    stores: &[(ChainName, Kept)],
    named: Option<&Reference>,
) -> anyhow::Result<Objective> {
    let Some(reference) = named else {
        return Ok(Objective::Own);
    };
    let todo =
        resolved(&held(set, stores), reference).map_err(|e| anyhow::anyhow!("--objective {e}"))?;
    let prodrome = set
        .home(&todo.chain)?
        .map_or(Prodrome::Legacy, Prodrome::Genesis);
    Ok(Objective::Under((prodrome, todo.id)))
}

/// A step of a count and a unit, `d`ays, `h`ours or `m`inutes, longer than none.
fn step(text: &str) -> Result<chrono::Duration, String> {
    let (count, unit) = text.split_at(text.char_indices().last().map_or(0, |(at, _)| at));
    let count: i64 = count
        .parse()
        .map_err(|_| format!("{text:?}: a count and d, h or m"))?;
    let step = match unit {
        "d" => chrono::Duration::try_days(count),
        "h" => chrono::Duration::try_hours(count),
        "m" => chrono::Duration::try_minutes(count),
        _ => None,
    };
    step.filter(|step| *step > chrono::Duration::zero())
        .ok_or_else(|| format!("{text:?}: a count above none and d, h or m"))
}

/// Each instant of the replay is the list `todos open` prints at that instant, projected by
/// [`frame`]. A store that does not read at an instant fails the replay, as it fails the list.
fn replay(
    read: &Listing,
    only: Option<&str>,
    from: Datetime,
    every: chrono::Duration,
    until: Datetime,
    json: bool,
) -> anyhow::Result<()> {
    let until = instant_of(until);
    let instants = std::iter::successors(Some(instant_of(from)), |at| at.checked_add_signed(every))
        .take_while(|at| *at <= until);
    for at in instants {
        let list = listed_at(read, datetime_of(at)?);
        if let Some(why) = list.failed.first() {
            bail!("{} at {}: {why}", why.chain(), fpl::iso(at));
        }
        let frame = frame(fpl::iso(at), &list, only);
        if json {
            println!("{}", serde_json::to_string(&frame)?);
        } else {
            print_frame(&frame);
        }
    }
    Ok(())
}

/// One instant as text: the groups' values, then each open row by its price.
fn print_frame(frame: &Frame) {
    println!("{}", frame.at);
    for values in &frame.stores {
        let value = |value: &Value| {
            format!(
                "{} {}",
                value.id,
                value.reading.map_or("∅".to_owned(), percent)
            )
        };
        let components: Vec<String> = values.components.iter().map(value).collect();
        match &values.root {
            Ok(root) => println!(
                "  {}: {}; {}",
                values.chain,
                value(root),
                components.join(", ")
            ),
            Err(why) => println!("  {}: {}", values.chain, why.sentence(ToString::to_string)),
        }
    }
    for row in &frame.open {
        println!(
            "{:>7}  {} {}",
            price_word(&row.reading),
            row.chain.as_str(),
            row.id
        );
    }
}

/// How `todos open` prints its rows.
#[derive(Clone, Copy)]
enum Shape {
    Json,
    Grouped,
}

/// Every store the instance reads, chains then followed stores, each with whose it is.
pub(crate) fn kept(instance: &Instance) -> Vec<(ChainName, Kept)> {
    let chains = instance.chains.iter().map(|chain| {
        let kept = match chain.charter {
            Charted::Private => Kept::Private,
            Charted::Public(_) => Kept::Public,
        };
        (chain.policy.name.clone(), kept)
    });
    let followed = instance
        .follows
        .iter()
        .map(|followed| (followed.name.clone(), Kept::Followed));
    chains.chain(followed).collect()
}

fn of_instance(instance: &Instance) -> Listing {
    Listing {
        read: super::plan_read(instance),
        stores: kept(instance),
        follows: instance
            .follows
            .iter()
            .map(|followed| (followed.name.clone(), followed.copy()))
            .collect(),
    }
}

fn open_todos(
    read: &Listing,
    only: Option<&str>,
    at: Datetime,
    shape: Shape,
    objective: Option<&Reference>,
) -> anyhow::Result<()> {
    let set = read.read.set(at);
    let objective = objective_of(&set, &read.stores, objective)?;
    let list = listed_under(&set, read, &objective);
    let failed = list.failed;
    let unresolved: Vec<Unresolved> = list
        .unresolved
        .into_iter()
        .filter(|wait| only.is_none_or(|name| wait.waiter.chain.as_str() == name))
        .collect();
    let rows: Vec<ListRow> = list
        .rows
        .into_iter()
        .filter(|row| only.is_none_or(|name| row.chain.as_str() == name))
        .collect();
    let broken = broken(&failed, only);
    if matches!(shape, Shape::Json) {
        let failed: Vec<_> = broken
            .iter()
            .map(|why| serde_json::json!({ "chain": why.chain(), "why": why.to_string() }))
            .collect();
        let follows: Vec<_> = read
            .follows
            .iter()
            .map(|(chain, copy)| serde_json::json!({ "chain": chain, "copy": copy }))
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "open": todos(&rows).collect::<Vec<_>>(),
                "failed": failed,
                "follows": follows,
                "unresolved": unresolved,
            })
        );
    } else {
        for (chain, copy) in &read.follows {
            eprintln!("{chain}: followed, {}", copied(copy));
        }
        for wait in &unresolved {
            eprintln!("{}", lost(wait));
        }
        match shape {
            Shape::Grouped => {
                match objective {
                    Objective::Own => say_unranked(&list.values, &rows),
                    Objective::Under(_) => {}
                }
                let list = grouped(&rows);
                print_placed(&list.sections, &objective);
                if !list.moves_no_situation.is_empty() {
                    println!("Moves no situation");
                    print_placed(&list.moves_no_situation, &objective);
                }
            }
            Shape::Json => {}
        }
    }
    refuse(&broken, only)
}

/// Says, above the list, each store of `rows` that ranks nothing and why.
fn say_unranked(values: &[Values], rows: &[ListRow]) {
    for store in values {
        let held = || rows.iter().filter(|row| row.chain == store.chain);
        let title = |goal: &TodoId| {
            held()
                .find(|row| row.row.id == goal.as_str())
                .map_or_else(|| goal.to_string(), |row| row.row.body.clone())
        };
        match &store.root {
            Err(why) if held().next().is_some() => {
                println!("{}: {}", store.chain, why.sentence(title));
            }
            Ok(_) | Err(_) => {}
        }
    }
}

/// The stores that did not read and that the list must say. An absent store is a followed one no
/// fetch confirmed, which `follows` reports, unless `--chain` names it. With `--chain`, the others
/// are said on stderr at once.
fn broken<'a>(failed: &'a [NotAMember], only: Option<&str>) -> Vec<&'a NotAMember> {
    let named = |why: &NotAMember| only.is_some_and(|name| why.chain().as_str() == name);
    let broken: Vec<&NotAMember> = failed
        .iter()
        .filter(|why| !matches!(why, NotAMember::Absent(_)) || named(why))
        .collect();
    if only.is_some() {
        for why in broken.iter().filter(|why| !named(why)) {
            eprintln!("not read: {why}");
        }
    }
    broken
}

/// Fails the command after its rows: on the `--chain` store that did not read, and without
/// `--chain` on any store that did not.
fn refuse(broken: &[&NotAMember], only: Option<&str>) -> anyhow::Result<()> {
    match only {
        Some(name) => {
            if let Some(why) = broken.iter().find(|why| why.chain().as_str() == name) {
                bail!("{why}");
            }
        }
        None => {
            if !broken.is_empty() {
                let said: Vec<String> = broken.iter().map(ToString::to_string).collect();
                bail!("not every store read:\n{}", said.join("\n"));
            }
        }
    }
    Ok(())
}

/// One line for each situation of the stores `only` names: its store, its name, its pull and its
/// cover.
fn gaps(read: &Listing, only: Option<&str>, at: Datetime) -> anyhow::Result<()> {
    let set = read.read.set(at);
    let chains: Vec<&ChainName> = read
        .stores
        .iter()
        .map(|(chain, _)| chain)
        .filter(|chain| only.is_none_or(|name| chain.as_str() == name))
        .collect();
    let (rows, failed) = gapped(&set, &chains);
    for row in &rows {
        println!(
            "{} {} {:.2} {:.2}",
            row.chain, row.situation, row.pull, row.cover
        );
    }
    refuse(&broken(&failed, only), only)
}

/// The rows of one part of the list, each indented by how far down it stands.
fn print_placed(placed: &[Placed<'_>], objective: &Objective) {
    for placed in placed {
        let indent = "  ".repeat(placed.depth);
        println!("{indent}{}", line(placed.row, objective));
        if let Composition::Group { rule, .. } = &placed.row.composition {
            println!("{indent}        rule: {rule}");
        }
    }
}

/// A followed store's copy, in words.
fn copied(copy: &Copied) -> String {
    let tree = match &copy.tree {
        Tree::Never => "never fetched".to_owned(),
        Tree::Confirmed { commit, at } => format!("fetched {at} at {commit}"),
        Tree::Unsettled { commit, at } => format!(
            "fetched {at} at {commit}, then a fetch stopped while it changed the copy, which is \
             not read until a fetch confirms it"
        ),
    };
    match &copy.since {
        Since::Nothing => tree,
        Since::Refused { at, why } => format!("{tree}; refused since, {at}: {why}"),
    }
}

/// A wait the list could not follow, in words.
fn lost(wait: &Unresolved) -> String {
    format!(
        "{} waits on {}, which moves nothing: {}",
        wait.waiter,
        wait.reference,
        why(&wait.missing)
    )
}

/// The task `reference` names, in the store this deployment holds it in.
pub(crate) fn resolved(held: &Held, reference: &Reference) -> anyhow::Result<TodoRef> {
    match blocker(Audience::Deployment, reference, held) {
        Wait::On(todo) => Ok(todo),
        Wait::Label => bail!("{reference} takes todo:<chain>/<id> or todo:+<genesis>/<id>"),
        Wait::Missing(missing) => bail!("{reference}: {}", why(&missing)),
    }
}

/// Why a reference moves no task held here, in words.
pub(crate) fn why(missing: &Missing) -> String {
    match missing {
        Missing::Unheld => "no store this deployment holds is the one it names".to_owned(),
        Missing::Ambiguous { geneses } => format!(
            "its genesis prefix starts {} held geneses ({}); write more of it",
            geneses.len(),
            geneses.join(", ")
        ),
        Missing::Replicas { stores } => {
            let names: Vec<&str> = stores.iter().map(ChainName::as_str).collect();
            format!(
                "the stores {} begin with its genesis, and not one alone of them is this \
                 deployment's own chain",
                names.join(", ")
            )
        }
        Missing::Private => {
            "it names a task of a private chain, and words anyone may write move none".to_owned()
        }
    }
}

/// The stores of `stores` that `set` read, as a wait reads them.
pub(crate) fn held(set: &ChainSet<'_>, stores: &[(ChainName, Kept)]) -> Held {
    stores.iter().fold(Held::default(), |held, (name, kept)| {
        match set.held(name).map(|store| home(store.dag)) {
            Ok(Ok(Some(prodrome))) => held.with(name.clone(), prodrome, *kept),
            Ok(Ok(None) | Err(_)) | Err(_) => held,
        }
    })
}

/// What a reading shows in the price column.
pub(crate) fn price_word(reading: &Urgency) -> String {
    match reading {
        Urgency::Priced { price } | Urgency::Raised { price, .. } => gain(*price),
        Urgency::Missed => "missed".to_owned(),
        Urgency::Unpriced | Urgency::Unranked | Urgency::Outside | Urgency::Level { .. } => {
            "—".to_owned()
        }
    }
}

/// One row as plain text, which the briefing and the agent's dedup read. Under an objective, the
/// row also says what its own store's root makes of it.
fn line(row: &ListRow, objective: &Objective) -> String {
    let own = match &row.row.priority {
        Priority::Percent { percent } => percent.clone(),
        Priority::Absent => "∅".to_owned(),
        Priority::OnLoop => "∅ on a loop".to_owned(),
        Priority::Unlinked => "—".to_owned(),
        Priority::TooDeep => "— nests too deep".to_owned(),
    };
    let price = price_word(&row.reading);
    let raised = match &row.reading {
        Urgency::Priced { .. } | Urgency::Missed => String::new(),
        Urgency::Unpriced => match row.composition {
            Composition::Leaf => "  (moves no situation)".to_owned(),
            Composition::Situation | Composition::Group { .. } => String::new(),
        },
        Urgency::Unranked => format!("  (own {own})"),
        Urgency::Raised { by, .. } => format!("  (own {own}; {by} waits on it)"),
        Urgency::Level { level } => {
            format!("  (situation; level {})", level.as_deref().unwrap_or("∅"))
        }
        Urgency::Outside => "  (outside this objective)".to_owned(),
    };
    let own_root = match objective {
        Objective::Own => String::new(),
        Objective::Under(_) => format!("  (own root {})", price_word(&row.own_root)),
    };
    let recalibrated = match &row.calibration {
        Calibration::Steady => String::new(),
        Calibration::Changed { at } => format!("  (recalibrated {at})"),
    };
    let groups = row.row.groups.join(",");
    let mark = if row.row.unconfirmed {
        " (unconfirmed)"
    } else {
        ""
    };
    let name = GlobalTodo {
        genesis: row.name.genesis.shortened(),
        id: row.name.id.clone(),
    };
    format!(
        "{price:>7}  {:<10} {groups:<10} {:<40}{mark} {}{raised}{own_root}{recalibrated}",
        row.chain.as_str(),
        name.to_string(),
        row.row.body
    )
}

/// What the list shows for todo `id` of `chain`: its own price, or the price raised by a todo
/// that waits on it. A todo the list does not hold is closed and shows its own.
pub(crate) fn reading_of(
    set: &suzatary_signatures::chain_set::ChainSet<'_>,
    stores: &[(ChainName, Kept)],
    chain: &ChainName,
    id: &str,
) -> Urgency {
    let stores: Vec<Store<'_>> = stores
        .iter()
        .map(|(name, kept)| Store {
            chain: name,
            kept: *kept,
        })
        .collect();
    listed(set, &stores, &Objective::Own)
        .rows
        .into_iter()
        .find(|row| row.chain == *chain && row.row.id == id)
        .map_or(Urgency::Unpriced, |row| row.reading)
}

/// The counts of the trial of the link reading on the store `only` names.
fn trial(
    read: &Listing,
    only: Option<&str>,
    at: Datetime,
    jitter: Option<&Jitter>,
    against: Option<&Path>,
) -> anyhow::Result<()> {
    let Some(name) = only else {
        bail!("trial reads one store: name it with --chain");
    };
    let chain = ChainName::new(name)?;
    let set = read.read.set(at);
    let held = set.held(&chain)?;
    let entries = set.entries(&chain)?;
    let Some(env) = set.env(&chain)? else {
        bail!("{name} has no environment to read");
    };
    let records = records_of(&held.sides.0);
    let rows = Rows::new(&entries, &records, &env);
    let Some(study) = Study::of(&rows, &held.sides.0, held.untrusted, instant_of(at)) else {
        bail!("{name} has no one root, so nothing is priced under it");
    };
    let trial = study.trial();
    println!("{}", trial.counts());
    if let Some(path) = against {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let reader = Reader::parse(&text, |id| trial.filed.contains_key(id))
            .with_context(|| format!("{} is not a reader's order", path.display()))?;
        println!("{}", trial.against(&reader));
    }
    if let Some(jitter) = jitter {
        let Some(jittered) = study.jittered(jitter) else {
            bail!("no todo is priced by both readings, so no order is drawn");
        };
        println!("{jitter}\n{jittered}");
    }
    Ok(())
}
