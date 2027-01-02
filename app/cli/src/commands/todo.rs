//! `suzatary todo`; `confirm` is human-only like sending, with no MCP twin: an agent that can
//! confirm its own writes has confirmed nothing.

use std::path::Path;
use suzatary_base::refusal::Refusal;
use suzatary_record::record::{Authored, EventKind, Sides, TodoEvent, stored};
use suzatary_signatures::believed::ChainSides as _;

use anyhow::{Context, bail};
use clap::Subcommand;
use prodrome_data::event::{Actor, Hash, TodoId};
use prodrome_data::instant::instant_of;
use prodrome_data::policy::Untrusted;
use prodrome_todo::event::EntryKind;
use prodrome_todo::event::{mk_completed, mk_reopened, mk_tended};
use prodrome_todo::group::{Edge, Referent};
use suzatary_api::authored::{self, Writing};
use suzatary_api::wire::{NewTodo, UpdateTodo};
use suzatary_base::capability::{Clock, Datetime, Entropy, Typeset};
use suzatary_io_local::clock::SystemClock;
use suzatary_record::entries;
use suzatary_record::moves::{Due, MoveEdit};
use suzatary_record::todo;
use suzatary_secretary::secretary::keep::OnClosed;
use suzatary_signatures::believed::Preview;
use suzatary_signatures::signatures::Signers;
use suzatary_store::store::{Prodrome, Signing};
use suzatary_todo::work::{self, Cancel};
use suzatary_todo::{authoring, undo, view};

use super::moves;
use super::store_at::StoreAt;
use crate::instance::{ChainDir, Instance};
use suzatary_base::chains::ChainName;
use suzatary_base::reference::{GenesisPrefix, GlobalTodo, Reference, TodoRef};
use suzatary_base::zone::Moment;
use suzatary_plan::listed::Urgency;
use suzatary_plan::wait::{Audience, Kept};
use suzatary_signatures::chain_set::Read;
use suzatary_store::store::Reads as _;

#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
    /// The chain this act touches; absent is the instance file's first. A todo lives in one
    /// chain and cannot be moved, since the Prodrome does not rewrite.
    #[arg(long, global = true, value_name = "NAME")]
    chain: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum Action {
    /// One todo as the chain holds it: its block, its fields, its authorship, and its name in
    /// every store (`todo:+<genesis>/<id>`).
    Show {
        /// The todo: its id in `--chain`, `todo:<chain>/<id>`, or `todo:+<genesis>/<id>`, which
        /// names it in whichever store held here begins with that genesis.
        id: String,
        #[command(flatten)]
        store: StoreAt,
        #[command(flatten)]
        at: super::at::At,
        /// Print the answer as one JSON object, for a program to read.
        #[arg(long)]
        json: bool,
    },
    /// Keep the upkeep chain's rows true to a reading of conditions, one JSON object on stdin
    /// (`secretary::conditions`): a row for each broken one, none open for one that holds.
    Keep,
    #[command(flatten)]
    Act(Box<Act>),
}

#[derive(Debug, Subcommand)]
pub enum Act {
    /// Confirm a triage-authored todo: re-append its content, trusted.
    ///
    /// HUMAN-ONLY, structurally, exactly like sending — there is no MCP twin
    /// and there must never be one.
    Confirm {
        /// The todo.
        id: String,
        /// Who is confirming; the chain's owner when absent.
        #[arg(long)]
        actor: Option<String>,
        /// What they checked.
        #[arg(long, default_value = "")]
        note: String,
    },
    /// Author a new todo from fields — the same builder the agent's verb uses.
    Add(Adding),
    /// Change fields on a todo that already exists.
    Update {
        /// The todo.
        id: String,
        /// A new reason. REQUIRED whenever the cycle moves.
        #[arg(long, value_parser = non_blank)]
        rationale: Option<String>,
        /// A new cycle, in at most one spelling.
        #[command(flatten)]
        price: PriceFlags,
        /// A new action line, as Typst markup.
        #[arg(long)]
        body: Option<String>,
        /// A new detail, as Typst markup. Empty clears it. Exclusive with
        /// `--detail-append`.
        #[arg(long)]
        detail: Option<String>,
        /// A sentence to add under the existing detail, keeping its markup —
        /// use this, never `--detail`, when the detail already exists.
        #[arg(long)]
        detail_append: Option<String>,
        /// A new blocker, as plain text; a todo in it as `--waiting-on` on `add` names one.
        #[arg(long)]
        waiting_on: Option<String>,
        /// Set the blocker back to nothing.
        #[arg(long, conflicts_with = "waiting_on")]
        clear_waiting_on: bool,
        /// Todos to attach (`+id`) and detach (`-id`) as its members, comma-separated: a
        /// group's members. A todo of another store is `todo:<chain>/<id>` or
        /// `todo:+<genesis>/<id>`, and the group stores the whole genesis of its store, never the
        /// chain's name. A todo another group holds may join this one too, and a member it holds,
        /// named again, takes the new `--offset`. Exclusive with every field above.
        #[arg(
            long,
            value_delimiter = ',',
            allow_hyphen_values = true,
            value_parser = member,
            conflicts_with_all = PATCHING,
        )]
        members: Vec<Member>,
        /// The least the members this adds read to the group, from 0 to 1: with 0.3, a member at 0
        /// reads 0.3 (0 when absent).
        #[arg(long, requires = "members")]
        offset: Option<f64>,
        /// Make its function the mean of its members with this exponent and nothing of its own:
        /// an objective. 0 is the geometric mean; −4 is strict. Exclusive with every field above.
        #[arg(long, allow_hyphen_values = true, value_parser = exponent, conflicts_with_all = PATCHING)]
        mean: Option<f64>,
        /// What this todo does for its goals, comma-separated: `+goal=0.7` states the level of the
        /// goal once the todo is done, `+goal=0.7/0.4` also its level if the todo misses its
        /// deadline, and `-goal` drops the link. Exclusive with every field above.
        #[arg(
            long,
            value_delimiter = ',',
            allow_hyphen_values = true,
            value_parser = suzatary_record::moves::text::move_edit,
            conflicts_with_all = NOT_WITH_MOVES,
        )]
        moves: Vec<MoveEdit>,
        /// The todo's deadline: a day, which ends in the owner's zone, or `none`. Each goal of a
        /// todo with a deadline has a level if the deadline is missed.
        #[arg(long, value_parser = suzatary_record::moves::text::due, conflicts_with_all = NOT_WITH_MOVES)]
        due: Option<Due>,
        /// The todo's own percent, from 0 to 100: its course becomes the constant percent. Refused
        /// for a todo with goals: state the level of a goal once the todo is done, with `--moves`.
        /// Needs `--rationale`; exclusive with every other field.
        #[arg(
            long,
            value_parser = clap::value_parser!(u8).range(0..=100),
            requires = "rationale",
            conflicts_with_all = NOT_WITH_PERCENT,
        )]
        percent: Option<u8>,
        /// Who is authoring; the chain's owner when absent.
        #[arg(long)]
        actor: Option<String>,
    },
    /// Record it completed — TRUSTED, so it binds evaluation at once.
    Done(Lifecycle),
    /// Record it cancelled. A goal that it holds down keeps its level, and rises with `--moot`.
    Cancel(Cancelling),
    /// Record it open again. Absence from the environment IS openness.
    Reopen(Lifecycle),
    /// Record a note, a decision or a rule on a todo, which reaches every todo below it; revise
    /// one of its entries with `--entry`, or retire it with `--entry` and `--retire`.
    Note(Noting),
    /// Record a pass at a recurring todo — TRUSTED, like `done`, and the todo
    /// stays open: a `Recur` in its price restarts from this instant.
    Tend(Lifecycle),
    /// Undo the last event on this todo by appending its inverse (`authoring::undo`).
    Undo(UndoRedo),
    /// Redo the event an undo just undid (`authoring::redo`).
    Redo(UndoRedo),
}

/// The flags of `update` that patch a record's fields, which a change of members or mean does not
/// take with it.
const PATCHING: [&str; 8] = [
    "rationale",
    "body",
    "detail",
    "detail_append",
    "waiting_on",
    "clear_waiting_on",
    "recur_days",
    "periodic_days",
];

/// The flags of `update` that `--percent` does not share a write with.
const NOT_WITH_PERCENT: [&str; 11] = [
    "body",
    "detail",
    "detail_append",
    "waiting_on",
    "clear_waiting_on",
    "recur_days",
    "periodic_days",
    "members",
    "mean",
    "moves",
    "due",
];

/// What `--moves` and `--due` do not combine with: the other writes of `update`.
const NOT_WITH_MOVES: [&str; 10] = [
    "rationale",
    "body",
    "detail",
    "detail_append",
    "waiting_on",
    "clear_waiting_on",
    "recur_days",
    "periodic_days",
    "members",
    "mean",
];

/// A todo of `--members` as written: a bare id of the group's own store, `todo:<chain>/<id>`, or
/// `todo:+<genesis>/<id>`.
#[derive(Debug, Clone)]
pub enum Spelled {
    Bare(TodoId),
    Chain(TodoRef),
    Genesis(GlobalTodo),
}

/// One todo of `--members`.
#[derive(Debug, Clone)]
pub enum Member {
    Attach(Spelled),
    Detach(Spelled),
}

fn member(text: &str) -> Result<Member, String> {
    let said = |e: &dyn std::fmt::Display| format!("{text:?}: {e}");
    match (text.strip_prefix('+'), text.strip_prefix('-')) {
        (Some(spelled), None) => spelled_as(spelled)
            .map(Member::Attach)
            .map_err(|e| said(&e)),
        (None, Some(spelled)) => spelled_as(spelled)
            .map(Member::Detach)
            .map_err(|e| said(&e)),
        (None, None) | (Some(_), Some(_)) => Err(format!(
            "{text:?}: write +<todo> to attach or -<todo> to detach, a todo being an id, \
             todo:<chain>/<id> or todo:+<genesis>/<id>"
        )),
    }
}

fn spelled_as(text: &str) -> Result<Spelled, String> {
    if !text.contains(':') {
        return TodoId::new(text)
            .map(Spelled::Bare)
            .map_err(|e| e.to_string());
    }
    match text.parse::<Reference>().map_err(|e| e.to_string())? {
        Reference::Todo(local) => Ok(Spelled::Chain(local)),
        Reference::Global(global) => Ok(Spelled::Genesis(global)),
        read @ (Reference::Mail { .. }
        | Reference::Thread { .. }
        | Reference::Briefing { .. }
        | Reference::Proposal(_)
        | Reference::Batch { .. }
        | Reference::Target(_)) => Err(format!("{read} is not a todo")),
    }
}

/// The stores this deployment holds, which a member of another store is named against.
struct Holding<'a> {
    set: suzatary_signatures::chain_set::ChainSet<'a>,
    held: suzatary_plan::wait::Held,
    own: &'a ChainName,
}

impl Holding<'_> {
    /// What `spelled` names, as a group stores it: a todo of the group's own store is a bare
    /// reference however it is spelled, and a todo of another is `RefIn` of the whole genesis of
    /// its store. A chain's name or a genesis prefix is read here and stored nowhere.
    fn referent(&self, spelled: &Spelled) -> anyhow::Result<Referent> {
        let reference = match spelled {
            Spelled::Bare(id) => return Ok(Referent::Here(id.clone())),
            Spelled::Chain(local) => Reference::Todo(local.clone()),
            Spelled::Genesis(global) => Reference::Global(global.clone()),
        };
        let todo = super::todos::resolved(&self.held, &reference)?;
        if todo.chain == *self.own {
            return Ok(Referent::Here(todo.id));
        }
        let Some(genesis) = self.set.home(&todo.chain)? else {
            bail!(
                "{reference}: the store {} holds nothing yet, so it has no genesis to name",
                todo.chain
            );
        };
        Ok(Referent::In {
            store: TodoId::new(genesis.to_hex())?,
            todo: todo.id,
        })
    }
}

/// An exponent the kernel's `Mean` admits.
fn exponent(text: &str) -> Result<f64, String> {
    let p: f64 = text.parse().map_err(|e| format!("{text:?}: {e}"))?;
    prodrome_term::fpl::mk_flat(1.0)
        .and_then(|term| {
            prodrome_term::fpl::mk_mean(vec![prodrome_term::term::Member { weight: 1.0, term }], p)
        })
        .map(|_| p)
        .map_err(|refused| refused.0)
}

/// A rationale is the only record of why a number is what it is, so a blank one is refused where
/// the flag is read.
fn non_blank(text: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        Err("a rationale says why, in a sentence, and cannot be blank".to_owned())
    } else {
        Ok(text.to_owned())
    }
}

#[derive(Debug, clap::Args)]
pub struct PriceFlags {
    /// A chore done again and again: after every pass (`todo tend`) the
    /// fulfillment runs from `--from` to `--to` over this many days, then
    /// holds. Until the first pass the todo keeps the price it had.
    #[arg(long, value_name = "DAYS", group = "cycle", requires = "Ends")]
    recur_days: Option<u32>,
    /// A cycle on the calendar: from now on, every this many days the
    /// fulfillment starts again at `--from` and runs to `--to`, whatever
    /// is done.
    #[arg(long, value_name = "DAYS", group = "cycle", requires = "Ends")]
    periodic_days: Option<u32>,
    #[command(flatten)]
    ends: Option<Ends>,
}

/// A cycle's two ends, which clap admits together or not at all, and only with a cycle's days.
#[derive(Debug, Clone, Copy, clap::Args)]
#[group(requires = "cycle")]
pub struct Ends {
    /// Where a cycle starts, as a whole percentage.
    #[arg(long, value_name = "PERCENT", required = false, requires = "to")]
    from: u32,
    /// Where a cycle ends and stays, as a whole percentage.
    #[arg(long, value_name = "PERCENT", required = false, requires = "from")]
    to: u32,
}

impl PriceFlags {
    /// The cycle the flags name; clap admits at most one, and only with its ends.
    fn price(self) -> Option<todo::Price> {
        let cycle = |days: u32| {
            self.ends.map(|Ends { from, to }| todo::Cycle {
                days,
                from_percent: from,
                to_percent: to,
            })
        };
        let recur = self.recur_days.and_then(cycle).map(todo::Price::Recur);
        recur.or_else(|| {
            self.periodic_days
                .and_then(cycle)
                .map(todo::Price::Periodic)
        })
    }
}

/// What `undo` and `redo` take; the note is computed from what is undone or redone.
#[derive(Debug, clap::Args)]
pub struct UndoRedo {
    /// The todo. It must be an id the chain already mentions.
    id: String,
    /// Who is undoing or redoing, a trusted actor; the chain's owner when absent.
    #[arg(long)]
    actor: Option<String>,
}

/// What `add` takes: the new todo, and what it does for its goals.
#[derive(Debug, clap::Args)]
pub struct Adding {
    /// The id, 3-64 lowercase letters and digits starting with a letter.
    id: String,
    /// The action line, as Typst markup, checked in the closed world before it is stored.
    #[arg(long)]
    body: String,
    /// Why that cycle, in one sentence. A todo with no cycle has no number to explain.
    #[arg(long, value_parser = non_blank)]
    rationale: Option<String>,
    /// `todo`.
    #[arg(long, default_value = "todo")]
    kind: String,
    /// A cycle it restarts on, in at most one spelling. A todo with none moves situations
    /// (`--moves`) and has no term of its own.
    #[command(flatten)]
    price: PriceFlags,
    /// What it does for its goals, as `update --moves` takes it.
    #[arg(
        long,
        value_delimiter = ',',
        allow_hyphen_values = true,
        value_parser = suzatary_record::moves::text::move_edit,
    )]
    moves: Vec<MoveEdit>,
    /// Its deadline, as `update --due` takes it.
    #[arg(long, value_parser = suzatary_record::moves::text::due)]
    due: Option<Due>,
    /// The optional second paragraph, as Typst markup.
    #[arg(long, default_value = "")]
    detail: String,
    /// What it is blocked on — only when there is nothing we can do. A todo it waits on is
    /// `todo:<chain>/<id>`, or `todo:+<genesis>/<id>`, the one form a public chain takes.
    #[arg(long, default_value = "")]
    waiting_on: String,
    /// Who is authoring; the chain's owner when absent.
    #[arg(long)]
    actor: Option<String>,
}

/// What `note` takes: the words of an entry under the word of its kind, or the retirement of one.
#[derive(Debug, clap::Args)]
pub struct Noting {
    /// The todo that holds the entry, usually a group.
    id: String,
    /// A fact that a reader of the todo needs, as Typst markup.
    #[arg(long, value_name = "WORDS", conflicts_with_all = ["decision", "rule", "retire"])]
    note: Option<String>,
    /// A choice that the group made, with its reason, as Typst markup.
    #[arg(long, value_name = "WORDS", conflicts_with_all = ["rule", "retire"])]
    decision: Option<String>,
    /// A constraint that every todo below follows, as Typst markup.
    #[arg(long, value_name = "WORDS", conflicts_with = "retire")]
    rule: Option<String>,
    /// The name of an entry in force of the todo, which the words replace; a new entry when
    /// absent.
    #[arg(long, value_parser = entry_name)]
    entry: Option<Hash>,
    /// Retire the entry, so that it reaches no todo.
    #[arg(long, requires = "entry")]
    retire: bool,
    /// Who is writing; the chain's owner when absent.
    #[arg(long)]
    actor: Option<String>,
}

fn entry_name(text: &str) -> Result<Hash, String> {
    Hash::new(text).map_err(|failed| format!("{text:?}: {failed}"))
}

impl Noting {
    /// What the flags ask for: the clap rules leave exactly one way to read them.
    fn asked(
        &self,
        entropy: &dyn Entropy,
        typeset: &dyn Typeset,
    ) -> anyhow::Result<entries::Noting> {
        let spoken = [
            (EntryKind::Note, &self.note),
            (EntryKind::Decision, &self.decision),
            (EntryKind::Rule, &self.rule),
        ]
        .into_iter()
        .find_map(|(kind, words)| Some((kind, words.clone()?)));
        let admitted = |words: String| {
            authoring::admitted("words", &words, typeset).map_err(crate::commands::sentence)
        };
        match (spoken, self.entry, self.retire) {
            (Some((kind, words)), None, false) => Ok(entries::Noting::Record {
                id: entries::drawn(entropy).map_err(anyhow::Error::msg)?,
                kind,
                words: admitted(words)?,
            }),
            (Some((kind, words)), Some(id), false) => Ok(entries::Noting::Revise {
                id,
                kind,
                words: admitted(words)?,
            }),
            (None, Some(id), true) => Ok(entries::Noting::Retire { id }),
            _ => bail!("give --note, --decision or --rule, or --entry with --retire"),
        }
    }
}

#[derive(Debug, clap::Args)]
pub struct Cancelling {
    #[command(flatten)]
    event: Lifecycle,
    /// Nobody needs it any more, so each goal that it holds down rises as if it were done.
    #[arg(long)]
    moot: bool,
}

#[derive(Debug, clap::Args)]
pub struct Lifecycle {
    /// The todo. It must be an id the chain already mentions.
    id: String,
    /// A why, recorded on the event.
    #[arg(long, default_value = "")]
    note: String,
    /// Who is recording, a trusted actor; the chain's owner when absent.
    #[arg(long)]
    actor: Option<String>,
}

pub fn run(path: &Path, args: Args) -> anyhow::Result<()> {
    match args.action {
        Action::Keep => {
            let reading = serde_json::from_reader(std::io::stdin().lock())
                .context("reading the reading on stdin")?;
            super::secretary::keep(&Instance::open(path)?, &reading, OnClosed::Reopens)
        }
        Action::Show {
            id,
            store,
            at,
            json,
        } => {
            let form = if json { Form::Json } else { Form::Text };
            let at = at.or_now();
            match shown_as(&id, args.chain.as_deref())? {
                Named::Here(chain, id) => {
                    let (_, name) = store.todos(path, chain.as_deref())?;
                    let super::store_at::Every { read, stores, zone } = store.every(path)?;
                    show(&read, &stores, &name, Moment { at, zone }, &id, form)
                }
                Named::Global(global) => {
                    let super::store_at::Every { read, stores, zone } = store.every(path)?;
                    let (name, id) = in_genesis(&read, &stores, &global, at)?;
                    show(&read, &stores, &name, Moment { at, zone }, &id, form)
                }
            }
        }
        Action::Act(act) => act_on(path, args.chain.as_deref(), *act),
    }
}

fn act_on(path: &Path, chain: Option<&str>, act: Act) -> anyhow::Result<()> {
    let instance = &Instance::open(path)?;
    let chain = instance.chain(chain)?;
    let keys = &instance.signers();
    let who = |actor: Option<String>| named(chain, actor.as_deref());
    match act {
        Act::Confirm { id, actor, note } => confirm(chain, keys, &id, &who(actor)?, &note),
        Act::Add(new) => add(instance, chain, keys, new),
        Act::Update {
            id,
            members,
            offset,
            mean,
            actor,
            ..
        } if mean.is_some() || !members.is_empty() => {
            let mean = mean.map_or(todo::Patch::Keep, todo::Patch::Set);
            let edits = edits(instance, chain, &members, offset)?;
            recomposed(chain, keys, &id, &who(actor)?, &edits, &mean)
        }
        Act::Update {
            id,
            rationale: Some(why),
            percent: Some(percent),
            actor,
            ..
        } => moves::percent(instance, chain, actor.as_deref(), &id, percent, &why),
        Act::Update {
            id,
            moves,
            due,
            actor,
            ..
        } if !moves.is_empty() || due.is_some() => {
            moves::moved(instance, chain, keys, &who(actor)?, id, moves, due)
        }
        Act::Update {
            id,
            rationale,
            price,
            body,
            detail,
            detail_append,
            waiting_on,
            clear_waiting_on,
            members: _,
            offset: _,
            mean: _,
            moves: _,
            due: _,
            percent: _,
            actor,
        } => update(
            instance,
            chain,
            keys,
            &id,
            &who(actor)?,
            // No checklist or deferral: those want a ticked line or a date picker, which are the
            // app's edit form.
            &todo::TodoPatch {
                rationale: rationale.into(),
                price: price.price().into(),
                body: body.into(),
                detail: detail.into(),
                detail_append: detail_append.into(),
                waiting_on: waiting_on.into(),
                clear_waiting_on,
                ..todo::TodoPatch::default()
            },
        ),
        Act::Note(noting) => noted(chain, keys, &noting),
        Act::Done(event) => single(chain, keys, "done", one(mk_completed), &event),
        Act::Cancel(Cancelling { event, moot }) => {
            let how = if moot {
                Cancel::NoFault
            } else {
                Cancel::Nobody
            };
            let untrusted = &chain.policy.untrusted;
            let build = |sides: &Sides, id: &str, now, actor: &str, note: &str| {
                work::cancel(sides, id, how, now, actor, untrusted, note)
            };
            single(chain, keys, "cancel", build, &event)
        }
        Act::Reopen(event) => single(chain, keys, "reopen", one(mk_reopened), &event),
        Act::Tend(event) => single(chain, keys, "tend", one(mk_tended), &event),
        Act::Undo(UndoRedo { id, actor }) => undo_redo(chain, keys, Turn::Undo, &id, &who(actor)?),
        Act::Redo(UndoRedo { id, actor }) => undo_redo(chain, keys, Turn::Redo, &id, &who(actor)?),
    }
}

fn confirm(
    chain: &ChainDir,
    keys: &Signers,
    id: &str,
    actor: &str,
    note: &str,
) -> anyhow::Result<()> {
    under_lock(chain, keys, actor, |store, now| {
        let sides = store.sides().context("reading the chain")?;
        TodoId::new(id).map_err(|e| anyhow::anyhow!("{id:?} is not a todo id: {e}"))?;
        let Some(before) = suzatary_todo::todos::current(&sides.0, now, id) else {
            bail!("unknown todo id {id:?} — the chain holds no content for it");
        };
        let from = before.header.actor.as_str().to_owned();
        let confirmed =
            authoring::confirm_todo(&sides, id, now, actor, &chain.policy.untrusted, note)
                .map_err(crate::commands::sentence)?;
        let digest = append_all(store, confirmed)?;
        println!(
            "{}",
            serde_json::json!({
                "tip": digest.to_hex(),
                "todo": id,
                "confirmed_from": from,
                "actor": actor,
            })
        );
        Ok(())
    })
}

/// The name `actor` (the chain's owner when absent) writes under on `chain`: on a public store its
/// public name, and refused where it has none (`ChainPolicy::named`).
pub(crate) fn named(chain: &ChainDir, actor: Option<&str>) -> anyhow::Result<String> {
    let actor =
        Actor::new(actor.unwrap_or(chain.owner.as_str())).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(chain.policy.named(&actor)?.as_str().to_owned())
}

/// The store `actor` writes through, after the roster check, signed by that actor's key: an
/// untrusted actor's write is the agent key's, never the box's.
pub(crate) fn writer(
    chain: &ChainDir,
    signers: &Signers,
    actor: &str,
) -> anyhow::Result<
    Signing<suzatary_io_chains::objects::Objects<suzatary_record::record::ChainEvent>>,
> {
    on_the_roster(chain, actor)?;
    let actor = Actor::new(actor).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(Instance::writer_of(
        chain,
        signers,
        &actor,
        crate::commands::door::Opened::AtTerminal,
    ))
}

/// Refuses an actor this chain does not know: a typo, not a new identity.
fn on_the_roster(chain: &ChainDir, actor: &str) -> anyhow::Result<()> {
    if chain
        .policy
        .roster
        .iter()
        .any(|known| known.as_str() == actor)
    {
        return Ok(());
    }
    let roster: Vec<&str> = chain.policy.roster.iter().map(Actor::as_str).collect();
    bail!("actor must be one of {roster:?}, got {actor:?}")
}

/// What this deployment and chain judge a write against: the same `Writing` the tab's worker has.
pub(crate) fn writing<'a>(instance: &Instance, chain: &'a ChainDir) -> Writing<'a> {
    Writing {
        chain: chain.policy.name.as_str(),
        untrusted: &chain.policy.untrusted,
        zone: instance.persona.zone,
    }
}

/// Add the todo `new` names, with what it does for its goals, under the chain's write lock.
fn add(instance: &Instance, chain: &ChainDir, keys: &Signers, new: Adding) -> anyhow::Result<()> {
    let actor = named(chain, new.actor.as_deref())?;
    let request = NewTodo {
        fields: todo::TodoFields {
            body: new.body,
            rationale: new.rationale.unwrap_or_default(),
            kind: new.kind,
            category: String::new(),
            price: new.price.price(),
            detail: new.detail,
            waiting_on: new.waiting_on,
        },
        id: Some(new.id.clone()),
        parent: None,
    };
    let lines = rendered(chain, keys, &actor, |preview, now| {
        let written = authored::add(
            preview.sides(),
            &request,
            now,
            &actor,
            writing(instance, chain),
            &suzatary_io_typeset::typeset::Closed::this_binary(),
        )
        .map_err(crate::commands::sentence)?;
        let mut events = written.into_events();
        if !new.moves.is_empty() || new.due.is_some() {
            let mut with_it = preview.clone();
            for event in &events {
                with_it.ahead(event.clone())?;
            }
            let moving = moves::moving(new.id, new.moves, new.due);
            let moved = authored::revise_moves(
                with_it.sides(),
                &moving,
                now,
                &actor,
                writing(instance, chain),
            )
            .map_err(crate::commands::sentence)?;
            events.extend(moved.into_events());
        }
        Ok(events)
    })?;
    printed(lines);
    Ok(())
}

fn update(
    instance: &Instance,
    chain: &ChainDir,
    keys: &Signers,
    id: &str,
    actor: &str,
    edit: &todo::TodoPatch,
) -> anyhow::Result<()> {
    let request = UpdateTodo {
        todo: id.to_owned(),
        patch: edit.clone(),
        note: String::new(),
    };
    written_by(chain, keys, actor, |sides, now| {
        authored::update(
            sides,
            &request,
            now,
            actor,
            writing(instance, chain),
            &suzatary_io_typeset::typeset::Closed::this_binary(),
        )
    })
}

/// One write under the chain's write lock: `spell` reads the chain as it stands and says what to
/// append, and the events are rendered against it and then appended.
pub(crate) fn written_by(
    chain: &ChainDir,
    keys: &Signers,
    actor: &str,
    spell: impl FnOnce(
        &suzatary_record::record::Sides,
        Datetime,
    ) -> Result<authored::Written, suzatary_base::refusal::Refusal>,
) -> anyhow::Result<()> {
    printed(written_silently(chain, keys, actor, spell)?);
    Ok(())
}

/// [`written_by`] that hands back the lines it would print.
pub(crate) fn written_silently(
    chain: &ChainDir,
    keys: &Signers,
    actor: &str,
    spell: impl FnOnce(
        &suzatary_record::record::Sides,
        Datetime,
    ) -> Result<authored::Written, suzatary_base::refusal::Refusal>,
) -> anyhow::Result<Vec<serde_json::Value>> {
    rendered(chain, keys, actor, |preview, now| {
        let written = spell(preview.sides(), now).map_err(crate::commands::sentence)?;
        Ok(written.into_events())
    })
}

/// The events `spell` makes of the chain as it stands, rendered against it and then appended, all
/// under the chain's write lock.
fn rendered(
    chain: &ChainDir,
    keys: &Signers,
    actor: &str,
    spell: impl FnOnce(&Preview, Datetime) -> anyhow::Result<Vec<suzatary_record::record::TodoEvent>>,
) -> anyhow::Result<Vec<serde_json::Value>> {
    under_lock(chain, keys, actor, |store, now| {
        let mut preview = Preview::of(store.objects().context("reading the chain")?)
            .context("reading the chain")?;
        let events = spell(&preview, now)?;
        appended(store, &chain.policy.untrusted, &mut preview, events, now)
    })
}

/// `write` over the store `actor` writes through, at one instant and under the chain's write lock,
/// so nothing it reads there changes before it appends.
fn under_lock<T>(
    chain: &ChainDir,
    keys: &Signers,
    actor: &str,
    write: impl FnOnce(
        &Signing<suzatary_io_chains::objects::Objects<suzatary_record::record::ChainEvent>>,
        Datetime,
    ) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let store = writer(chain, keys, actor)?;
    let now = SystemClock.now();
    let _held = store.locked().context("taking the chain's write lock")?;
    write(&store, now)
}

/// What `--members` attach and detach, named against the stores this deployment holds.
fn edits(
    instance: &Instance,
    chain: &ChainDir,
    members: &[Member],
    offset: Option<f64>,
) -> anyhow::Result<(Vec<Edge>, Vec<Referent>)> {
    let read = super::plan_read(instance);
    let set = read.set(SystemClock.now());
    let holding = Holding {
        held: super::todos::held(&set, &super::todos::kept(instance)),
        set,
        own: &chain.policy.name,
    };
    let (mut add, mut remove) = (Vec::new(), Vec::new());
    for member in members {
        match member {
            Member::Attach(spelled) => add.push(Edge {
                member: holding.referent(spelled)?,
                weight: 1.0,
                offset: offset.unwrap_or(0.0),
            }),
            Member::Detach(spelled) => remove.push(holding.referent(spelled)?),
        }
    }
    Ok((add, remove))
}

/// One revision of `id`'s members and mean (`members::recompose`), under the write lock.
fn recomposed(
    chain: &ChainDir,
    keys: &Signers,
    id: &str,
    actor: &str,
    (add, remove): &(Vec<Edge>, Vec<Referent>),
    mean: &todo::Patch<f64>,
) -> anyhow::Result<()> {
    let lines = rendered(chain, keys, actor, |preview, now| {
        let believed = suzatary_signatures::believed::Believed::of(
            preview.sides(),
            now,
            &chain.policy.untrusted,
        )?;
        suzatary_todo::held::Held::of(&believed, id)
            .and_then(|parent| {
                let stores = believed.stores();
                suzatary_todo::members::recompose(&parent, add, remove, mean, &stores, now, actor)
            })
            .and_then(|event| work::stated(preview.sides(), event, &chain.policy.untrusted))
            .map_err(crate::commands::sentence)
    })?;
    printed(lines);
    Ok(())
}

/// Render against the chain as it would be, then append: a block that does not render is not
/// written.
pub(crate) fn appended(
    store: &impl Prodrome<suzatary_record::record::ChainEvent>,
    untrusted: &Untrusted,
    preview: &mut Preview,
    written: Vec<suzatary_record::record::TodoEvent>,
    now: Datetime,
) -> anyhow::Result<Vec<serde_json::Value>> {
    for event in &written {
        preview.ahead(event.clone())?;
    }
    let mut blocks = Vec::with_capacity(written.len());
    for event in &written {
        let block = match &event.kind {
            EventKind::Authored(payload) => {
                let record = Authored {
                    header: event.header.clone(),
                    payload: (**payload).clone(),
                };
                let block =
                    suzatary_todo::todos::render_current(preview.sides(), now, untrusted, &record)
                        .map_err(crate::commands::sentence)?;
                Some(block)
            }
            // A cost and a price are no record, so they have no block to show.
            EventKind::CostRevised(_) | EventKind::GoalRead(_) | EventKind::SpecRevised { .. } => {
                None
            }
            EventKind::Created { .. }
            | EventKind::Completed { .. }
            | EventKind::Cancelled { .. }
            | EventKind::Reopened { .. }
            | EventKind::Tended { .. }
            | EventKind::EntryRevised(_) => bail!("authoring answers a record, a cost or a price"),
        };
        blocks.push((
            event.header.todo.as_str().to_owned(),
            event.header.actor.as_str().to_owned(),
            block,
        ));
    }
    let mut lines = Vec::with_capacity(blocks.len());
    for ((todo, actor, block), event) in blocks.into_iter().zip(written) {
        let digest = store.append(stored(event)).context("appending")?;
        lines.push(serde_json::json!({
            "tip": digest.to_hex(),
            "todo": todo,
            "actor": actor,
            "block": block,
        }));
    }
    Ok(lines)
}

/// One line a written event.
fn printed(lines: Vec<serde_json::Value>) {
    for line in lines {
        println!("{line}");
    }
}

fn show(
    read: &Read,
    stores: &[(ChainName, Kept)],
    name: &ChainName,
    now: Moment,
    id: &str,
    form: Form,
) -> anyhow::Result<()> {
    let at = now.at;
    let set = read.set(at);
    let (held, entries, at_row) = held_entry(&set, name, id)?;
    let entry = &entries[at_row];
    let by_hash = held
        .dag
        .objects()
        .iter()
        .map(|(name, envelope)| (*name, envelope))
        .collect();
    let levels = set.levels(name, &entries)?;
    let titled = suzatary_todo::view::titled(&entries, &by_hash);
    let Some(shown) =
        suzatary_todo::shown::shown(entry, &levels, &by_hash, held.untrusted, &titled)
            .map_err(crate::commands::sentence)?
    else {
        return Err(suzatary_base::refusal::Refusal::no_todo(id).into());
    };
    let prodrome = entry
        .genesis
        .or(levels.home)
        .context("a store that holds a todo holds its prodrome")?;
    let reading = super::todos::reading_of(&set, stores, name, id, now.zone);
    let world = prodrome_reading::view::read_with(
        &held.sides.0,
        &held.sides.1,
        at,
        held.untrusted,
        &prodrome_fpl::fpl::Stores::new(),
    )?;
    let printed = Printed {
        name: GlobalTodo {
            genesis: GenesisPrefix::whole(&prodrome),
            id: entry.key.clone(),
        }
        .to_string(),
        reading,
        parts: suzatary_todo::view::parts(entry, &by_hash, held.untrusted, instant_of(at), &titled),
        calibrated: suzatary_todo::view::calibrated(
            id,
            &entries,
            &by_hash,
            held.untrusted,
            &titled,
        ),
        moves: suzatary_record::moves::shown_of(&world.entries, &entry.key, now, &world.set)?,
        context: suzatary_record::context::of(held.sides, held.untrusted, &entry.key, at),
        shown,
    };
    match form {
        Form::Json => println!("{}", serde_json::to_string(&printed)?),
        Form::Text => print!("{}", printed.text()),
    }
    Ok(())
}

/// How `todo show` prints its answer.
#[derive(Clone, Copy)]
enum Form {
    Json,
    Text,
}

impl Printed<suzatary_todo::shown::Shown> {
    /// The todo as a person reads it: its name and state, then each candidate's body, detail,
    /// what it waits on and the moves in words.
    fn text(&self) -> String {
        use std::fmt::Write as _;
        let shown = &self.shown;
        let mut out = format!(
            "{}  {}{}\n",
            self.name,
            shown.state,
            super::todos::missed(&self.reading)
        );
        let conflict = shown.candidates.len() > 1;
        for candidate in &shown.candidates {
            if conflict {
                let _ = writeln!(out, "\n-- candidate {}", candidate.object);
            }
            let _ = writeln!(out, "\n{}", candidate.body);
            if !candidate.detail.is_empty() {
                let _ = writeln!(out, "\n{}", candidate.detail);
            }
            if let Some(waits) = &candidate.waiting_on {
                let _ = writeln!(out, "\nwaits on: {waits}");
            }
        }
        for (at, moves) in self.moves.iter().enumerate() {
            let _ = writeln!(
                out,
                "\nmoves{}:",
                if self.moves.len() > 1 {
                    format!(" (candidate {})", at + 1)
                } else {
                    String::new()
                }
            );
            for line in moves.lines() {
                let _ = writeln!(out, "  {line}");
            }
        }
        out
    }
}

/// `todo show`'s answer: the todo's name in every store beside what the chain holds of it.
#[derive(serde::Serialize)]
struct Printed<T> {
    name: String,
    /// The price the list orders it by, or the raised one and the todo that raised it.
    reading: Urgency,
    /// What the group is made of, the part that counts most first; empty where the todo is no
    /// group.
    parts: Vec<suzatary_todo::rule::GroupPart>,
    /// What the groups that hold it changed in calibration, oldest first.
    calibrated: Vec<suzatary_todo::wire::todo::Calibrated>,
    /// What it does for its goals: one reading for the effects in force, several for a conflict;
    /// none where it moves nothing.
    moves: Vec<suzatary_record::wire::Work>,
    /// The entries in force of the todo and of each group above it, nearest first.
    context: Vec<suzatary_record::context::Reaching>,
    #[serde(flatten)]
    shown: T,
}

enum Named {
    /// An id in a chain of this deployment, `--chain`'s or a local reference's.
    Here(Option<String>, String),
    Global(GlobalTodo),
}

fn shown_as(id: &str, chain: Option<&str>) -> anyhow::Result<Named> {
    if !id.contains(':') {
        return Ok(Named::Here(chain.map(str::to_owned), id.to_owned()));
    }
    match id.parse::<Reference>()? {
        Reference::Todo(local) => match chain {
            Some(named) if named != local.chain.as_str() => {
                bail!(
                    "{local} names the chain {}, and --chain names {named}",
                    local.chain
                )
            }
            _ => Ok(Named::Here(
                Some(local.chain.to_string()),
                local.id.as_str().to_owned(),
            )),
        },
        Reference::Global(global) => Ok(Named::Global(global)),
        other => bail!("{other} is not a todo"),
    }
}

/// A lifecycle event's `(todo, at, actor, note)` constructor.
type Build =
    fn(
        &str,
        prodrome_data::literal::Datetime,
        &str,
        &str,
    ) -> Result<suzatary_record::record::TodoEvent, prodrome_data::literal::ProdromeError>;

/// The one event that `build` makes, as the events of an act.
fn one(
    build: Build,
) -> impl FnOnce(&Sides, &str, Datetime, &str, &str) -> Result<Vec<TodoEvent>, Refusal> {
    move |_, id, now, actor, note| {
        build(id, now, actor, note)
            .map(|event| vec![event])
            .map_err(|failed| Refusal::bad_request(failed.to_string()))
    }
}

/// Appends the events of one act in their order, and answers the name of the last.
fn append_all(
    store: &impl Prodrome<suzatary_record::record::ChainEvent>,
    events: Vec<TodoEvent>,
) -> anyhow::Result<Hash> {
    let mut last = None;
    for event in events {
        last = Some(store.append(stored(event)).context("appending")?);
    }
    last.context("the act wrote no event")
}

/// A trusted lifecycle act, binding at once; an id no event mentions is refused as a typo.
fn single(
    chain: &ChainDir,
    keys: &Signers,
    kind: &str,
    build: impl FnOnce(&Sides, &str, Datetime, &str, &str) -> Result<Vec<TodoEvent>, Refusal>,
    event: &Lifecycle,
) -> anyhow::Result<()> {
    let Lifecycle { id, actor, note } = event;
    let actor = &named(chain, actor.as_deref())?;
    under_lock(chain, keys, actor, |store, now| {
        let sides = store.sides().context("reading the chain")?;
        let nodes = &sides.0;
        if !view::events_of(nodes)
            .iter()
            .any(|e| e.header.todo.as_str() == id)
        {
            bail!("unknown todo id {id:?} — no event in the chain mentions it");
        }
        let events = build(&sides, id, now, actor, note).map_err(crate::commands::sentence)?;
        let digest = append_all(store, events)?;
        let after = store.sides().context("re-reading the chain")?;
        let todo = TodoId::new(id).map_err(|e| anyhow::anyhow!("{e}"))?;
        let state = suzatary_signatures::believed::spelled(
            &suzatary_signatures::believed::Believed::of(&after, now, &chain.policy.untrusted)
                .context("folding the chain")?
                .outcome(&todo),
        );
        println!(
            "{}",
            serde_json::json!({
                "tip": digest.to_hex(),
                "todo": id,
                "action": kind,
                "actor": actor,
                "state": state,
            })
        );
        Ok(())
    })
}

/// One revision of an entry of `noting.id`, under the write lock.
fn noted(chain: &ChainDir, keys: &Signers, noting: &Noting) -> anyhow::Result<()> {
    let actor = &named(chain, noting.actor.as_deref())?;
    under_lock(chain, keys, actor, |store, now| {
        let sides = store.sides().context("reading the chain")?;
        let asked = noting.asked(
            &suzatary_io_local::texts::SystemEntropy,
            &suzatary_io_typeset::typeset::Closed::this_binary(),
        )?;
        let entry = asked.entry().to_hex();
        let revised = entries::revision(
            &sides,
            &chain.policy.untrusted,
            &noting.id,
            &asked,
            now,
            actor,
        )
        .map_err(crate::commands::sentence)?;
        let digest = store.append(stored(revised)).context("appending")?;
        println!(
            "{}",
            serde_json::json!({
                "tip": digest.to_hex(),
                "todo": noting.id,
                "entry": entry,
                "actor": actor,
            })
        );
        Ok(())
    })
}

#[derive(Debug, Clone, Copy)]
enum Turn {
    Undo,
    Redo,
}

impl Turn {
    fn as_str(self) -> &'static str {
        match self {
            Turn::Undo => "undo",
            Turn::Redo => "redo",
        }
    }
}

fn undo_redo(
    chain: &ChainDir,
    keys: &Signers,
    turn: Turn,
    id: &str,
    actor: &str,
) -> anyhow::Result<()> {
    under_lock(chain, keys, actor, |store, now| {
        let sides = store.sides().context("reading the chain")?;
        let nodes = &sides.0;
        let stream = view::stream_of(nodes, id);
        if stream.is_empty() {
            bail!("unknown todo id {id:?} — no event in the chain mentions it");
        }
        let reversed = stream.last().map(|(hash, _)| hash.to_hex());
        let events = match turn {
            Turn::Undo => undo::undo(&sides, id, now, actor, &chain.policy.untrusted),
            Turn::Redo => undo::redo(&sides, id, now, actor, &chain.policy.untrusted),
        }
        .map_err(crate::commands::sentence)?;
        let appended: Vec<&str> = events.iter().map(TodoEvent::kind_name).collect();
        let appended = appended.join(" ");
        let digest = append_all(store, events)?;
        println!(
            "{}",
            serde_json::json!({
                "tip": digest.to_hex(),
                "todo": id,
                "action": turn.as_str(),
                "actor": actor,
                "appended": appended,
                "reversed": reversed,
            })
        );
        Ok(())
    })
}

/// The chain and the id of the todo that `global` names, in whichever store held here begins with
/// its genesis.
fn in_genesis(
    read: &Read,
    stores: &[(ChainName, Kept)],
    global: &GlobalTodo,
    at: prodrome_data::literal::Datetime,
) -> anyhow::Result<(ChainName, String)> {
    let held = super::todos::held(&read.set(at), stores);
    let todo = suzatary_plan::wait::by_genesis(Audience::Deployment, global, &held)
        .map_err(|missing| anyhow::anyhow!("{global}: {}", super::todos::why(&missing)))?;
    Ok((todo.chain, todo.id.as_str().to_owned()))
}

/// The chain's held store, its entries, and the row of the todo `id` among them.
fn held_entry<'s, 'a>(
    set: &'s suzatary_signatures::chain_set::ChainSet<'a>,
    name: &ChainName,
    id: &str,
) -> anyhow::Result<(
    &'s suzatary_signatures::chain_set::Held<'a>,
    Vec<suzatary_record::record::Entry>,
    usize,
)> {
    let held = set.held(name).context("reading the chain")?;
    let entries = set.entries(name).context("folding the chain")?;
    let Some(row) = entries.iter().position(|entry| entry.key.as_str() == id) else {
        return Err(suzatary_base::refusal::Refusal::no_todo(id).into());
    };
    Ok((held, entries, row))
}

/// The id of the todo `todo` names (`todo:<chain>/<id>` or `todo:+<genesis>/<id>`) and the entries
/// in force of it and of each group above it, as `todo show` prints them.
pub(super) fn context_of(
    instance: &Instance,
    todo: &str,
    at: prodrome_data::literal::Datetime,
) -> anyhow::Result<(String, Vec<suzatary_record::context::Reaching>)> {
    let read = super::plan_read(instance);
    let stores = super::todos::kept(instance);
    let (name, id) = match shown_as(todo, None)? {
        Named::Here(chain, id) => (StoreAt::mounted_chain(instance, chain.as_deref())?, id),
        Named::Global(global) => in_genesis(&read, &stores, &global, at)?,
    };
    let set = read.set(at);
    let (held, entries, row) = held_entry(&set, &name, &id)?;
    let reached = suzatary_record::context::of(held.sides, held.untrusted, &entries[row].key, at);
    Ok((id, reached))
}
