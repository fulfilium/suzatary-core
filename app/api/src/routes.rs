//! The routes as functions of the capabilities they need, with nothing known about HTTP: a route
//! that cannot name a capability cannot use it.

use prodrome_dag::dag::Dag;
use prodrome_data::event::{Actor, Hash, TodoId, canonical_envelope, parse_envelope};
use prodrome_data::schema::Schema;
use prodrome_store::store::frontier::{Frontiers, Reached, Since};
use prodrome_store::store::pieces::{self, Schedule};
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use suzatary_base::escape::Escaped;
use suzatary_held::mail_error::MailError;
use suzatary_lines::secretary::{act_lines, conversations, line_event};
use suzatary_plan::priced;
use suzatary_release::release::{Plan, Reading, Released, binding};
use suzatary_signatures::chain_set::{ChainSet, Levels, NotAMember};
use suzatary_signatures::chain_skeleton::{ChainHeader, ChainNode, ChainSkeleton, chain_node};
use suzatary_signatures::epoch::Epochs;
use suzatary_store::admission::Admission;
use suzatary_store::store::{Graph, Prodrome, StoreError};
use suzatary_stores::asks::AskEvent;
use suzatary_stores::stores;
use suzatary_stores::stores::Store;
use suzatary_triage::mail::gone::SAID;

use prodrome_data::policy::Untrusted;
use prodrome_fpl::observe::Observation;
use prodrome_reading::groups::located;
use prodrome_term::fpl;
use prodrome_todo::event;
use suzatary_record::record::{ChainEvent, TodoEvent};
use suzatary_signatures::believed::{Believed, ChainSides as _, records};

use crate::query;
use crate::wire;
use prodrome_store::store::frontier;
use suzatary_base::capability::{Clock, Datetime, Rejected, RenderError, Typeset};
use suzatary_base::chains::{ChainName, ChainPolicy};
use suzatary_base::refusal::{Answered, Refusal, shown};
use suzatary_base::tree::{By, Classifier, Monoid, without};
use suzatary_base::zone::{Moment, Zone};
use suzatary_cards::settings::overview;
use suzatary_cards::wire::cards::{AboutPayload, HeldTodo, Offer, Overview, Shipped};
use suzatary_connect::connect;
use suzatary_connect::deployment::Deployment;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_inbox::wire::skeleton::{InboxHeader, InboxNode, InboxSkeleton, inbox_node};
use suzatary_lines::parts::part;
use suzatary_lines::secretary::husks::{husked, husks, keys_of, retired};
use suzatary_lines::secretary::step::Step;
use suzatary_lines::wire::lines::{
    Content, Frontier, Heads, NodeHeader, ObjectsPayload, ReceiptPayload, RefusedObject,
    SkeletonNode, SkeletonPayload, StoredObject,
};
use suzatary_mail::mail;
use suzatary_mail::mail::mailbox::{Mailbox, Named, Query};
use suzatary_record::record;
use suzatary_signatures::signatures;
use suzatary_store::receipt;
use suzatary_store::wire::store::SinceRead;
use suzatary_todo::render::{Html, Render};
use suzatary_todo::template::Called;
use suzatary_todo::wire::todo::{Entry, EntryState, Fulfillment, Neighbour};
use suzatary_todo::{reading, view};
use suzatary_topics::secretary::readings;

/// Every head, sorted, with none of them picked.
pub(crate) fn head_set<E: Schema>(store: &dyn Prodrome<E>) -> Result<Vec<String>, Refusal> {
    Ok(store.tips()?.iter().map(|h| h.to_hex()).collect())
}

fn names(set: &std::collections::BTreeSet<Hash>) -> Vec<String> {
    set.iter().map(|h| h.to_hex()).collect()
}

/// Every object in linearisation order, and `untrusted`, so the browser folds as the box does.
pub fn chain(
    store: &dyn Prodrome<ChainEvent>,
    chain: &ChainPolicy,
) -> Answered<wire::ChainPayload> {
    let objects = store.objects()?;
    Ok(wire::ChainPayload {
        heads: head_set(store)?,
        untrusted: chain.untrusted_names(),
        root: chain.root.as_str().to_owned(),
        verify: store.verify(),
        links: objects
            .iter()
            .map(|(name, envelope)| view::link(name, envelope))
            .collect(),
    })
}

/// The heads and nothing else, for a phone polling whether anything changed.
pub fn tip(store: &dyn Prodrome<ChainEvent>) -> Answered<wire::TipPayload> {
    Ok(wire::TipPayload {
        heads: head_set(store)?,
    })
}

/// Every todo the chain has mentioned, at `t`; `limit` keeps the most owed. It reads the chain's
/// name and policy alone, so the tab answers it as the box does.
pub fn fold(
    render: &dyn Render,
    name: &ChainName,
    untrusted: &Untrusted,
    set: &ChainSet<'_>,
    limit: Option<usize>,
) -> Answered<wire::FoldPayload> {
    let at = set.at();
    let (by_hash, _, rows) = rows(set, name)?;
    let mut held = part("noted", || set.noted(name)).map_err(not_a_member)?;
    let next =
        part("next", || set.next(name, &rows, Observation::PERCENT)).map_err(not_a_member)?;
    let render = Timed(render);
    let entries: Vec<Entry> = part("entries", || {
        rows.iter()
            .map(|row| {
                let noted = held.remove(row.key.as_str()).unwrap_or_default();
                view::entry(&render, row, &rows.levels, &by_hash, untrusted, at, noted)
            })
            .collect()
    });
    Ok(wire::FoldPayload {
        at: fpl::iso(fpl::instant_of(at)),
        read: set
            .read_heads()
            .map(|(chain, tips)| (chain.to_string(), names(&tips)))
            .collect(),
        entries: match limit {
            None => entries,
            Some(n) => most_owed(entries, n),
        },
        failed: set.failed(),
        next: wire::NextChange::of(next),
    })
}

/// The chain `name` as the set read it, each row priced through the whole set.
#[allow(clippy::type_complexity)]
fn rows<'s>(
    set: &'s ChainSet<'_>,
    name: &ChainName,
) -> Answered<(
    std::collections::BTreeMap<Hash, &'s record::Envelope>,
    &'s record::Sides,
    Rows,
)> {
    let held = set.held(name).map_err(not_a_member)?;
    let rows = part("rows", || set.entries(name)).map_err(not_a_member)?;
    let levels = part("levels", || set.levels(name, &rows)).map_err(not_a_member)?;
    let rows = Rows { levels, rows };
    let by_hash = held
        .dag
        .objects()
        .iter()
        .map(|(name, envelope)| (*name, envelope))
        .collect();
    Ok((by_hash, held.sides, rows))
}

/// A renderer whose time is the `render` part of the route that asked: a compile, or a recall of
/// the cache.
struct Timed<'a>(&'a dyn Render);

impl Typeset for Timed<'_> {
    fn closed(&self, source: &str) -> Result<String, Rejected> {
        part("render", || self.0.closed(source))
    }
}

impl Render for Timed<'_> {
    fn html(&self, markup: &Escaped) -> Result<Html, RenderError> {
        part("render", || self.0.html(markup))
    }

    fn cached(&self, markup: &Escaped) -> Option<Html> {
        part("render", || self.0.cached(markup))
    }

    fn warm(&self, markup: &[Escaped]) -> usize {
        part("render", || self.0.warm(markup))
    }

    fn page(&self, page: &Called) -> Result<Html, RenderError> {
        part("render", || self.0.page(page))
    }
}

/// A chain's rows and what they read.
struct Rows {
    levels: Levels,
    rows: Vec<record::Entry>,
}

impl std::ops::Deref for Rows {
    type Target = [record::Entry];

    fn deref(&self) -> &[record::Entry] {
        &self.rows
    }
}

/// A chain the set could not read, as a refusal: one it does not hold is not found.
fn not_a_member(failure: NotAMember) -> Refusal {
    match failure {
        NotAMember::Absent(_) => Refusal::not_found(failure.to_string()),
        other => Refusal::internal(other.to_string()),
    }
}

/// The `n` open todos most in need of attention, ascending; ties keep the fold's order.
fn most_owed(entries: Vec<Entry>, n: usize) -> Vec<Entry> {
    let mut owed: Vec<(f64, Entry)> = Vec::with_capacity(entries.len());
    for entry in entries {
        if entry.state != EntryState::Open {
            continue;
        }
        if let Some(value) = entry.value.and_then(Fulfillment::number) {
            owed.push((value, entry));
        }
    }
    // `total_cmp`, so a NaN orders rather than panicking a read.
    owed.sort_by(|a, b| a.0.total_cmp(&b.0));
    owed.truncate(n);
    owed.into_iter().map(|(_, entry)| entry).collect()
}

/// One todo in full, with the routine "Build it" fires for it; an unmentioned id is a 404.
pub fn todo(
    render: &dyn Render,
    chain: &ChainPolicy,
    zone: suzatary_base::zone::Zone,
    set: &ChainSet<'_>,
    id: &str,
    builder: Option<&connect::RoutineId>,
) -> Answered<wire::TodoPayload> {
    let (at, untrusted) = (set.at(), &chain.untrusted);
    let id = todo_id(id)?;
    let (by_hash, sides, rows) = rows(set, &chain.name)?;
    let Some(row) = rows.iter().find(|row| row.key.as_str() == id) else {
        return Err(Refusal::not_found(format!(
            "no event on the chain mentions todo {}",
            shown(id)
        )));
    };
    let env = Believed::of(sides, at, untrusted)
        .map_err(|e| Refusal::internal(e.to_string()))?
        .env;
    let refs = view::references(&rows, &by_hash).map_err(|e| Refusal::internal(e.to_string()))?;
    let back = view::backlinks(&refs);
    let neighbours = |named: Option<&Vec<String>>| -> Vec<Neighbour> {
        named
            .map(|names| {
                names
                    .iter()
                    .filter_map(|name| rows.iter().find(|row| row.key.as_str() == name))
                    .map(|row| view::neighbour(row, &rows.levels))
                    .collect()
            })
            .unwrap_or_default()
    };
    let titled = view::titled(&rows, &by_hash);
    let context = suzatary_record::context::of(sides, untrusted, &row.key, at);
    let noted = context
        .iter()
        .filter(|r| r.distance == 0)
        .cloned()
        .collect();
    let entry = view::entry(render, row, &rows.levels, &by_hash, untrusted, at, noted);
    let tree = view::explain(row, at, &env).map(reading::Explained::of);
    let account = set
        .account(&chain.name, &rows, &rows.levels, row)
        .map_err(not_a_member)?;
    let why = reading::why(
        zone,
        match (&tree, &account, &entry.on_loop) {
            (Some(tree), Some(account), _) => reading::Explaining::Planned(tree, account),
            (Some(tree), None, _) => reading::Explaining::Tree(tree),
            (None, _, Some(on_loop)) => reading::Explaining::OnLoop(&on_loop.text),
            (None, _, None) => reading::Explaining::Unlinked,
        },
        &titled,
        &|member| {
            let row = rows.iter().find(|row| located(row) == *member)?;
            view::explain(row, at, &env).map(reading::Explained::of)
        },
    );
    let world = prodrome_reading::view::read_with(
        &sides.0,
        &sides.1,
        at,
        untrusted,
        &prodrome_fpl::fpl::Stores::new(),
    )
    .map_err(|e| Refusal::internal(e.to_string()))?;
    let moves =
        suzatary_record::moves::shown_of(&world.entries, &row.key, Moment { at, zone }, &world.set)
            .map_err(|e| Refusal::internal(e.to_string()))?;
    Ok(wire::TodoPayload {
        todo: id.to_owned(),
        at: fpl::iso(fpl::instant_of(at)),
        entry,
        why,
        stream: row
            .stream
            .iter()
            .filter_map(|name| by_hash.get(name).map(|e| view::link(name, e)))
            .collect(),
        diffs: view::diffs(&row.stream, &by_hash, untrusted, &titled),
        rule: view::rule(row, &by_hash, untrusted, fpl::instant_of(at), &titled),
        calibrated: view::calibrated(id, &rows, &by_hash, untrusted, &titled),
        moves,
        context,
        links: wire::TodoLinks {
            out: neighbours(refs.get(id)),
            inward: neighbours(back.get(id)),
        },
        builder: builder.map(ToString::to_string),
    })
}

/// The open todos as one tree of terms, each node valued at `t`.
pub fn tree(
    chain: &ChainPolicy,
    set: &ChainSet<'_>,
    by: wire::TreeBy,
) -> Answered<wire::TreePayload> {
    let (at, untrusted) = (set.at(), &chain.untrusted);
    let (by_hash, sides, rows) = rows(set, &chain.name)?;
    let members = match by {
        wire::TreeBy::Flat => without(
            view::members(&rows, &by_hash),
            &view::not_actions(&rows, &by_hash),
        ),
        wire::TreeBy::Groups | wire::TreeBy::Urgency => view::members(&rows, &by_hash),
    };
    let env = Believed::of(sides, at, untrusted)
        .map_err(|e| Refusal::internal(e.to_string()))?
        .env;
    let classifier = match by {
        wire::TreeBy::Groups => Classifier::by(By::Attachment(view::sections(&rows, &by_hash))),
        wire::TreeBy::Urgency => Classifier::by(By::Urgency),
        wire::TreeBy::Flat => Classifier::empty(),
    }
    .combine(Classifier::by(By::Ancestry));
    let prices: BTreeMap<TodoId, f64> =
        priced::prices(&priced::Rows::new(&rows, &env), set.instant())
            .into_iter()
            .filter_map(|(todo, priced)| match priced.price {
                priced::Price::Open(price) => Some((todo, price)),
                priced::Price::Missed => None,
            })
            .collect();
    Ok(wire::TreePayload {
        at: fpl::iso(fpl::instant_of(at)),
        by,
        root: view::tree_node(
            view::tree(&rows, &members, &classifier, &prices, at, &env),
            &members,
            &rows.levels.home,
        ),
    })
}

/// The account filter resolved against the roster; an unknown address is a refusal.
fn account<'a>(mail: &dyn Mailbox, named: Option<&'a str>) -> Answered<Option<&'a str>> {
    let Some(name) = named.filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let roster = mail.accounts();
    if roster.iter().any(|held| held == name) {
        Ok(Some(name))
    } else {
        Err(Refusal::bad_request(format!(
            "no such account {} (have: {})",
            shown(name),
            roster.join(", ")
        )))
    }
}

/// The newest inbox mail by date, the agent's disposition a badge.
pub fn inbox(
    mail: &dyn Mailbox,
    named: Option<&str>,
    limit: usize,
    before: Option<Datetime>,
) -> Answered<wire::InboxPayload> {
    let account = account(mail, named)?;
    let rows = mail
        .inbox(account, limit, before)
        .map_err(|e| Refusal::internal(e.to_string()))?;
    Ok(wire::InboxPayload {
        accounts: mail.accounts(),
        messages: rows,
    })
}

/// Any notmuch query, newest first, paged by `before` like the inbox.
pub fn search(
    mail: &dyn Mailbox,
    raw: &str,
    named: Option<&str>,
    limit: usize,
    before: Option<Datetime>,
) -> Answered<wire::MailSearchPayload> {
    let account = account(mail, named)?;
    let query = Query::new(raw).map_err(|e| Refusal::bad_request(e.to_string()))?;
    let rows = mail
        .search(&query, account, limit, before)
        .map_err(|e| Refusal::internal(e.to_string()))?;
    Ok(wire::MailSearchPayload {
        q: raw.to_owned(),
        accounts: mail.accounts(),
        messages: rows,
    })
}

/// A message id: a notmuch locator or a hash prefix, never query syntax, since it is interpolated.
fn check_mail_id(value: &str) -> Answered<&str> {
    let shaped = (4..=320).contains(&value.chars().count())
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._%+@!$&'/=?^{}|~<>#-".contains(c));
    if shaped {
        Ok(value)
    } else {
        Err(Refusal::bad_request(
            "a message is named by its notmuch id or its canonical hash",
        ))
    }
}

/// notmuch's conversation id: 16 hex digits today, bounded rather than pinned.
fn check_thread_id(value: &str) -> Answered<&str> {
    if (4..=32).contains(&value.len())
        && value
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        Ok(value)
    } else {
        Err(Refusal::bad_request(format!(
            "a conversation id is hexadecimal, got {}",
            shown(value)
        )))
    }
}

pub fn message(
    mail: &dyn Mailbox,
    render: &dyn Render,
    chain: &ChainPolicy,
    set: &ChainSet<'_>,
    id: &str,
) -> Answered<wire::MailPage> {
    let id = check_mail_id(id)?;
    let found = match mail.message(id) {
        Ok(found) => found,
        Err(MailError::Absent { .. }) => {
            return Err(Refusal::not_found(gone(chain, set, id)?));
        }
        Err(other) => return Err(Refusal::internal(other.to_string())),
    };
    let todos = todos_from(render, chain, set, &found.row.hash)?;
    Ok(wire::MailPage {
        message: found,
        todos,
    })
}

/// A message no longer kept: the words a citing todo recorded.
fn gone(chain: &ChainPolicy, set: &ChainSet<'_>, id: &str) -> Result<String, Refusal> {
    let (by_hash, _, rows) = rows(set, &chain.name)?;
    let source = rows.iter().find_map(|row| {
        view::content_of(row, &by_hash)
            .and_then(|record| record.payload.source.as_ref())
            .filter(|source| {
                let cited = source.hash.as_str();
                mail::sourced_from(cited, id) || mail::sourced_from(id, cited)
            })
    });
    Ok(suzatary_triage::mail::gone::Gone {
        subject: source.map(|source| source.subject.as_str()),
        sender: source.map(|source| source.sender.as_str()),
    }
    .said())
}

/// The subject of each name, from the mail rows alone: no body is read and no todo is looked up.
pub fn subjects(mail: &dyn Mailbox, names: &[Named]) -> Answered<wire::SubjectsPayload> {
    let rows = mail
        .rows_named(names)
        .map_err(|e| Refusal::internal(e.to_string()))?;
    Ok(wire::SubjectsPayload {
        subjects: rows
            .into_iter()
            .map(|row| row.map(|row| row.subject))
            .collect(),
    })
}

/// One conversation, oldest first.
pub fn thread(
    mail: &dyn Mailbox,
    render: &dyn Render,
    chain: &ChainPolicy,
    set: &ChainSet<'_>,
    id: &str,
    limit: usize,
) -> Answered<wire::ThreadPayload> {
    let id = check_thread_id(id)?;
    let found = mail.thread(id, limit).map_err(|e| match e {
        MailError::Absent { .. } => {
            Refusal::not_found(format!("{}: conversation {}", SAID, shown(id)))
        }
        other => Refusal::internal(other.to_string()),
    })?;
    if found.is_empty() {
        return Err(Refusal::not_found(format!(
            "{}: conversation {}",
            SAID,
            shown(id)
        )));
    }
    let mut messages = Vec::with_capacity(found.len());
    for message in found {
        let todos = todos_from(render, chain, set, &message.row.hash)?;
        messages.push(wire::MailPage { message, todos });
    }
    Ok(wire::ThreadPayload {
        thread: id.to_owned(),
        messages,
    })
}

/// Every todo whose latest `Authored` names the message.
fn todos_from(
    render: &dyn Render,
    chain: &ChainPolicy,
    set: &ChainSet<'_>,
    message_hash: &str,
) -> Answered<Vec<Entry>> {
    let (at, untrusted) = (set.at(), &chain.untrusted);
    let (by_hash, _, rows) = rows(set, &chain.name)?;
    let mut held = set.noted(&chain.name).map_err(not_a_member)?;
    Ok(rows
        .iter()
        .filter(|row| {
            view::content_of(row, &by_hash)
                .and_then(|record| record.payload.source.as_ref())
                .is_some_and(|source| mail::sourced_from(source.hash.as_str(), message_hash))
        })
        .map(|row| {
            let noted = held.remove(row.key.as_str()).unwrap_or_default();
            view::entry(render, row, &rows.levels, &by_hash, untrusted, at, noted)
        })
        .collect())
}

/// The chain's confirmed markup worth compiling at `now`.
pub fn warmable(
    store: &dyn Prodrome<ChainEvent>,
    untrusted: &Untrusted,
    now: Datetime,
) -> Answered<Vec<Escaped>> {
    let records = records(&store.sides()?.0, now);
    Ok(view::renderable(records.values().flatten(), untrusted))
}

/// The clock's now, as every route's default `t`.
pub fn now(clock: &dyn Clock) -> Datetime {
    clock.now()
}

/// What a pull records beside its answer.
#[derive(Clone, Copy)]
pub struct Books<'a> {
    pub epochs: &'a Epochs,
    pub frontiers: &'a Frontiers,
}

/// How much of what a caller lacks one answer carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    Whole,
    /// The first of the schedule's pieces ([`pieces::cut`]): whole groups, parents first, until
    /// the literals reach its first size. A group is a conversation's lines, or one object of a
    /// store that has none.
    Pieces(Schedule),
}

impl Cut {
    /// A megabyte of literals and the rest of its last group.
    #[must_use]
    pub fn piece() -> Cut {
        Cut::bytes(NonZeroUsize::MIN.saturating_add((1 << 20) - 1))
    }

    /// Pieces that each hold `most` bytes of literals and the rest of their last group.
    ///
    /// # Panics
    ///
    /// Never: the ceiling is the first size, so it is not below it.
    #[must_use]
    pub fn bytes(most: NonZeroUsize) -> Cut {
        let schedule = Schedule::new(most, NonZeroUsize::MIN, most);
        Cut::Pieces(schedule.expect("a ceiling equal to the first size"))
    }
}

/// `GET /api/stores/<store>/objects?since=<frontier>`: what a replica lacks, cut by `cut`.
pub fn store_objects_since<E: Store>(
    store: &dyn Prodrome<E>,
    since: &Since,
    books: Books<'_>,
    now: Datetime,
    cut: Cut,
) -> Answered<wire::StorePayload> {
    store_answer(store, since, books, now, cut).map(|(payload, _, _)| payload)
}

/// [`store_objects_since`], with its names and graph.
fn store_answer<E: Store>(
    store: &dyn Prodrome<E>,
    since: &Since,
    books: Books<'_>,
    now: Datetime,
    cut: Cut,
) -> Answered<(wire::StorePayload, Vec<Hash>, std::sync::Arc<Graph<E>>)> {
    let Pulled {
        snapshot,
        piece,
        graph,
    } = answered(
        store,
        &format!("store/{}", E::KIND.name()),
        books,
        since,
        now,
        cut,
        &Literals,
    )?;
    let (rest, size, weight) = (piece.rest, piece.size, piece.weight);
    let (sent, objects): (Vec<_>, Vec<_>) = piece.sent.into_iter().unzip();
    Ok((
        wire::StorePayload {
            objects: snapshot.payload(objects),
            rest,
            size,
            weight,
        },
        sent,
        graph,
    ))
}

/// One object, weighed by its literal's bytes.
fn stored<E: Schema>(name: &Hash, envelope: &event::Envelope<E>) -> (StoredObject, usize) {
    let literal = canonical_envelope(envelope);
    let bytes = literal.len();
    (
        StoredObject {
            hash: name.to_hex(),
            literal,
        },
        bytes,
    )
}

/// What a store held at one answer.
struct Snapshot {
    heads: Vec<String>,
    geneses: Vec<String>,
    epoch: u64,
    since: SinceRead,
    frontier: Frontier,
}

impl Snapshot {
    /// An objects answer.
    fn payload(self, objects: Vec<StoredObject>) -> ObjectsPayload {
        ObjectsPayload {
            heads: self.heads,
            geneses: self.geneses,
            epoch: self.epoch,
            objects,
            since: self.since,
            frontier: self.frontier,
        }
    }
}

/// What one answer of a pull sends and leaves out.
struct Piece<T> {
    sent: Vec<(Hash, T)>,
    rest: usize,
    weight: usize,
    size: usize,
}

impl<T> Piece<T> {
    fn none() -> Self {
        Self {
            sent: Vec::new(),
            rest: 0,
            weight: 0,
            size: 0,
        }
    }
}

/// What a pull sends of each object.
trait Sends<E: Schema> {
    type Item;
    /// The key of the weights, read once per head set.
    const WEIGHTS: &'static str;
    fn emit(&self, name: &Hash, envelope: &event::Envelope<E>) -> (Self::Item, usize);
    fn weigh(&self, name: &Hash, envelope: &event::Envelope<E>) -> usize;
    /// What an answer holds whole or not at all.
    fn group<'a>(&self, name: &'a Hash, _envelope: &'a event::Envelope<E>) -> Group<'a> {
        Group::Alone(name)
    }
    /// The order to send `lacking` in, as its indices: a linear extension of the causal order,
    /// so each prefix joined to what the asker holds is closed under parents. The store's linear
    /// order unless a store says which objects a reader wants first.
    fn order(&self, _graph: &Graph<E>, lacking: &[(&Hash, &event::Envelope<E>)]) -> Vec<usize> {
        (0..lacking.len()).collect()
    }
}

/// See [`Sends::group`].
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Group<'a> {
    Alone(&'a Hash),
    Conversation(&'a suzatary_base::conversation_id::ConversationId),
}

struct Literals;

impl<E: Schema> Sends<E> for Literals {
    type Item = StoredObject;
    const WEIGHTS: &'static str = "weights of literals";

    fn emit(&self, name: &Hash, envelope: &event::Envelope<E>) -> (StoredObject, usize) {
        stored(name, envelope)
    }

    fn weigh(&self, _: &Hash, envelope: &event::Envelope<E>) -> usize {
        canonical_envelope(envelope).len()
    }
}

/// Each line as its skeleton node.
struct Nodes;

impl Sends<line_event::LineEvent> for Nodes {
    type Item = SkeletonNode;
    const WEIGHTS: &'static str = "weights of nodes";

    fn emit(
        &self,
        name: &Hash,
        envelope: &event::Envelope<line_event::LineEvent>,
    ) -> (SkeletonNode, usize) {
        // Sized by its file once cut ([`held_sizes`]), so its literal is not printed here.
        let node = node_of(name, envelope, 0);
        let weight = weight(&node);
        (node, weight)
    }

    fn weigh(&self, name: &Hash, envelope: &event::Envelope<line_event::LineEvent>) -> usize {
        weight(&node_of(name, envelope, 0))
    }

    fn group<'a>(
        &self,
        name: &'a Hash,
        envelope: &'a event::Envelope<line_event::LineEvent>,
    ) -> Group<'a> {
        match envelope.event() {
            Some(line) => Group::Conversation(line.conversation()),
            None => Group::Alone(name),
        }
    }

    /// The newest conversation first, each in the store's linear order, every object after the
    /// ancestors it lacks, then what is no line, so a device draws the conversation it opens to
    /// from the first piece.
    ///
    /// That order is a function of the head set, kept once for it; since what the asker holds is
    /// closed under parents, a piece's order is its restriction to what it lacks (the law
    /// `law_a_piece_is_sent_in_the_whole_order_less_what_is_held`).
    fn order(
        &self,
        graph: &Graph<line_event::LineEvent>,
        lacking: &[(&Hash, &event::Envelope<line_event::LineEvent>)],
    ) -> Vec<usize> {
        let rank = graph.reading("newest first, each object's place", |graph| {
            let every: Vec<_> = graph.objects().collect();
            newest_first(&every)
                .into_iter()
                .enumerate()
                .map(|(place, at)| (*every[at].0, place))
                .collect::<std::collections::HashMap<_, _>>()
        });
        // `closed_order` makes the answer a linear extension whatever the places say, and the
        // store's own order after them sends any object without one, last.
        let mut placed: Vec<(usize, usize)> = lacking
            .iter()
            .enumerate()
            .filter_map(|(at, (name, _))| Some((*rank.get(*name)?, at)))
            .collect();
        placed.sort_unstable();
        closed_order(
            lacking,
            placed.into_iter().map(|(_, at)| at).chain(0..lacking.len()),
        )
    }
}

/// [`Nodes::order`] over `every` object of one head set, as their indices.
fn newest_first(every: &[(&Hash, &event::Envelope<line_event::LineEvent>)]) -> Vec<usize> {
    let mut latest: std::collections::HashMap<
        &suzatary_base::conversation_id::ConversationId,
        fpl::Instant,
    > = std::collections::HashMap::new();
    for (_, envelope) in every {
        if let Some(line) = envelope.event() {
            let at = fpl::instant_of(line.at());
            latest
                .entry(line.conversation())
                .and_modify(|was| *was = (*was).max(at))
                .or_insert(at);
        }
    }
    let mut wanted: Vec<_> = every
        .iter()
        .enumerate()
        .map(|(at, (_, envelope))| {
            let conversation = envelope.event().map(line_event::LineEvent::conversation);
            let newest = conversation.and_then(|id| latest.get(id)).copied();
            (std::cmp::Reverse((newest, conversation)), at)
        })
        .collect();
    wanted.sort_unstable();
    closed_order(every, wanted.into_iter().map(|(_, at)| at))
}

/// `wanted`, `lacking`'s indices in the order wanted (each at least once; a repeat is passed over),
/// made a linear extension: each object is sent after every ancestor of it `lacking` holds, those
/// in `lacking`'s own order, which is one.
fn closed_order<E>(
    lacking: &[(&Hash, &event::Envelope<E>)],
    wanted: impl Iterator<Item = usize>,
) -> Vec<usize> {
    let at: std::collections::HashMap<&Hash, usize> = lacking
        .iter()
        .enumerate()
        .map(|(at, (name, _))| (*name, at))
        .collect();
    let mut sent = vec![false; lacking.len()];
    let mut order = Vec::with_capacity(lacking.len());
    for one in wanted {
        if sent[one] {
            continue;
        }
        let mut before = Vec::new();
        let mut pending = vec![one];
        while let Some(next) = pending.pop() {
            if sent[next] {
                continue;
            }
            sent[next] = true;
            before.push(next);
            pending.extend(
                event::parents_of(lacking[next].1)
                    .iter()
                    .filter_map(|parent| at.get(parent).copied())
                    .filter(|&parent| !sent[parent]),
            );
        }
        before.sort_unstable();
        order.extend(before);
    }
    order
}

/// An answer of `store`, read under its epoch's lock so the epoch and the objects are one
/// snapshot: what `sends` makes of each object `since` does not reach, cut by `cut`, in `sends`'s
/// order, a linear extension, so a receiver can apply them as they arrive. The frontier the asker
/// holds once it has taken the answer is recorded, and named in it. The store is read through the
/// graph it keeps by its heads, so an answer at heads already read reads no object, and one to a
/// `since` at the store's heads walks none and sends nothing.
fn answered<E, S>(
    store: &dyn Prodrome<E>,
    key: &str,
    books: Books<'_>,
    since: &Since,
    now: Datetime,
    cut: Cut,
    sends: &S,
) -> Answered<Pulled<E, S::Item>>
where
    E: Schema + Send + Sync + 'static,
    S: Sends<E>,
{
    // The epoch's lock is waited for before the read and its record written after: `lock` and
    // `epoch` name them, so a piece's parts cover the whole answer.
    let asked = std::time::Instant::now();
    let read_at = std::cell::Cell::new(None);
    let (epoch, (read, frontier, piece, graph)) = books.epochs.served(key, now, || {
        parts::add_part("lock", asked.elapsed());
        let graph = parts::part("history", || store.graph())?;
        let seen = suzatary_signatures::epoch::Seen {
            geneses: names(graph.geneses()).into_iter().collect(),
            heads: names(graph.heads()).into_iter().collect(),
            held: std::sync::Arc::clone(graph.names()),
        };
        let lacking = parts::part("lacking", || {
            books.frontiers.answer(key, since, graph.dag())
        })
        .map_err(StoreError::from)?;
        let read = since_read(since, lacking.reached());
        let mut piece = Piece::none();
        // Weighed once per head set, so a pull of many pieces weighs each object once.
        let weights = parts::part("weights", || {
            graph.reading(S::WEIGHTS, |graph| {
                graph
                    .objects()
                    .map(|(name, envelope)| (*name, sends.weigh(name, envelope)))
                    .collect::<std::collections::HashMap<_, _>>()
            })
        });
        let order = match lacking.reached() {
            // A frontier the box let go sends nothing: the replica asks again naming its tips.
            Reached::Unknown => Vec::new(),
            Reached::Everything | Reached::Known(_) => {
                parts::part("order", || sends.order(&graph, lacking.lacking()))
            }
        };
        parts::part("emit", || {
            let ordered: Vec<_> = order
                .into_iter()
                .map(|at| {
                    let (name, envelope) = lacking.lacking()[at];
                    let weight = weights
                        .get(name)
                        .copied()
                        .unwrap_or_else(|| sends.weigh(name, envelope));
                    (name, envelope, weight)
                })
                .collect();
            let first = match cut {
                Cut::Whole => &ordered[..],
                Cut::Pieces(schedule) => pieces::cut(
                    &ordered,
                    &schedule,
                    |&(_, _, weight)| weight,
                    |&(name, envelope, _)| sends.group(name, envelope),
                )
                .first()
                .copied()
                .unwrap_or_default(),
            };
            for &(name, envelope, _) in first {
                let (item, weight) = sends.emit(name, envelope);
                piece.sent.push((*name, item));
                piece.weight += weight;
            }
            piece.rest = ordered.len() - first.len();
            piece.size = piece.weight
                + ordered[first.len()..]
                    .iter()
                    .map(|&(_, _, weight)| weight)
                    .sum::<usize>();
        });
        // The pieces are sent in `order`, not as a prefix of the linear order, so the frontier is
        // what the asker held joined to the closure of what it was sent.
        let sent: Vec<_> = piece.sent.iter().map(|(name, _)| *name).collect();
        let frontier = frontier_of(
            &parts::part("record", || lacking.record_with(sent)).map_err(StoreError::from)?,
        );
        read_at.set(Some(std::time::Instant::now()));
        Ok((seen, (read, frontier, piece, std::sync::Arc::clone(&graph))))
    })?;
    if let Some(read) = read_at.get() {
        parts::add_part("epoch", read.elapsed());
    }
    Ok(Pulled {
        snapshot: Snapshot {
            heads: names(graph.heads()),
            geneses: names(graph.geneses()),
            epoch,
            since: read,
            frontier,
        },
        piece,
        graph,
    })
}

struct Pulled<E: Schema, T> {
    snapshot: Snapshot,
    piece: Piece<T>,
    graph: std::sync::Arc<Graph<E>>,
}

/// A store's skeleton node, which a tab is sent in place of the object's literal.
trait Noded<E: Schema>: Sized {
    /// The key of the weights, read once per head set.
    const WEIGHTS: &'static str;
    /// The node of an object, whose size the caller sets once cut.
    fn of(name: &Hash, envelope: &event::Envelope<E>) -> Self;
    fn hash(&self) -> &str;
    fn sized(self, size: usize) -> Self;
    /// About how many bytes the node is on the wire.
    fn weight(&self) -> usize;
}

/// The bytes around a node's header on the wire: its keys, its size and the commas.
const AROUND: usize = 96;

/// The bytes of a node's name and the parents it names, each with its quotes and comma.
fn named_weight(hash: &str, parents: &[String]) -> usize {
    AROUND + hash.len() + parents.iter().map(|p| p.len() + 3).sum::<usize>()
}

impl Noded<InboxEvent> for InboxNode {
    const WEIGHTS: &'static str = "weights of inbox nodes";

    fn of(name: &Hash, envelope: &event::Envelope<InboxEvent>) -> Self {
        // Sized by its file once cut, so its literal is not printed here.
        inbox_node(name, envelope, 0)
    }

    fn hash(&self) -> &str {
        &self.hash
    }

    fn sized(self, size: usize) -> Self {
        InboxNode { size, ..self }
    }

    fn weight(&self) -> usize {
        // The tag of a phase and the count a try carries.
        const PHASE: usize = 24;
        let header = match &self.header {
            InboxHeader::Structure { kind } => kind.len(),
            InboxHeader::Asked { proposal }
            | InboxHeader::Tapped { proposal }
            | InboxHeader::Removed { proposal } => proposal.len(),
            InboxHeader::Responded { proposal, .. } => proposal.len() + PHASE,
        };
        named_weight(&self.hash, &self.parents) + header
    }
}

impl Noded<ChainEvent> for ChainNode {
    const WEIGHTS: &'static str = "weights of chain nodes";

    fn of(name: &Hash, envelope: &event::Envelope<ChainEvent>) -> Self {
        chain_node(name, envelope, 0)
    }

    fn hash(&self) -> &str {
        &self.hash
    }

    fn sized(self, size: usize) -> Self {
        ChainNode { size, ..self }
    }

    fn weight(&self) -> usize {
        // The tags of a node and of what it wrote, and the field names of a todo's event.
        const TAGS: usize = 64;
        let header = match &self.header {
            ChainHeader::Structure { kind } => kind.len(),
            ChainHeader::Defined => 0,
            ChainHeader::Todo {
                todo, at, actor, ..
            } => TAGS + todo.len() + at.len() + actor.len(),
        };
        named_weight(&self.hash, &self.parents) + header
    }
}

/// Each object of a store as its skeleton node.
struct SkeletonNodes<N>(std::marker::PhantomData<N>);

impl<E: Schema, N: Noded<E>> Sends<E> for SkeletonNodes<N> {
    type Item = N;
    const WEIGHTS: &'static str = N::WEIGHTS;

    fn emit(&self, name: &Hash, envelope: &event::Envelope<E>) -> (N, usize) {
        let node = N::of(name, envelope);
        let weight = node.weight();
        (node, weight)
    }

    fn weigh(&self, name: &Hash, envelope: &event::Envelope<E>) -> usize {
        N::of(name, envelope).weight()
    }
}

/// One piece of a store's skeleton pull, before a store adds the fields its payload carries.
struct SkeletonPiece<N> {
    heads: Heads,
    geneses: Vec<String>,
    epoch: u64,
    nodes: Vec<N>,
    since: SinceRead,
    frontier: Frontier,
    rest: usize,
    size: usize,
    weight: usize,
}

/// A store's pull as nodes, recorded under `key`, the one every pull of that store records
/// under, so one store has one epoch.
fn skeleton_piece<E, N>(
    store: &dyn Prodrome<E>,
    key: &str,
    books: Books<'_>,
    since: &Since,
    now: Datetime,
    cut: Cut,
) -> Answered<SkeletonPiece<N>>
where
    E: Schema + Send + Sync + 'static,
    N: Noded<E>,
{
    let Pulled {
        snapshot,
        piece,
        graph: _,
    } = answered(
        store,
        key,
        books,
        since,
        now,
        cut,
        &SkeletonNodes(std::marker::PhantomData::<N>),
    )?;
    let (rest, size, weight) = (piece.rest, piece.size, piece.weight);
    let (sent, nodes): (Vec<_>, Vec<_>) = piece.sent.into_iter().unzip();
    let nodes = sized(store, &sent, nodes)?;
    // A replica that lacks nothing holds the store's heads already.
    let heads = match (&snapshot.since, sent.is_empty() && rest == 0) {
        (SinceRead::Known, true) => Heads::Held,
        (SinceRead::Known | SinceRead::Unknown, _) => Heads::These {
            heads: snapshot.heads,
        },
    };
    Ok(SkeletonPiece {
        heads,
        geneses: snapshot.geneses,
        epoch: snapshot.epoch,
        nodes,
        since: snapshot.since,
        frontier: snapshot.frontier,
        rest,
        size,
        weight,
    })
}

/// Each node sized by the bytes [`content`] sends of it, so a tab batches its asks by these sizes.
fn sized<E: Schema, N: Noded<E>>(
    store: &dyn Prodrome<E>,
    names: &[Hash],
    nodes: Vec<N>,
) -> Answered<Vec<N>> {
    if names.is_empty() {
        return Ok(nodes);
    }
    nodes
        .into_iter()
        .zip(store.sizes(names)?)
        .map(|(node, size)| match size {
            Some(size) => Ok(node.sized(size)),
            None => Err(Refusal::internal(format!(
                "the store holds no print of {}",
                node.hash()
            ))),
        })
        .collect()
}

/// `GET /api/stores/inbox/skeleton?since=<heads>`: the inbox's pull, as nodes.
pub fn inbox_skeleton(
    store: &dyn Prodrome<InboxEvent>,
    since: &Since,
    books: Books<'_>,
    now: Datetime,
    cut: Cut,
) -> Answered<InboxSkeleton> {
    let key = format!("store/{}", <InboxEvent as Store>::KIND.name());
    let piece = skeleton_piece(store, &key, books, since, now, cut)?;
    Ok(InboxSkeleton {
        heads: piece.heads,
        geneses: piece.geneses,
        epoch: piece.epoch,
        nodes: piece.nodes,
        since: piece.since,
        frontier: piece.frontier,
        rest: piece.rest,
        size: piece.size,
        weight: piece.weight,
    })
}

/// `GET /<chain>/skeleton?since=<heads>`: a chain's pull, as nodes, under the policy the box
/// reads the chain with. It records its frontier under the chain's key, the one `receive_objects` records under.
pub fn chain_skeleton(
    store: &dyn Prodrome<ChainEvent>,
    chain: &ChainPolicy,
    since: &Since,
    books: Books<'_>,
    now: Datetime,
    cut: Cut,
) -> Answered<ChainSkeleton> {
    let key = format!("chain/{}", chain.name.as_str());
    let piece = skeleton_piece(store, &key, books, since, now, cut)?;
    Ok(ChainSkeleton {
        heads: piece.heads,
        geneses: piece.geneses,
        epoch: piece.epoch,
        nodes: piece.nodes,
        since: piece.since,
        frontier: piece.frontier,
        untrusted: chain.untrusted_names(),
        root: Some(chain.root.as_str().to_owned()),
        rest: piece.rest,
        size: piece.size,
        weight: piece.weight,
    })
}

/// Whether the box knew the frontier a pull named. A pull by tips follows an answer that did not,
/// so it reads as unknown too, and the replica's era moves on as that answer's would.
fn since_read(since: &Since, reached: Reached<'_>) -> SinceRead {
    match (since, reached) {
        (Since::Tips(_), _) | (_, Reached::Unknown) => SinceRead::Unknown,
        (Since::Nothing | Since::Frontier(_), Reached::Everything | Reached::Known(_)) => {
            SinceRead::Known
        }
    }
}

fn frontier_of(recorded: &frontier::Recorded) -> Frontier {
    Frontier {
        digest: recorded.token.to_hex(),
        count: recorded.count,
    }
}

/// `GET /api/stores/lines/skeleton?since=<heads>`: the lines' pull, as nodes.
pub fn lines_skeleton(
    conversations: conversations::Conversations<'_>,
    since: &Since,
    books: Books<'_>,
    now: Datetime,
    cut: Cut,
) -> Answered<SkeletonPayload> {
    let started = std::time::Instant::now();
    let (piece, parts) = parts::scoped(|| skeleton(conversations, since, books, now, cut));
    if let Ok(piece) = &piece {
        // The whole call beside the parts' sum, so what no part names shows as their difference.
        let (total, whole) = (parts.sum().as_millis(), started.elapsed().as_millis());
        tracing::info!(
            target: "suzatary::skeleton",
            nodes = piece.nodes.len(),
            weight = piece.weight,
            rest = piece.rest,
            ms = total,
            whole,
            unnamed = whole.saturating_sub(total),
            "skeleton piece: {}",
            parts.line("")
        );
    }
    piece
}

/// The skeleton piece [`lines_skeleton`] answers, each part timed.
fn skeleton(
    conversations: conversations::Conversations<'_>,
    since: &Since,
    books: Books<'_>,
    now: Datetime,
    cut: Cut,
) -> Answered<SkeletonPayload> {
    let Pulled {
        snapshot,
        piece,
        graph,
    } = answered(
        conversations.lines,
        "store/lines",
        books,
        since,
        now,
        cut,
        &Nodes,
    )?;
    let (rest, size, weight) = (piece.rest, piece.size, piece.weight);
    let (sent, nodes): (Vec<_>, Vec<_>) = piece.sent.into_iter().unzip();
    let keys = if sent.is_empty() {
        BTreeMap::new()
    } else {
        let retired = parts::part("retired", || retired(&graph));
        parts::part("keys", || keys_of(conversations, &graph, &retired, &sent))?
    };
    let husked = parts::part("husks", || husked(&graph, &keys, &sent));
    let sized = parts::part("sizes", || held_sizes(conversations.lines, &sent, nodes))?;
    // A replica that lacks nothing holds the store's heads already.
    let heads = match (&snapshot.since, sent.is_empty() && rest == 0) {
        (SinceRead::Known, true) => Heads::Held,
        (SinceRead::Known | SinceRead::Unknown, _) => Heads::These {
            heads: snapshot.heads,
        },
    };
    Ok(SkeletonPayload {
        heads,
        geneses: snapshot.geneses,
        epoch: snapshot.epoch,
        nodes: sized
            .into_iter()
            .zip(&sent)
            .map(|(node, name)| match husked.get(name) {
                Some(husk) => SkeletonNode {
                    size: husk.len(),
                    ..node
                },
                None => node,
            })
            .collect(),
        since: snapshot.since,
        frontier: snapshot.frontier,
        keys,
        rest,
        size,
        weight,
    })
}

/// Each node sized by the bytes [`content`] sends of it, the store's own print and not its
/// reprint, so a tab that batches its asks by these sizes never asks for more than one answer
/// carries.
///
/// A node with no print refuses the piece; a prune of the box's disk that keeps a husk in a
/// literal's place has to answer this case again.
fn held_sizes(
    lines: &dyn Prodrome<line_event::LineEvent>,
    names: &[Hash],
    nodes: Vec<SkeletonNode>,
) -> Answered<Vec<SkeletonNode>> {
    if names.is_empty() {
        return Ok(nodes);
    }
    let sizes = lines.sizes(names)?;
    nodes
        .into_iter()
        .zip(sizes)
        .map(|(node, size)| match size {
            Some(size) => Ok(SkeletonNode { size, ..node }),
            None => Err(Refusal::internal(format!(
                "the lines hold no print of {}",
                node.hash
            ))),
        })
        .collect()
}

use suzatary_lines::parts;
use suzatary_lines::secretary::line_form::sized_node as node_of;
pub use suzatary_lines::secretary::line_form::skeleton_node;

/// About how many bytes a node is on the wire.
fn weight(node: &SkeletonNode) -> usize {
    const AROUND: usize = 96;
    // A step's tag, and the count two of them carry; the keys two others name are counted apart.
    const STEP: usize = 32;
    let header = match &node.header {
        NodeHeader::Structure { kind } => kind.len(),
        NodeHeader::Line {
            conversation,
            at,
            kind,
            keys,
            step,
            writer: _,
        } => {
            conversation.len()
                + at.len()
                + kind.len()
                + keys.iter().map(|key| key.len() + 3).sum::<usize>()
                + STEP
                + match step {
                    Step::Resealed { of, from } => of.as_str().len() + from.as_str().len(),
                    Step::Erased { keys } => {
                        keys.iter().map(|key| key.as_str().len() + 3).sum::<usize>()
                    }
                    Step::Began { covers, run } => {
                        covers
                            .iter()
                            .map(|line| line.to_hex().len() + 3)
                            .sum::<usize>()
                            + run.as_str().len()
                    }
                    Step::Opened { kind } => kind.as_str().len() + 8,
                    Step::Asks
                    | Step::Edits
                    | Step::Noted
                    | Step::Acts
                    | Step::Answers
                    | Step::Works
                    | Step::Rewound { .. }
                    | Step::Proposed
                    | Step::Coding { .. }
                    | Step::Titled
                    | Step::Still => 0,
                    Step::Again { question, .. } => question.to_hex().len() + 10,
                }
        }
    };
    AROUND + node.hash.len() + node.parents.iter().map(|p| p.len() + 3).sum::<usize>() + header
}

/// The most bytes of literals one content answer of more than one hash carries; a single object
/// is answered whatever its size.
pub const MOST_CONTENT_BYTES: usize = 1 << 20;

/// The content questions for `nodes`, each within an answer's bounds.
#[must_use]
pub fn asks<'n>(nodes: impl IntoIterator<Item = (&'n str, usize)>) -> Vec<Vec<&'n str>> {
    let mut nodes: Vec<(&str, usize)> = nodes.into_iter().collect();
    nodes.sort_unstable();
    let mut asks: Vec<Vec<&str>> = Vec::new();
    let mut bytes = 0usize;
    for (hash, size) in nodes {
        match asks.last_mut() {
            Some(ask) if ask.len() < query::MOST_HASHES && bytes + size <= MOST_CONTENT_BYTES => {
                ask.push(hash);
                bytes += size;
            }
            Some(_) | None => {
                asks.push(vec![hash]);
                bytes = size;
            }
        }
    }
    asks
}

/// `GET …/content?hashes=`: the literal of each object `hashes` names, from `store` alone.
///
/// # Errors
/// [`Refusal::not_found`] for a hash the store does not hold; [`Refusal::bad_request`] past the
/// bound; the store's own failures.
pub fn content<E: Schema>(
    store: &dyn Prodrome<E>,
    hashes: &query::Hashes,
) -> Answered<wire::ContentPayload> {
    answer(store, &*store.graph()?, hashes, &BTreeMap::new())
}

/// [`content`] of the lines, each line whose every key the box retires as its husk.
pub fn lines_content(
    conversations: conversations::Conversations<'_>,
    hashes: &query::Hashes,
) -> Answered<wire::ContentPayload> {
    let graph = conversations.lines.graph()?;
    let names: Vec<Hash> = hashes.iter().copied().collect();
    let printed = husks(conversations, &graph, &names)?;
    answer(conversations.lines, &graph, hashes, &printed)
}

/// Each object `hashes` names: its husk where `husks` holds one, else its literal.
fn answer<E: Schema>(
    store: &dyn Prodrome<E>,
    graph: &Graph<E>,
    hashes: &query::Hashes,
    husks: &BTreeMap<Hash, String>,
) -> Answered<wire::ContentPayload> {
    let read: Vec<Hash> = hashes
        .iter()
        .filter(|name| !husks.contains_key(*name) && graph.dag().get(name).is_some())
        .copied()
        .collect();
    let mut literals: BTreeMap<_, _> = read.iter().zip(store.literals(&read)?).collect();
    let mut unheld = Vec::new();
    let sent: Vec<Content> = hashes
        .iter()
        .filter_map(|name| {
            let hash = name.to_hex();
            match (husks.get(name), literals.remove(name).flatten()) {
                (Some(husk), _) => Some(Content::Husk {
                    hash,
                    husk: husk.clone(),
                }),
                (None, Some(literal)) => Some(Content::Literal { hash, literal }),
                (None, None) => {
                    unheld.push(hash);
                    None
                }
            }
        })
        .collect();
    if !unheld.is_empty() {
        return Err(Refusal::not_found(format!(
            "this store holds no object named {}",
            unheld.join(", ")
        )));
    }
    let bytes: usize = sent
        .iter()
        .map(|object| match object {
            Content::Literal { literal: text, .. } | Content::Husk { husk: text, .. } => text.len(),
        })
        .sum();
    if sent.len() > 1 && bytes > MOST_CONTENT_BYTES {
        return Err(Refusal::bad_request(format!(
            "these {} objects are {bytes} bytes, past the {MOST_CONTENT_BYTES} one answer carries: ask for fewer at a time, by the sizes the skeleton gives",
            sent.len()
        )));
    }
    Ok(wire::ContentPayload { objects: sent })
}

/// `GET /api/waiting`: the Inbox badge's count, the lines read through the box's memoised fold.
pub fn waiting(
    inbox: &suzatary_inbox::secretary::inbox::Fold,
    conversations: conversations::ReadConversations<'_>,
    set: &ChainSet<'_>,
    chains: &[ChainName],
) -> Answered<wire::WaitingPayload> {
    let proposals = part("proposals", || readings::waiting(inbox, set).len());
    let mut decisions = 0usize;
    for chain in chains {
        let (by_hash, _, rows) = rows(set, chain)?;
        decisions += rows
            .iter()
            .filter(|row| {
                view::content_of(row, &by_hash).is_some_and(|record| {
                    record.payload.is_decision()
                        && EntryState::from(suzatary_signatures::believed::one_outcome(
                            row.outcome(),
                        )) == EntryState::Open
                })
            })
            .count();
    }
    let mut unplaced = BTreeMap::new();
    for (id, read) in
        conversations.fold(suzatary_lines::secretary::held_lines::HeldLines::transcripts)?
    {
        let read = read.map_err(|refused| Refusal::internal(refused.to_string()))?;
        let lines = readings::unplaced(&read.stored().lines(inbox));
        if !lines.is_empty() {
            unplaced.insert(id.as_str().to_owned(), lines);
        }
    }
    Ok(wire::WaitingPayload {
        count: proposals + decisions + unplaced.values().map(Vec::len).sum::<usize>(),
        unplaced,
    })
}

/// The most objects one post may carry; more is a refusal, never a silent truncation.
pub const MAX_POSTED: usize = 512;

/// The most bytes one post's body may hold: a replica's post is a whole chain segment, not one
/// action line. A body over it is refused whole, so a writer cuts its posts under it.
pub const MAX_POSTED_BYTES: usize = 4_194_304;

/// Whether a post holds at most [`MAX_POSTED`] objects: past it, the post's own fault (422).
fn counted(posted: &[String]) -> Result<(), Refusal> {
    if posted.len() > MAX_POSTED {
        return Err(Refusal::unprocessable(format!(
            "at most {MAX_POSTED} objects per post, got {}",
            posted.len()
        )));
    }
    Ok(())
}

/// `POST /api/objects`: the one chain write path, decided under the write lock.
pub fn receive_objects(
    store: &dyn Prodrome<ChainEvent>,
    render: &dyn Render,
    chain: &ChainPolicy,
    posted: &Posted<'_>,
    frontiers: &Frontiers,
    actor: &Actor,
) -> Answered<(ReceiptPayload, Vec<act_lines::ActLine>)> {
    let Posted {
        objects: posted,
        since,
    } = *posted;
    counted(posted)?;
    let _held = store.locked()?;
    let graph = part("read", || store.graph())?;
    let outcome = crate::sync::receive(
        graph.dag(),
        posted,
        actor,
        &chain.root,
        &chain.untrusted,
        render,
    )
    .map_err(|why| StoreError::unreadable("chain", why))?;
    let taken: Vec<TodoEvent> = outcome
        .taken
        .iter()
        .filter_map(|(_, literal)| parse_envelope(&record::TodoVocabulary::default(), literal).ok())
        .filter_map(|envelope| envelope.event().cloned())
        .collect();
    // A sealed act's note is known here only on adoption; a record's verb reads the record before.
    let shown = if taken
        .iter()
        .any(|event| matches!(event, TodoEvent::Authored(_)))
    {
        store.sides()?
    } else {
        std::sync::Arc::default()
    };
    let heard = act_lines::heard_from_objects(&taken, actor, &chain.name, &|posted| {
        suzatary_todo::todos::current(&shown.0, posted.at, posted.todo.as_str())
    });
    // Rendered before it is taken: a reader that sees a record finds its rendering, since nothing
    // tells a page to ask again when a rendering lands after the record; `renders` keeps
    // untrusted records uncompiled.
    let fresh: Vec<Escaped> = taken
        .iter()
        .filter_map(|event| match event {
            TodoEvent::Authored(record) => Some(record.clone()),
            _ => None,
        })
        .filter(|record| view::renders(record, &chain.untrusted))
        .flat_map(|record| {
            view::rich_sources(&record)
                .into_iter()
                .map(|(_, source)| source)
                .collect::<Vec<_>>()
        })
        .collect();
    if !fresh.is_empty() {
        render.warm(&fresh);
    }
    part("take", || store.accept(&outcome.taken))?;
    let key = format!("chain/{}", chain.name.as_str());
    Ok((
        receipt(
            &left(
                graph.dag().clone(),
                &outcome.taken,
                &suzatary_record::record::chain_vocabulary(),
            ),
            &outcome,
            (&key, since, frontiers),
        )?,
        heard,
    ))
}

/// What a post carries.
#[derive(Clone, Copy)]
pub struct Posted<'a> {
    /// Canonical prints.
    pub objects: &'a [String],
    pub since: &'a Since,
}

/// Who posts to a store a tab writes, and the chains it is trusted on.
#[derive(Clone, Copy)]
pub struct Writer<'a> {
    /// The gate's actor.
    pub actor: &'a Actor,
    pub chains: &'a signatures::Keeping<signatures::Keeper<'a>>,
    pub root: &'a prodrome_data::sign::PublicKey,
}

/// Where and when a post records its refusals.
#[derive(Clone, Copy)]
pub struct Recording<'a> {
    pub asks: &'a dyn Prodrome<AskEvent>,
    pub at: Datetime,
}

/// What a post carries beside its objects for a store, parsed at the door, and what keeps it for
/// the objects the store takes, under the store's lock and before they are taken.
pub struct Beside<'a, A: Admission> {
    pub posted: &'a A::Beside,
    /// Keeps it for the names taken; a failure takes nothing.
    pub keep: &'a dyn Fn(&[Hash]) -> Result<(), Refusal>,
    /// What the store's rule reads beyond the store.
    pub world: &'a A::World,
}

/// `POST /api/stores/<store>/objects`: decided under the store's lock by the shared rule and the
/// rule the store's row names, what travels beside the objects kept, the objects taken in, then
/// each proven refusal recorded once in the asks under its own lock.
///
/// # Errors
/// More than `MAX_POSTED` objects (422), or a store not read or not written.
pub fn receive_changes<E: stores::Written>(
    store: &dyn Prodrome<E>,
    posted: &Posted<'_>,
    beside: &Beside<'_, E::Rule>,
    frontiers: &Frontiers,
    writer: Writer<'_>,
    recording: Recording<'_>,
) -> Answered<ReceiptPayload>
where
    E::Vocabulary: Default,
{
    let Posted {
        objects: posted,
        since,
    } = *posted;
    counted(posted)?;
    let (received, graph) = {
        let _held = store.locked()?;
        // Read under the lock, so a revocation that lands before it is seen by this post.
        let trusting = part("trust", || {
            signatures::Trusting::held(writer.chains, writer.root)
        })
        .map_err(|unread| signatures::refused(&signatures::Unadmitted::Unread(unread)))?;
        // The store's own graph at its heads, borrowed: no object is copied under the lock.
        let graph = part("read", || store.graph())?;
        let received = crate::sync::receive_changes::<E::Rule>(
            crate::sync::Holding {
                history: graph.dag(),
                world: beside.world,
            },
            posted,
            beside.posted,
            writer.actor,
            &trusting,
        )
        .map_err(|why| StoreError::unreadable(E::KIND.name(), why))?;
        let taken: Vec<_> = received
            .outcome
            .taken
            .iter()
            .map(|(name, _)| *name)
            .collect();
        part("keep", || (beside.keep)(&taken))?;
        part("take", || store.accept(&received.outcome.taken))?;
        (received, graph)
    };
    part("record", || record(&received.recorded, E::KIND, recording))?;
    let key = format!("store/{}", E::KIND.name());
    let history = part("dag", || graph.dag().clone());
    receipt(
        &left(history, &received.outcome.taken, &E::Vocabulary::default()),
        &received.outcome,
        (&key, since, frontiers),
    )
}

/// The store as a post left it: `dag`, read under the store's lock, and `taken`, the prints the
/// post took while it held the lock; a taken print was parsed as this schema to be taken.
fn left<E: Schema>(
    mut dag: Dag<E>,
    taken: &[(Hash, String)],
    vocabulary: &E::Vocabulary,
) -> Dag<E> {
    dag.extend(taken.iter().filter_map(|(name, print)| {
        let object = parse_envelope(vocabulary, print).ok()?;
        Some((*name, object))
    }));
    dag
}

/// Each of `refused` recorded once in the asks.
fn record(
    refused: &[(Hash, receipt::Grounds, crate::sync::Reason)],
    store: stores::Kind,
    Recording { asks, at }: Recording<'_>,
) -> Result<(), Refusal> {
    if refused.is_empty() {
        return Ok(());
    }
    let _held = asks.locked()?;
    let objects = asks.objects()?;
    let mut recorded = suzatary_stores::asks::refusals(
        objects.iter().map(|(name, object)| (name, object)),
        &store,
    );
    for (name, grounds, reason) in refused {
        if recorded.insert(*name, (*grounds, reason.said())).is_none() {
            asks.append(AskEvent::from(receipt::refused(
                *name,
                at,
                suzatary_stores::asks::keeper(),
                (store, *grounds),
                reason.said(),
            )))?;
        }
    }
    Ok(())
}

/// A post's receipt, from `dag`, the store as the post left it ([`left`]).
fn receipt<E: Schema>(
    dag: &Dag<E>,
    outcome: &crate::sync::Outcome,
    (key, since, frontiers): (&str, &Since, &Frontiers),
) -> Answered<ReceiptPayload> {
    let lacking =
        part("frontier", || frontiers.answer(key, since, dag)).map_err(StoreError::from)?;
    let read = since_read(since, lacking.reached());
    said_refusals(key, outcome);
    let posted = outcome
        .taken
        .iter()
        .map(|(name, _)| name)
        .chain(&outcome.already)
        .copied();
    let frontier =
        frontier_of(&part("frontier", || lacking.record_with(posted)).map_err(StoreError::from)?);
    Ok(ReceiptPayload {
        since: read,
        frontier,
        heads: dag.tips().iter().map(|h| h.to_hex()).collect(),
        adopted: outcome
            .taken
            .iter()
            .map(|(name, _)| name.to_hex())
            .collect(),
        already: outcome.already.iter().map(|name| name.to_hex()).collect(),
        refused: outcome
            .refused
            .iter()
            .map(|refused| RefusedObject {
                hash: refused
                    .name
                    .as_ref()
                    .map_or_else(String::new, |name| name.to_hex()),
                reason: refused.reason.said(),
                kind: refused.reason.kind(),
            })
            .collect(),
    })
}

/// `GET /api/about`: the release this binary runs and the todos it completed; `dev` unstamped.
pub fn about(
    released: Option<&Released>,
    build: &str,
    plan_store: Option<&ChainName>,
    set: &ChainSet<'_>,
) -> Answered<AboutPayload> {
    let completes = released.map_or(&[][..], |r| r.completes.as_slice());
    let mut held = match plan_store {
        Some(store) => held_todos(store, set, completes)?.unwrap_or_default(),
        None => std::collections::BTreeMap::new(),
    };
    Ok(AboutPayload {
        version: released.map_or_else(|| "dev".to_owned(), |r| r.version.to_string()),
        build: build.to_owned(),
        completes: completes
            .iter()
            .map(|todo| Shipped {
                todo: todo.as_str().to_owned(),
                held: held.remove(todo.as_str()),
            })
            .collect(),
    })
}

/// Each of `todos` as the plan store `name` reads it now; `None` where the set lacks it.
fn held_todos(
    name: &ChainName,
    set: &ChainSet<'_>,
    todos: &[TodoId],
) -> Answered<Option<std::collections::BTreeMap<String, HeldTodo>>> {
    match set.held(name) {
        Ok(_) => {}
        Err(NotAMember::Absent(_)) => return Ok(None),
        Err(failure) => return Err(not_a_member(failure)),
    }
    let (by_hash, _, rows) = rows(set, name)?;
    let wanted: std::collections::BTreeSet<&str> = todos.iter().map(TodoId::as_str).collect();
    Ok(Some(
        rows.iter()
            .filter(|entry| wanted.contains(entry.key.as_str()))
            .map(|entry| {
                let title = view::content_of(entry, &by_hash).map_or_else(
                    || entry.key.as_str().to_owned(),
                    |record| suzatary_base::escape::markup_text(record.payload.body.as_str()),
                );
                (
                    entry.key.as_str().to_owned(),
                    HeldTodo {
                        row: view::neighbour(entry, &rows.levels),
                        title,
                    },
                )
            })
            .collect(),
    ))
}

/// `GET …/prices`: each open todo of `name` that the plan of its store prices, as the one list
/// prices it, and what each does for its goals. A missed todo is sent as missed.
pub fn prices(name: &ChainName, zone: Zone, set: &ChainSet<'_>) -> Answered<wire::PricesPayload> {
    let entries = set.entries(name).map_err(not_a_member)?;
    let now = set.instant();
    let (priced, works) = match set.env(name).map_err(not_a_member)? {
        Some(env) => {
            let rows = priced::Rows::new(&entries, &env);
            let moment = Moment { at: set.at(), zone };
            (priced::prices(&rows, now), rows.works(moment))
        }
        None => (BTreeMap::new(), BTreeMap::new()),
    };
    Ok(wire::PricesPayload {
        at: fpl::iso(now),
        works: works
            .into_iter()
            .map(|(todo, works)| wire::Works {
                todo: todo.as_str().to_owned(),
                works,
            })
            .collect(),
        prices: priced
            .into_iter()
            .map(|(todo, priced)| wire::Priced {
                todo: todo.as_str().to_owned(),
                price: match priced.price {
                    priced::Price::Open(price) => wire::Price::Open { price },
                    priced::Price::Missed => wire::Price::Missed,
                },
                moves: priced
                    .moves
                    .iter()
                    .map(|situation| situation.as_str().to_owned())
                    .collect(),
            })
            .collect(),
    })
}

/// `GET /api/releases`: `plan`'s releases as `set` reads the plan store `name`.
pub fn releases(
    name: &ChainName,
    plan: &Plan,
    set: &ChainSet<'_>,
) -> Answered<wire::ReleasesPayload> {
    let held = set.held(name).map_err(not_a_member)?;
    let current = Believed::of(held.sides, set.at(), held.untrusted)
        .map_err(|e| Refusal::internal(e.to_string()))?
        .specs;
    let reading = Reading::of(
        plan,
        binding(&held.sides.0, held.untrusted),
        set.at(),
        &current,
    );
    let todos: Vec<TodoId> = reading
        .releases
        .iter()
        .flat_map(|release| {
            std::iter::once(release.todo.clone())
                .chain(release.items.iter().map(|item| item.todo.clone()))
        })
        .collect();
    let by_id = held_todos(name, set, &todos)?.unwrap_or_default();
    let held_todo = |todo: &TodoId| by_id.get(todo.as_str()).cloned();
    Ok(wire::ReleasesPayload {
        chain: name.as_str().to_owned(),
        reads: reading.counted.to_string(),
        releases: reading
            .releases
            .iter()
            .map(|release| wire::ReleaseRow {
                todo: release.todo.as_str().to_owned(),
                held: held_todo(&release.todo),
                version: release.version.to_string(),
                lot: release.lot,
                place: release.place,
                items: release
                    .items
                    .iter()
                    .map(|item| wire::ReleaseItem {
                        todo: item.todo.as_str().to_owned(),
                        held: held_todo(&item.todo),
                        lot: item.lot,
                        named: item.named,
                    })
                    .collect(),
            })
            .collect(),
    })
}

/// `GET /api/<chain>/me`: the login and the name it writes under on `chain`; `null` for a viewer,
/// and on a public chain for an actor with no public name there.
#[must_use]
pub fn me(
    deployment: &Deployment,
    chain: &ChainPolicy,
    admitted: &signatures::Admitted,
) -> wire::MePayload {
    let login = admitted.login();
    wire::MePayload {
        login: login.map_or_else(String::new, |login| login.as_str().to_owned()),
        actor: login
            .and_then(|login| deployment.actor_of(login))
            .and_then(|actor| chain.named(actor).ok())
            .filter(|actor| chain.roster.contains(actor))
            .map(|actor| actor.as_str().to_owned()),
        chains: deployment
            .chains
            .names()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        zone: deployment.zone.name().to_owned(),
    }
}

/// A todo id off the wire, checked before it touches a path: `..` is a perfectly good string.
pub(crate) fn todo_id(value: &str) -> Result<&str, Refusal> {
    static TODO_ID: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"\A[a-z0-9_-]+\z").expect("a literal pattern")
    });
    if TODO_ID.is_match(value) {
        Ok(value)
    } else {
        Err(Refusal::bad_request(format!(
            "a todo id is [a-z0-9_-]+, got {}",
            shown(value)
        )))
    }
}

/// `GET /api/overview`: what is connected, by group, and what the box's registers say of it.
#[must_use]
pub fn overview(
    declared: &overview::Declared<'_>,
    asked: &overview::Asked,
    registers: overview::Registers<'_>,
    asking: &[overview::Asking],
) -> Overview {
    overview::overview(declared, &asked.observed(registers)).wire(
        &declared.settables.names(),
        declared.release,
        asking,
        suzatary_base::conversation_id::SETUP.as_str().to_owned(),
        connect::offered(declared.release, declared.plugins, declared.sender)
            .into_iter()
            .map(|template| Offer {
                template: template.id.as_str().to_owned(),
                group: template.group,
                title: template.title.into_owned(),
            })
            .collect(),
    )
}

/// Every reading of the lines a prune must leave as it was, each printed: every conversation as
/// the box reads it, the lines' whole skeleton read from nothing with books of its own at `at`,
/// and every line's content answer, asked as a device asks ([`asks`]).
pub fn lines_readings(
    conversations: conversations::Conversations<'_>,
    at: prodrome_data::literal::Datetime,
) -> Answered<[(&'static str, String); 3]> {
    let lines = conversations::list(conversations)?;
    let (epochs, frontiers) = (Epochs::remembered(), Frontiers::remembered(frontier::KEPT));
    let skeleton = lines_skeleton(
        conversations,
        &Since::Nothing,
        Books {
            epochs: &epochs,
            frontiers: &frontiers,
        },
        at,
        Cut::Whole,
    )?;
    let mut content = Vec::new();
    let nodes = skeleton
        .nodes
        .iter()
        .map(|node| (node.hash.as_str(), node.size));
    for names in asks(nodes) {
        let hashes = crate::query::Hashes::parse(Some(&names.join(",")))?;
        content.push(lines_content(conversations, &hashes)?);
    }
    let json = |value: Result<String, serde_json::Error>| {
        value.map_err(|failed| Refusal::internal(failed.to_string()))
    };
    Ok([
        ("lines", format!("{lines:?}")),
        ("skeleton", json(serde_json::to_string(&skeleton))?),
        ("content", json(serde_json::to_string(&content))?),
    ])
}

/// Logs a post that had objects refused, once, with each distinct kind and sentence the box answers
/// with and never an object: a refusal inside a receipt reaches the page alone, and a page keeps
/// the write unsent and says it once.
fn said_refusals(key: &str, outcome: &crate::sync::Outcome) {
    let reasons: std::collections::BTreeSet<String> = outcome
        .refused
        .iter()
        .map(|refused| format!("{:?}: {}", refused.reason.kind(), refused.reason.said()))
        .collect();
    if !reasons.is_empty() {
        tracing::warn!(
            "{key}: refused {} objects of a post that took {}: {}",
            outcome.refused.len(),
            outcome.taken.len(),
            reasons.into_iter().collect::<Vec<_>>().join("; ")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use suzatary_connect::secrets::SecretState;

    /// A value the fake's store reads as locked.
    const LOCKED: &str = "<the store is locked>";

    /// A fake `Secrets` holding real-shaped values, so a leak would show.
    struct FakeSecrets {
        values: BTreeMap<String, String>,
        grants: BTreeMap<String, suzatary_connect::secrets::MailGrants>,
    }

    impl suzatary_connect::secrets::Secrets for FakeSecrets {
        fn secret_state(&self, settable: &suzatary_connect::settings::Settable) -> SecretState {
            match self.values.get(settable.name()).map(String::as_str) {
                Some(LOCKED) => SecretState::Locked,
                Some(_) => SecretState::Set,
                None => SecretState::Missing,
            }
        }

        fn mail_grants(
            &self,
            account: &suzatary_mail::mail::account::MailAccount,
        ) -> suzatary_connect::secrets::MailGrants {
            self.grants
                .get(account.email.as_str())
                .cloned()
                .unwrap_or_default()
        }
    }

    #[test]
    fn a_message_id_excludes_what_notmuchs_query_language_reads_as_syntax() {
        assert!(check_mail_id("CAB+abc123@mail.example.test").is_ok());
        assert!(check_mail_id("a1b2c3d4e5f6").is_ok());
        for bad in [
            "ab",
            "has space",
            "has\"quote",
            "has(paren",
            "star*",
            "colon:here",
        ] {
            assert!(check_mail_id(bad).is_err(), "{bad} should be refused");
        }
        assert!(check_mail_id(&"x".repeat(321)).is_err());
    }

    #[test]
    fn a_conversation_id_is_lowercase_hexadecimal() {
        assert!(check_thread_id("0000000012ab34cd").is_ok());
        for bad in ["", "abc", "ABCDEF01", "zzzz", &"a".repeat(33)] {
            assert!(check_thread_id(bad).is_err(), "{bad} should be refused");
        }
        assert_eq!(
            check_thread_id("nope").unwrap_err().message(),
            "a conversation id is hexadecimal, got 'nope'"
        );
    }

    /// Counts the lookups it does not answer.
    struct Counting<'a>(
        &'a dyn suzatary_connect::secrets::Secrets,
        std::sync::atomic::AtomicUsize,
    );

    impl suzatary_connect::secrets::Secrets for Counting<'_> {
        fn secret_state(&self, settable: &suzatary_connect::settings::Settable) -> SecretState {
            let state = self.0.secret_state(settable);
            if matches!(state, SecretState::Locked | SecretState::Failed) {
                self.1.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
            state
        }

        fn mail_grants(
            &self,
            account: &suzatary_mail::mail::account::MailAccount,
        ) -> suzatary_connect::secrets::MailGrants {
            self.0.mail_grants(account)
        }
    }

    /// A value that looks leaked, so a leak would show.
    const LEAKED: &str = "sk-do-not-print-this-key";

    struct Instance {
        deployment: Deployment,
        settables: suzatary_connect::settings::Settables,
        accounts: suzatary_mail::mail::account::Roster,
        jobs: Vec<suzatary_cards::settings::overview::ModelJob>,
        plugins: Vec<suzatary_services::plugin::Manifest>,
        build: suzatary_cards::settings::overview::Build,
    }

    impl Instance {
        fn new() -> Self {
            let plugins = vec![suzatary_cards::settings::overview::calendar()];
            let account = |email: &str, sync| suzatary_mail::mail::account::MailAccount {
                email: suzatary_mail::mail::account_email::AccountEmail::new(email)
                    .expect("a lower-case address"),
                subdir: email.replace(['@', '.'], "-"),
                sync,
            };
            let plugged = suzatary_mail::mail::account::Sync::Plugin(
                suzatary_mail::mail::account::ByPlugin {
                    plugin: "microsoft".to_owned(),
                    inbox_folders: suzatary_mail::mail::folders::Folders::inbox(),
                    kept_folders: Vec::new(),
                },
            );
            let proton =
                suzatary_mail::mail::account::Sync::Proton(suzatary_mail::mail::account::Proton {
                    channel: "proton".to_owned(),
                    smtp_user: "ada@example.test".to_owned(),
                    send_addresses: vec!["ada@example.test".to_owned()],
                    inbox_folders: suzatary_mail::mail::folders::Folders::inbox(),
                });
            let chain = ChainPolicy {
                name: suzatary_base::chains::ChainName::new("life").expect("a slug"),
                untrusted: Untrusted::of([
                    prodrome_data::event::Actor::new("triage").expect("an actor")
                ]),
                roster: ["ada", "triage"]
                    .map(|name| prodrome_data::event::Actor::new(name).expect("an actor"))
                    .into_iter()
                    .collect(),
                root: suzatary_connect::cast::keys::root(),
                naming: suzatary_base::chains::Naming::AsActs,
            };
            Self {
                deployment: Deployment {
                    viewers: std::collections::BTreeSet::new(),
                    actors: BTreeMap::new(),
                    chains: suzatary_base::chains::Chains::of(vec![chain]).expect("one chain"),
                    app_url: "https://example.test".to_owned(),
                    coding: None,
                    upkeep: None,
                    zone: suzatary_base::zone::Zone::UTC,
                },
                settables: suzatary_connect::settings::Settables::derive(
                    suzatary_connect::settings::MODEL_TOKEN,
                    None,
                    &plugins,
                ),
                accounts: suzatary_mail::mail::account::Roster::new(vec![
                    account("ada@example.test", proton),
                    account("ada@university.example", plugged),
                ])
                .expect("a roster"),
                jobs: vec![suzatary_cards::settings::overview::ModelJob {
                    label: "Chat".to_owned(),
                    detail: "Chat, reviews and titles run a-model.".to_owned(),
                    calls: suzatary_cards::settings::overview::Calls::Recorded {
                        key: "a-cli/a-model".to_owned(),
                        credential: suzatary_connect::settings::MODEL_TOKEN.to_owned(),
                    },
                }],
                plugins,
                build: suzatary_cards::settings::overview::Build {
                    version: "dev".to_owned(),
                    revision: "dev".to_owned(),
                    completed: Vec::new(),
                },
            }
        }

        fn overview(&self, secrets: &dyn suzatary_connect::secrets::Secrets) -> Overview {
            let declared = suzatary_cards::settings::overview::Declared {
                deployment: &self.deployment,
                settables: &self.settables,
                accounts: self.accounts.accounts(),
                jobs: &self.jobs,
                plugins: &self.plugins,
                drive: &[],
                sender: None,
                storage: &suzatary_cards::settings::overview::Storage {
                    root: "/srv/data".to_owned(),
                    pushed: suzatary_connect::settings::remote::Remote::parse(
                        "git@example.test:ada/data.git",
                    )
                    .map_or(
                        suzatary_connect::settings::remote::Pushed::Nowhere,
                        suzatary_connect::settings::remote::Pushed::To,
                    ),
                },
                build: &self.build,
                reach: &suzatary_connect::connect::PLAIN,
                release: suzatary_services::plugin::Release::none(),
            };
            let calendar = BTreeMap::from([(
                suzatary_health::health::plugin::PluginName::parse("ics").expect("a name"),
                suzatary_cards::settings::overview::Store::Calendar,
            )]);
            overview(
                &declared,
                &suzatary_cards::settings::overview::Asked::of(
                    secrets,
                    &self.settables,
                    self.accounts.accounts(),
                ),
                suzatary_cards::settings::overview::Registers {
                    health: &suzatary_health::health::Healths::default(),
                    answered: &suzatary_health::health::Healths::default(),
                    plugins: &calendar,
                    pushes: None,
                },
                &[],
            )
        }
    }

    fn holding(names: &[&str]) -> FakeSecrets {
        FakeSecrets {
            values: names
                .iter()
                .map(|name| ((*name).to_owned(), LEAKED.to_owned()))
                .collect(),
            grants: BTreeMap::new(),
        }
    }

    fn group(
        page: &Overview,
        which: suzatary_connect::connect::Group,
    ) -> &[suzatary_cards::wire::cards::OverviewLine] {
        &page
            .groups
            .iter()
            .find(|group| group.group == which)
            .expect("every group is listed")
            .lines
    }

    /// A store that cannot answer is waited on once however many names are declared, and a line
    /// it reaches reads as unknown, never as missing.
    #[test]
    fn a_locked_store_is_asked_once_and_never_reads_as_unset() {
        let instance = Instance::new();
        let locked = FakeSecrets {
            values: instance
                .settables
                .names()
                .into_iter()
                .map(|name| (name.to_owned(), LOCKED.to_owned()))
                .collect(),
            grants: BTreeMap::new(),
        };
        let counting = Counting(&locked, std::sync::atomic::AtomicUsize::new(0));
        let page = instance.overview(&counting);
        assert_eq!(counting.1.load(std::sync::atomic::Ordering::SeqCst), 1);
        let models = group(&page, suzatary_connect::connect::Group::Models);
        let chat = models
            .iter()
            .find(|line| line.key == "job:Chat")
            .expect("the model's line");
        assert_eq!(chat.standing, suzatary_connect::connect::Standing::Locked);
    }

    /// No resolved value, and no secret's stored name, is drawn: names travel only where a card
    /// is matched.
    #[test]
    fn the_overview_never_carries_a_secret_value_and_draws_no_name() {
        let instance = Instance::new();
        let names = instance.settables.names();
        let page = instance.overview(&holding(&names));
        let json = serde_json::to_string(&page).expect("an overview serialises");
        assert!(!json.contains(LEAKED), "a value leaked: {json}");
        for name in &names {
            assert!(!json.contains(name), "{name} is on the wire: {json}");
        }
    }
}
