//! `suzatary todo`; `confirm` is human-only like sending, with no MCP twin: an agent that can
//! confirm its own writes has confirmed nothing.

use std::path::Path;
use suzatary_base::zone::Moment;
use suzatary_inbox::situations::Ending;
use suzatary_record::record::stored;
use suzatary_signatures::believed::ChainSides as _;

use anyhow::{Context, bail};
use clap::Subcommand;
use prodrome_data::event::{Actor, Hash, TodoId};
use prodrome_data::policy::Untrusted;
use prodrome_todo::event::{EntryKind, TodoEvent};
use prodrome_todo::event::{mk_reopened, mk_tended};
use prodrome_todo::group::{Edge, Referent};
use suzatary_api::authored::{self, Writing};
use suzatary_api::wire::{NewTodo, UpdateTodo};
use suzatary_base::capability::{Clock, Entropy, Typeset};
use suzatary_io_local::clock::SystemClock;
use suzatary_record::entries;
use suzatary_record::moves::{Due, MoveEdit};
use suzatary_record::todo;
use suzatary_signatures::believed::Preview;
use suzatary_signatures::signatures::Signers;
use suzatary_store::store::{Prodrome, Signing};
use suzatary_todo::{authoring, view};

use super::moves;
use super::store_at::StoreAt;
use crate::instance::{ChainDir, Instance};
use suzatary_base::chains::ChainName;
use suzatary_base::reference::{GenesisPrefix, GlobalTodo, Reference, TodoRef};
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
    Add {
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
        /// (`update --moves`) and has no term of its own.
        #[command(flatten)]
        price: PriceFlags,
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
    },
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
        /// The situations this todo feeds, comma-separated: `+s` links the todo to a situation and
        /// `-s` drops the link: `+s,+t,-u`. Exclusive with every field above.
        #[arg(
            long,
            value_delimiter = ',',
            allow_hyphen_values = true,
            value_parser = suzatary_record::moves::text::move_edit,
            conflicts_with_all = NOT_WITH_MOVES,
        )]
        moves: Vec<MoveEdit>,
        /// The todo's deadline: a day, which ends in the owner's zone, or `none`. A move of a
        /// todo with a deadline names its missed level.
        #[arg(long, value_parser = suzatary_record::moves::text::due, conflicts_with_all = NOT_WITH_MOVES)]
        due: Option<Due>,
        /// The todo's own percent, from 0 to 100: its course becomes the constant percent, or,
        /// with a deadline, keeps the deadline and reads the percent at it. Its links are
        /// untouched. Needs `--rationale`; exclusive with every other field.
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
    /// Record it cancelled: moot rather than done.
    Cancel(Lifecycle),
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
            authoring::admitted("words", &words, typeset)
                .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))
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
                    let super::store_at::Every { read, stores } = store.every(path)?;
                    show(&read, &stores, &name, at, &id, form)
                }
                Named::Global(global) => {
                    let super::store_at::Every { read, stores } = store.every(path)?;
                    let (name, id) = in_genesis(&read, &stores, &global, at)?;
                    show(&read, &stores, &name, at, &id, form)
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
        Act::Add {
            id,
            body,
            rationale,
            kind,
            price,
            detail,
            waiting_on,
            actor,
        } => add(
            instance,
            chain,
            keys,
            &Authoring {
                id,
                body,
                rationale: rationale.unwrap_or_default(),
                kind,
                price: price.price(),
                detail,
                waiting_on,
                actor: who(actor)?,
            },
        ),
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
        Act::Done(event) => end(instance, chain, keys, "done", Ending::Completed, &event),
        Act::Cancel(event) => end(instance, chain, keys, "cancel", Ending::Cancelled, &event),
        Act::Reopen(event) => single(chain, keys, "reopen", mk_reopened, &event),
        Act::Tend(event) => single(chain, keys, "tend", mk_tended, &event),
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
    if !chain
        .policy
        .roster
        .iter()
        .any(|known| known.as_str() == actor)
    {
        let roster: Vec<&str> = chain.policy.roster.iter().map(Actor::as_str).collect();
        bail!("actor must be one of {roster:?}, got {actor:?}");
    }
    let store = writer(chain, keys, actor)?;
    let clock = SystemClock;
    let now = clock.now();

    // Under the write lock from read to append, so the record is not re-authored between.
    let _held = store.locked().context("taking the chain's write lock")?;
    let sides = store.sides().context("reading the chain")?;
    let nodes = &sides.0;
    TodoId::new(id).map_err(|e| anyhow::anyhow!("{id:?} is not a todo id: {e}"))?;
    let Some(before) = suzatary_todo::todos::current(nodes, now, id) else {
        bail!("unknown todo id {id:?} — the chain holds no content for it");
    };
    let from = before.actor.as_str().to_owned();
    let confirmed = authoring::confirm_todo(&before, now, actor, &chain.policy.untrusted, note)
        .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    let digest = store.append(stored(confirmed)).context("appending")?;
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
}

pub(crate) struct Authoring {
    pub(crate) id: String,
    /// Typst markup, admitted by the builder's door.
    pub(crate) body: String,
    pub(crate) rationale: String,
    pub(crate) kind: String,
    pub(crate) price: Option<todo::Price>,
    /// Typst markup.
    pub(crate) detail: String,
    /// Plain text.
    pub(crate) waiting_on: String,
    pub(crate) actor: String,
}

/// How an add ended.
pub(crate) enum Added {
    Filed,
    /// A todo of that id exists, with the refusal's words.
    Taken(String),
}

/// File `fields` as the todo `id` on the instance's `[upkeep]` chain, as the box's own writer; a
/// todo the chain already holds under that id stands. Gives the chain beside how the add ended.
pub(crate) fn filed_on_upkeep(
    instance: &Instance,
    id: String,
    fields: suzatary_record::todo::TodoFields,
) -> anyhow::Result<(&ChainDir, Added)> {
    let Some(upkeep) = &instance.deployment.upkeep else {
        bail!("the instance names no [upkeep] chain");
    };
    let chain = instance.chain(Some(upkeep.as_str()))?;
    let authoring = Authoring {
        id,
        body: fields.body,
        rationale: fields.rationale,
        kind: fields.kind,
        price: fields.price,
        detail: fields.detail,
        waiting_on: fields.waiting_on,
        actor: suzatary_secretary::secretary::WRITES_AS.actor().to_owned(),
    };
    let added = added(instance, chain, &instance.signers(), &authoring)?;
    Ok((chain, added))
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

fn add(
    instance: &Instance,
    chain: &ChainDir,
    keys: &Signers,
    new: &Authoring,
) -> anyhow::Result<()> {
    match added(instance, chain, keys, new)? {
        Added::Filed => Ok(()),
        Added::Taken(words) => bail!("{words}"),
    }
}

/// Add the todo `new` names under the chain's write lock.
pub(crate) fn added(
    instance: &Instance,
    chain: &ChainDir,
    keys: &Signers,
    new: &Authoring,
) -> anyhow::Result<Added> {
    let store = writer(chain, keys, &new.actor)?;
    let now = SystemClock.now();

    // Under the write lock from check to append, so the id is not taken between.
    let _held = store.locked().context("taking the chain's write lock")?;
    let mut preview =
        Preview::of(store.objects().context("reading the chain")?).context("reading the chain")?;
    let request = NewTodo {
        fields: todo::TodoFields {
            body: new.body.clone(),
            rationale: new.rationale.clone(),
            kind: new.kind.clone(),
            category: String::new(),
            price: new.price.clone(),
            detail: new.detail.clone(),
            waiting_on: new.waiting_on.clone(),
        },
        id: Some(new.id.clone()),
        parent: None,
    };
    let written = match authored::add(
        preview.sides(),
        &request,
        now,
        &new.actor,
        writing(instance, chain),
        &suzatary_io_typeset::typeset::Closed::this_binary(),
    ) {
        Ok(written) => written,
        Err(taken) if taken.status() == suzatary_base::refusal::Status::Conflict => {
            return Ok(Added::Taken(taken.message().to_owned()));
        }
        Err(refusal) => bail!("{}", refusal.message()),
    };
    printed(appended(
        &store,
        &chain.policy.untrusted,
        &mut preview,
        written.into_events(),
        now,
    )?);
    Ok(Added::Filed)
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
        suzatary_base::capability::Datetime,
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
        suzatary_base::capability::Datetime,
    ) -> Result<authored::Written, suzatary_base::refusal::Refusal>,
) -> anyhow::Result<Vec<serde_json::Value>> {
    let store = writer(chain, keys, actor)?;
    let now = SystemClock.now();
    let _held = store.locked().context("taking the chain's write lock")?;
    let mut preview =
        Preview::of(store.objects().context("reading the chain")?).context("reading the chain")?;
    let written =
        spell(preview.sides(), now).map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    appended(
        &store,
        &chain.policy.untrusted,
        &mut preview,
        written.into_events(),
        now,
    )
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
    let store = writer(chain, keys, actor)?;
    let now = SystemClock.now();
    let _held = store.locked()?;
    let mut preview = Preview::of(store.objects()?)?;
    let Some(parent) = suzatary_todo::todos::current(&preview.sides().0, now, id) else {
        bail!("unknown todo id {id:?}: the chain holds no content for it");
    };
    let stores =
        suzatary_signatures::believed::Believed::of(preview.sides(), now, &chain.policy.untrusted)?
            .stores();
    let event = suzatary_todo::members::recompose(&parent, add, remove, mean, &stores, now, actor)
        .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    printed(appended(
        &store,
        &chain.policy.untrusted,
        &mut preview,
        vec![event],
        now,
    )?);
    Ok(())
}

/// Render against the chain as it would be, then append: a block that does not render is not
/// written.
pub(crate) fn appended(
    store: &impl Prodrome<suzatary_record::record::ChainEvent>,
    untrusted: &Untrusted,
    preview: &mut Preview,
    written: Vec<suzatary_record::record::TodoEvent>,
    now: suzatary_base::capability::Datetime,
) -> anyhow::Result<Vec<serde_json::Value>> {
    for event in &written {
        preview.ahead(event.clone())?;
    }
    let mut blocks = Vec::with_capacity(written.len());
    for event in &written {
        blocks.push(match event {
            TodoEvent::Authored(record) => {
                let block =
                    suzatary_todo::todos::render_current(preview.sides(), now, untrusted, record)
                        .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
                (
                    record.todo.as_str().to_owned(),
                    record.actor.as_str().to_owned(),
                    Some(block),
                )
            }
            // Moves are no record, so they have no block to show.
            TodoEvent::EffectsRevised(moves) => (
                moves.todo.as_str().to_owned(),
                moves.actor.as_str().to_owned(),
                None,
            ),
            TodoEvent::SpecRevised(spec) => (
                spec.todo.as_str().to_owned(),
                spec.actor.as_str().to_owned(),
                None,
            ),
            TodoEvent::Created(_)
            | TodoEvent::Completed(_)
            | TodoEvent::Cancelled(_)
            | TodoEvent::Reopened(_)
            | TodoEvent::Tended(_)
            | TodoEvent::EntryRevised(_) => bail!("authoring answers an Authored or its moves"),
        });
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
    at: prodrome_data::literal::Datetime,
    id: &str,
    form: Form,
) -> anyhow::Result<()> {
    let set = read.set(at);
    let (held, entries, at_row) = held_entry(&set, name, id)?;
    let entry = &entries[at_row];
    let by_hash = held
        .dag
        .objects()
        .iter()
        .map(|(name, envelope)| (*name, envelope))
        .collect();
    let home = suzatary_signatures::chain_set::home_of(held.dag);
    let titled = suzatary_todo::view::titled(&entries, &by_hash);
    let Some(shown) = suzatary_todo::shown::shown(entry, &by_hash, &titled)
        .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?
    else {
        bail!("no todo with id {id:?} on the chain");
    };
    let prodrome = entry
        .genesis
        .or(home)
        .context("a store that holds a todo holds its prodrome")?;
    let reading = super::todos::reading_of(&set, stores, name, id);
    let printed = Printed {
        name: GlobalTodo {
            genesis: GenesisPrefix::whole(&prodrome),
            id: entry.key.clone(),
        }
        .to_string(),
        reading,
        rule: suzatary_todo::view::rule(entry, &by_hash, &titled),
        calibrated: suzatary_todo::view::calibrated(id, &entries, &by_hash, &titled),
        moves: suzatary_record::moves::shown_in(&entries, &entry.key, at, &entry.reading.effects),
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
    /// The todo as a person reads it: its name, state and price, then each candidate's body, detail,
    /// what it waits on and the moves in words.
    fn text(&self) -> String {
        use std::fmt::Write as _;
        let shown = &self.shown;
        let mut out = format!(
            "{}  {}  {}\n",
            self.name,
            shown.state,
            super::todos::price_word(&self.reading)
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
            for line in moves {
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
    /// The group's rule in words, one line each; empty where the todo is no group.
    rule: Vec<String>,
    /// What the groups that hold it changed in calibration, oldest first.
    calibrated: Vec<suzatary_todo::wire::todo::Calibrated>,
    /// The situations it moves, in words: one list for the effects in force, several for a
    /// conflict; none where it moves nothing.
    moves: Vec<Vec<String>>,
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

/// A trusted lifecycle event, binding at once; an id no event mentions is refused as a typo.
/// `todo done` and `todo cancel`: the ending and the levels its moves write.
fn end(
    instance: &Instance,
    chain: &ChainDir,
    keys: &Signers,
    kind: &str,
    how: Ending,
    event: &Lifecycle,
) -> anyhow::Result<()> {
    lifecycle(chain, keys, kind, event, |sides, home, now, actor| {
        suzatary_inbox::situations::ended(
            sides,
            &event.id,
            how,
            &event.note,
            &suzatary_inbox::situations::Closing {
                chain: chain.policy.name.as_str(),
                now: Moment {
                    at: now,
                    zone: instance.persona.zone,
                },
                actor,
                untrusted: &chain.policy.untrusted,
                typeset: &suzatary_io_typeset::typeset::Closed::this_binary(),
                home,
            },
        )
        .map(|(ended, levels)| std::iter::once(ended).chain(levels).collect())
        .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))
    })
}

/// A lifecycle event that writes nothing else.
fn single(
    chain: &ChainDir,
    keys: &Signers,
    kind: &str,
    build: Build,
    event: &Lifecycle,
) -> anyhow::Result<()> {
    lifecycle(chain, keys, kind, event, |_, _, now, actor| {
        build(&event.id, now, actor, &event.note)
            .map(|event| vec![event])
            .map_err(|e| anyhow::anyhow!("{e}"))
    })
}

/// A lifecycle act: the events `events` builds over the chain, appended in order under the write
/// lock.
fn lifecycle(
    chain: &ChainDir,
    keys: &Signers,
    kind: &str,
    event: &Lifecycle,
    events: impl FnOnce(
        &suzatary_record::record::Sides,
        Option<prodrome_data::event::Hash>,
        prodrome_data::literal::Datetime,
        &str,
    ) -> anyhow::Result<Vec<suzatary_record::record::TodoEvent>>,
) -> anyhow::Result<()> {
    let Lifecycle { id, actor, .. } = event;
    let actor = &named(chain, actor.as_deref())?;
    let store = writer(chain, keys, actor)?;
    let now = SystemClock.now();
    let _held = store.locked().context("taking the chain's write lock")?;
    let sides = store.sides().context("reading the chain")?;
    let nodes = &sides.0;
    let home =
        suzatary_signatures::chain_set::home_of(store.graph().context("reading the chain")?.dag());
    if !view::events_of(nodes)
        .iter()
        .any(|e| e.todo().as_str() == id)
    {
        bail!("unknown todo id {id:?} — no event in the chain mentions it");
    }
    let mut digest = None;
    for event in events(&sides, home, now, actor)? {
        digest = Some(store.append(stored(event)).context("appending")?);
    }
    let digest = digest.context("a lifecycle act writes an event")?;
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
}

/// One revision of an entry of `noting.id`, under the write lock.
fn noted(chain: &ChainDir, keys: &Signers, noting: &Noting) -> anyhow::Result<()> {
    let actor = &named(chain, noting.actor.as_deref())?;
    let store = writer(chain, keys, actor)?;
    let now = SystemClock.now();
    let _held = store.locked().context("taking the chain's write lock")?;
    let sides = store.sides().context("reading the chain")?;
    let revised = entries::revision(
        &sides,
        &chain.policy.untrusted,
        &noting.id,
        &noting.asked(
            &suzatary_io_local::texts::SystemEntropy,
            &suzatary_io_typeset::typeset::Closed::this_binary(),
        )?,
        now,
        actor,
    )
    .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    let entry = revised.entry.id.to_hex();
    let digest = store
        .append(stored(TodoEvent::EntryRevised(revised)))
        .context("appending")?;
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
    let store = writer(chain, keys, actor)?;
    let now = SystemClock.now();
    let _held = store.locked().context("taking the chain's write lock")?;
    let sides = store.sides().context("reading the chain")?;
    let nodes = &sides.0;
    let stream = view::stream_of(nodes, id);
    if stream.is_empty() {
        bail!("unknown todo id {id:?} — no event in the chain mentions it");
    }
    let reversed = stream.last().map(|(hash, _)| hash.to_hex());
    let event = match turn {
        Turn::Undo => authoring::undo(&stream, id, now, actor, &chain.policy.untrusted),
        Turn::Redo => authoring::redo(&stream, id, now, actor, &chain.policy.untrusted),
    }
    .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    let appended = event.kind_name().to_owned();
    let digest = store.append(stored(event)).context("appending")?;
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
        bail!("no todo with id {id:?} on the chain");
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
