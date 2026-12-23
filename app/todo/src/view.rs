//! The chain projected onto the wire: conversion only, every number from `prodrome_reading`.
//!
//! `rich` travels beside the source, never instead, and is `null` when uncompiled or untrusted.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use chrono::Duration;
use prodrome_dag::policy::Policy as _;
use prodrome_dag::registers::Genesis;
use prodrome_data::event::{Hash, TodoId, parents_of};
use prodrome_data::literal::{Value, print_literal};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl;
use prodrome_reading::view::{self as reading, Standing};
use prodrome_term::fpl::Env;
use prodrome_term::term::{KernelF, Term, TermF};
use prodrome_todo::group::{Group, Referent};
use prodrome_todo::todo::{Kind as Written, Write};
use regex::Regex;
use suzatary_record::record::{Authored, Entry, Envelope, Node, TodoEvent, todo_event};

use crate::calibration::{self, Change};
use crate::one_store;
use crate::render::Render;
use crate::wire::todo as wire;
use prodrome_todo::event::Effects;
use suzatary_base::capability::Datetime;
use suzatary_base::escape::{Escaped, escape_markup};
use suzatary_base::opaque::Opaque;
use suzatary_base::tree::{
    self, Above, Classifier, Kind, Member, Members, Place, Sections, Segment, Tree,
};
use suzatary_record::context::Reaching;
use suzatary_record::moves::moves_of;
use suzatary_signatures::believed::one_outcome;
use suzatary_signatures::chain_set::Levels;

/// Whether a row's content is still its untrusted writer's: authored by an actor the policy does
/// not confirm and never re-authored by one it does.
#[must_use]
pub fn provisional_content(entry: &Entry) -> bool {
    matches!(
        entry.confidence,
        prodrome_reading::view::Confidence::Provisional(
            prodrome_reading::view::Provisional::Content
                | prodrome_reading::view::Provisional::ClaimedAndContent
        )
    )
}

/// One stored object on the wire: an event with its todo, writer and instant, or an envelope that
/// claims none of them.
#[must_use]
pub fn link(name: &Hash, envelope: &Envelope) -> wire::Link {
    wire::Link {
        hash: name.to_hex(),
        parents: parents_of(envelope).iter().map(|p| p.to_hex()).collect(),
        literal: prodrome_data::event::canonical_envelope(envelope),
        holds: match todo_event(envelope) {
            None => wire::Holds::Envelope {
                kind: envelope_kind(envelope).to_owned(),
            },
            Some(event) => wire::Holds::Event {
                kind: event.kind_name().to_owned(),
                todo: event.todo().as_str().to_owned(),
                actor: event.actor().as_str().to_owned(),
                at: fpl::iso(fpl::instant_of(event.at())),
                note: note_of(event),
                reverses: wire::Reverses::from(crate::authoring::Reversal::of_note(&note_of(
                    event,
                ))),
            },
        },
    }
}

fn note_of(event: &TodoEvent) -> String {
    match event {
        TodoEvent::Created(e) => e.note.clone(),
        TodoEvent::Completed(e)
        | TodoEvent::Cancelled(e)
        | TodoEvent::Reopened(e)
        | TodoEvent::Tended(e) => e.note.clone(),
        TodoEvent::SpecRevised(e) => e.note.clone(),
        TodoEvent::EffectsRevised(e) => e.note.clone(),
        TodoEvent::EntryRevised(e) => e.note.clone(),
        TodoEvent::Authored(e) => e.payload.note.clone(),
    }
}

fn envelope_kind(envelope: &Envelope) -> &'static str {
    envelope.name()
}

/// The events of these nodes, in their order, without the merges that carry none.
#[must_use]
pub fn events_of(nodes: &[Node]) -> Vec<TodoEvent> {
    nodes
        .iter()
        .filter_map(|node| node.event().cloned())
        .collect()
}

/// One todo's own events beside their hashes, as undo and redo read them: causal, and among
/// writes nothing orders by the instant stamped, then the name.
///
/// Never panics: ancestry is acyclic, so some write always waits on nothing.
#[must_use]
pub fn stream_of(nodes: &[Node], todo: &str) -> Vec<(Hash, TodoEvent)> {
    let parents: BTreeMap<&Hash, &[Hash]> = nodes
        .iter()
        .map(|node| (node.name(), node.parents()))
        .collect();
    let mine: Vec<(&Hash, &TodoEvent)> = nodes
        .iter()
        .filter_map(|node| {
            let event = node.event()?;
            (event.todo().as_str() == todo).then_some((node.name(), event))
        })
        .collect();
    let below = |name: &Hash| -> BTreeSet<&Hash> {
        let mut seen = BTreeSet::new();
        let mut pending: Vec<&Hash> = parents.get(name).into_iter().copied().flatten().collect();
        while let Some(next) = pending.pop() {
            if seen.insert(next) {
                pending.extend(parents.get(next).into_iter().copied().flatten());
            }
        }
        seen
    };
    let mut waiting: Vec<(BTreeSet<&Hash>, &Hash, &TodoEvent)> = mine
        .iter()
        .map(|(name, event)| {
            let before: BTreeSet<&Hash> = below(name)
                .into_iter()
                .filter(|earlier| mine.iter().any(|(held, _)| held == earlier))
                .collect();
            (before, *name, *event)
        })
        .collect();
    let mut out = Vec::with_capacity(waiting.len());
    while !waiting.is_empty() {
        let next = waiting
            .iter()
            .enumerate()
            .filter(|(_, (before, _, _))| before.is_empty())
            .min_by_key(|(_, (_, name, event))| (event.at(), *name))
            .map(|(at, _)| at)
            .expect("ancestry is acyclic");
        let (_, name, event) = waiting.remove(next);
        for (before, _, _) in &mut waiting {
            before.remove(name);
        }
        out.push((*name, event.clone()));
    }
    out
}

/// Rendered means confirmed: an untrusted actor's content is served as source.
#[must_use]
pub fn renders(record: &Authored, untrusted: &Untrusted) -> bool {
    !untrusted.actors().contains(&record.actor)
}

/// Each present field as the typst markup it renders: the record's markup fields as stored
/// (`Record::markup`), the waiting-on and the rationale escaped as data.
#[must_use]
pub fn rich_sources(record: &Authored) -> Vec<(&'static str, Escaped)> {
    let payload = &record.payload;
    let markup = payload
        .markup()
        .map(|(field, source)| (field, Escaped::from_chain(source.as_str().to_owned())));
    let data = [
        (
            "waiting_on",
            escape_markup(&string_text(payload.waiting_on.as_str())),
        ),
        ("rationale", escape_markup(&payload.rationale.join(" "))),
    ];
    markup
        .into_iter()
        .chain(data)
        .filter(|(_, source)| !source.as_str().is_empty())
        .collect()
}

/// Typst string source as the prose it stands for, undoing only `\\` and `\"`.
///
/// Lenient where [`suzatary_base::escape::unescape_string`] is strict, since stored records predate it.
#[must_use]
pub fn string_text(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && matches!(chars.peek(), Some('\\' | '"')) {
            if let Some(escaped) = chars.next() {
                out.push(escaped);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Every trusted markup fragment worth compiling, for a warm.
#[must_use]
pub fn renderable<'a>(
    records: impl IntoIterator<Item = &'a Authored>,
    untrusted: &Untrusted,
) -> Vec<Escaped> {
    records
        .into_iter()
        .filter(|record| renders(record, untrusted))
        .flat_map(|record| rich_sources(record).into_iter().map(|(_, source)| source))
        .collect()
}

/// The four fields as typst's HTML, `None` for any absent, uncompiled or untrusted one.
fn rich<R: Render + ?Sized>(render: &R, record: &Authored, untrusted: &Untrusted) -> wire::Rich {
    if !renders(record, untrusted) {
        return wire::Rich {
            body: None,
            detail: None,
            rationale: None,
            waiting_on: None,
            keys: wire::RichKeys {
                body: None,
                detail: None,
                rationale: None,
                waiting_on: None,
            },
        };
    }
    let sources = rich_sources(record);
    let source = |name: &str| {
        sources
            .iter()
            .find(|(field, _)| *field == name)
            .map(|(_, source)| source)
    };
    let found = |name: &str| {
        source(name)
            .and_then(|source| render.cached(source))
            .map(|html| html.as_str().to_owned())
    };
    let key = |name: &str| {
        source(name).and_then(|source| {
            crate::rendering::MARKUP
                .key(&crate::rendering::Markup {
                    source: source.clone(),
                })
                .ok()
        })
    };
    wire::Rich {
        body: found("body"),
        detail: found("detail"),
        rationale: found("rationale"),
        waiting_on: found("waiting_on"),
        keys: wire::RichKeys {
            body: key("body"),
            detail: key("detail"),
            rationale: key("rationale"),
            waiting_on: key("waiting_on"),
        },
    }
}

pub fn authored<R: Render + ?Sized>(
    render: &R,
    record: &Authored,
    spec: Option<&Term>,
    untrusted: &Untrusted,
) -> wire::Authored {
    wire::Authored {
        rich: rich(render, record, untrusted),
        block: wire::Block::of(record.payload.kind.as_str()),
        created: fpl::instant_of(record.payload.created).date().to_string(),
        body: record.payload.body.as_str().to_owned(),
        text: suzatary_base::escape::markup_text(record.payload.body.as_str()),
        detail: record.payload.detail.as_str().to_owned(),
        waiting_on: record.payload.waiting_on.as_str().to_owned(),
        rationale: record.payload.rationale.clone(),
        spec: spec.map(|term| Opaque(suzatary_base::term_json::to_json(term))),
        actor: record.actor.as_str().to_owned(),
        at: fpl::iso(fpl::instant_of(record.at)),
        source: record
            .payload
            .source
            .as_ref()
            .map(|source| wire::AuthoredSource {
                sender: source.sender.as_str().to_owned(),
                subject: source.subject.as_str().to_owned(),
                date: fpl::instant_of(source.date).date().to_string(),
                hash: source.hash.as_str().to_owned(),
                thread_id: source.thread_id.as_str().to_owned(),
                message_id: source.message_id.as_str().to_owned(),
            }),
        subtodos: record
            .payload
            .subtodos
            .iter()
            .map(|sub| suzatary_record::wire::record::SubTodo {
                body: sub.body.as_str().to_owned(),
                done: sub.done,
            })
            .collect(),
    }
}

/// Whether the piece of `term` in force at `now` holds a `Recur` over `todo`'s own tendings.
#[must_use]
pub(crate) fn recurs(term: &Term, todo: &str, now: fpl::Instant) -> bool {
    match term.out() {
        TermF::Kernel(KernelF::Recur { todo: tended, .. }) if tended == todo => true,
        TermF::Kernel(KernelF::Piecewise(schedule)) => recurs(schedule.at(now), todo, now),
        node => node
            .children()
            .into_iter()
            .any(|child| recurs(child, todo, now)),
    }
}

/// The prodrome a row's references are named from: its own, or its chain's `home` for a row of
/// the legacy chain, which the chain set keys by the chain's home.
#[must_use]
pub(crate) fn home_of(entry: &Entry, home: Option<&Hash>) -> Genesis {
    entry.genesis.or_else(|| home.copied())
}

/// The loop the row is on at its instant, named from `home` ([`home_of`]).
#[must_use]
pub(crate) fn on_loop(entry: &Entry, home: &Genesis) -> Option<wire::Loop> {
    entry
        .loop_path()
        .map(|path| wire::Loop::of(reading::Loop { path, home }))
}

/// Why the row does not link at its instant, in the library's words, named from `home`
/// ([`home_of`]); `""` where it links.
#[must_use]
pub(crate) fn unlinked(entry: &Entry, home: &Genesis) -> String {
    match entry.price.standing() {
        Standing::Unknown(nodes) => suzatary_signatures::believed::unlinked(nodes, home),
        Standing::Value(_) | Standing::OnLoop(_) => String::new(),
    }
}

/// One todo as the folds see it, its content looked up by name among the caller's objects;
/// `levels` are its chain's.
pub fn entry<R: Render + ?Sized>(
    render: &R,
    entry: &Entry,
    levels: &Levels,
    by_hash: &BTreeMap<Hash, &Envelope>,
    untrusted: &Untrusted,
    now: Datetime,
    noted: Vec<Reaching>,
) -> wire::Entry {
    let spec = spec_of(entry, by_hash, untrusted, fpl::instant_of(now));
    wire::Entry {
        todo: entry.key.as_str().to_owned(),
        state: wire::EntryState::from(one_outcome(entry.outcome())),
        states: entry
            .outcome()
            .iter()
            .map(|outcome| wire::EntryState::from(*outcome))
            .collect(),
        at: entry.at(),
        claimed: wire::ClaimedState::from(
            entry
                .claim
                .as_ref()
                .and_then(|claim| one_outcome(&claim.outcome)),
        ),
        value: wire::Fulfillment::of(levels.value(entry)),
        on_loop: on_loop(entry, &home_of(entry, levels.home.as_ref())),
        unlinked: unlinked(entry, &home_of(entry, levels.home.as_ref())),
        recurring: recurs(entry.spec(), entry.key.as_str(), fpl::instant_of(now)),
        unconfirmed: entry.confidence.is_provisional(),
        moves: moves_of(entry)
            .iter()
            .map(|situation| situation.as_str().to_owned())
            .collect(),
        conflicts: entry
            .conflicts
            .iter()
            .map(|(kind, names)| {
                (
                    kind.as_str().to_owned(),
                    names.iter().map(|n| n.to_hex()).collect(),
                )
            })
            .collect(),
        authored: content_of(entry, by_hash)
            .map(|record| authored(render, record, spec, untrusted)),
        candidates: if entry.content().len() > 1 {
            candidates_of(entry, by_hash)
                .into_iter()
                .map(|record| authored(render, record, spec, untrusted))
                .collect()
        } else {
            Vec::new()
        },
        stream: entry.stream.iter().map(|name| name.to_hex()).collect(),
        noted,
    }
}

/// The content record a single-record reading shows: the entry's first candidate (see
/// [`suzatary_signatures::believed::Believed`]), out of the objects the caller holds.
#[must_use]
pub fn content_of<'a>(
    entry: &Entry,
    by_hash: &'a BTreeMap<Hash, &'a Envelope>,
) -> Option<&'a Authored> {
    candidates_of(entry, by_hash).into_iter().next()
}

/// The term `name` writes to its todo's spec register, `None` where it writes none or only claims.
fn spec_written<'a>(
    name: &Hash,
    by_hash: &BTreeMap<Hash, &'a Envelope>,
    untrusted: &Untrusted,
) -> Option<&'a Term> {
    let event = todo_event(by_hash.get(name)?)?;
    if !untrusted.standing(name, event).binds() {
        return None;
    }
    Write::of(event).find_map(|write| {
        if let Write::Spec(term) = write {
            Some(term)
        } else {
            None
        }
    })
}

/// What the spec register of `entry` holds at `now`, for a resolved todo too, whose function is
/// flat. Of two writes apart it is the one of the least name; `Entry::conflicts` says there are two.
fn spec_of<'a>(
    entry: &Entry,
    by_hash: &BTreeMap<Hash, &'a Envelope>,
    untrusted: &Untrusted,
    now: fpl::Instant,
) -> Option<&'a Term> {
    if let Some(apart) = entry.conflicts.get(&Written::Spec) {
        return apart
            .iter()
            .min()
            .and_then(|name| spec_written(name, by_hash, untrusted));
    }
    entry
        .stream
        .iter()
        .rev()
        .filter(|name| {
            by_hash
                .get(name)
                .and_then(|envelope| todo_event(envelope))
                .is_some_and(|event| fpl::instant_of(event.at()) <= now)
        })
        .find_map(|name| spec_written(name, by_hash, untrusted))
}

#[must_use]
pub(crate) fn candidates_of<'a>(
    entry: &Entry,
    by_hash: &'a BTreeMap<Hash, &'a Envelope>,
) -> Vec<&'a Authored> {
    entry
        .content()
        .iter()
        .filter_map(|name| match todo_event(by_hash.get(name)?)? {
            TodoEvent::Authored(record) => Some(record.as_ref()),
            _ => None,
        })
        .collect()
}

#[must_use]
pub fn neighbour(entry: &Entry, levels: &Levels) -> wire::Neighbour {
    wire::Neighbour {
        todo: entry.key.as_str().to_owned(),
        state: wire::EntryState::from(one_outcome(entry.outcome())),
        value: wire::Fulfillment::of(levels.value(entry)),
        on_loop: on_loop(entry, &home_of(entry, levels.home.as_ref())),
        unlinked: unlinked(entry, &home_of(entry, levels.home.as_ref())),
        unconfirmed: entry.confidence.is_provisional(),
    }
}

/// The one explicit way a todo names another.
static TODO_LINK: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| {
    Regex::new(r#"#link\("todo:([A-Za-z0-9_-]+)"\)"#).expect("a literal pattern")
});

/// Ids shorter than this are not matched as mentions; they are words.
const MIN_MENTION: usize = 8;

/// Which todos each todo refers to, by `#link("todo:<id>")` or by spelling another's id.
pub fn references(
    entries: &[Entry],
    by_hash: &BTreeMap<Hash, &Envelope>,
) -> Result<BTreeMap<String, Vec<String>>, regex::Error> {
    let ids: BTreeSet<&str> = entries.iter().map(|e| e.key.as_str()).collect();
    let mut long: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| id.len() >= MIN_MENTION)
        .collect();
    long.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
    let mention = if long.is_empty() {
        None
    } else {
        let alternation = long
            .iter()
            .map(|id| regex::escape(id))
            .collect::<Vec<_>>()
            .join("|");
        Some(Regex::new(&format!(
            r"(?:^|[^A-Za-z0-9_])({alternation})(?:$|[^A-Za-z0-9_])"
        ))?)
    };
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in entries {
        let Some(record) = content_of(entry, by_hash) else {
            continue;
        };
        let text = [
            record.payload.body.as_str(),
            record.payload.detail.as_str(),
            record.payload.waiting_on.as_str(),
        ]
        .into_iter()
        .map(str::to_owned)
        .chain(record.payload.rationale.iter().cloned())
        .collect::<Vec<_>>()
        .join("\n");
        let mine = entry.key.as_str();
        let mut found: Vec<String> = Vec::new();
        for caught in TODO_LINK.captures_iter(&text) {
            let named = &caught[1];
            if ids.contains(named) && named != mine && !found.iter().any(|f| f == named) {
                found.push(named.to_owned());
            }
        }
        if let Some(pattern) = mention.as_ref() {
            // No lookaround, so the scan resumes just past each id to catch shared separators.
            let mut from = 0usize;
            while let Some(id) = pattern
                .captures_at(&text, from)
                .and_then(|caught| caught.get(1))
            {
                let other = id.as_str();
                if other != mine && !found.iter().any(|f| f == other) {
                    found.push(other.to_owned());
                }
                from = next_boundary(&text, id.end());
            }
        }
        if !found.is_empty() {
            out.insert(mine.to_owned(), found);
        }
    }
    Ok(out)
}

/// The next character boundary at or after `at`, so slicing never panics.
fn next_boundary(text: &str, at: usize) -> usize {
    let mut index = at.min(text.len());
    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

/// The inverse of [`references`].
#[must_use]
pub fn backlinks(refs: &BTreeMap<String, Vec<String>>) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (source, targets) in refs {
        for target in targets {
            out.entry(target.clone()).or_default().push(source.clone());
        }
    }
    for names in out.values_mut() {
        names.sort();
    }
    out
}

/// Fields hidden on a first record when they are empty.
const HIDDEN_WHEN_EMPTY: [&str; 8] = [
    "note",
    "notes",
    "subtodos",
    "rationale",
    "source",
    "detail",
    "waiting_on",
    "category",
];

/// Each content field as its canonical print, skipping the event's identity.
#[must_use]
pub(crate) fn prints(record: &Authored) -> Vec<(String, String)> {
    let Value::Call(call) = record.to_value() else {
        return Vec::new();
    };
    call.fields
        .into_iter()
        .filter(|(name, _)| !matches!(name.as_str(), "todo" | "at" | "actor"))
        .map(|(name, value)| (name, print_literal(&value)))
        .collect()
}

/// `record` with the term its todo's spec register held, which a record that writes none leaves.
#[must_use]
pub fn holding(record: &Authored, spec: Option<&Term>) -> Authored {
    let mut held = record.clone();
    held.payload.spec = spec.cloned().unwrap_or_else(fpl::mk_absent);
    held
}

/// What a step changed against the one before; a first hides the fields it left absent.
#[must_use]
fn authored_diff(step: &Step<'_>) -> Vec<wire::FieldChange> {
    let previous = step.previous;
    let before: BTreeMap<String, String> = previous
        .map(|record| prints(&holding(record, step.was)).into_iter().collect())
        .unwrap_or_default();
    prints(&holding(step.record, step.spec))
        .into_iter()
        .filter_map(|(name, after)| {
            let was = before.get(&name).cloned().unwrap_or_default();
            if was == after {
                return None;
            }
            if previous.is_none()
                && HIDDEN_WHEN_EMPTY.contains(&name.as_str())
                && matches!(after.as_str(), "''" | "()" | "None")
            {
                return None;
            }
            Some(wire::FieldChange {
                field: name,
                before: was,
                after,
            })
        })
        .collect()
}

/// Each `Authored` in a stream against the one before it, keyed by its own hash. Where the spec
/// of two groups differs in calibration, the changes follow the diff of the fields.
#[must_use]
pub fn diffs(
    stream: &[Hash],
    by_hash: &BTreeMap<Hash, &Envelope>,
    untrusted: &Untrusted,
    titled: &dyn Fn(&str) -> String,
) -> BTreeMap<String, Vec<wire::FieldChange>> {
    let mut out = BTreeMap::new();
    for step in authored_steps(stream, by_hash, untrusted) {
        let mut changes = authored_diff(&step);
        changes.extend(calibration(&step, titled, |_, _| true));
        out.insert(step.name.to_hex(), changes);
    }
    out
}

/// One `Authored` of a stream beside the one before it, with the term the spec register held
/// before it and after it.
struct Step<'a> {
    name: &'a Hash,
    previous: Option<&'a Authored>,
    was: Option<&'a Term>,
    record: &'a Authored,
    spec: Option<&'a Term>,
}

impl Step<'_> {
    /// The group the todo was and the group it is; `None` unless both are groups.
    fn calibrated(&self) -> Option<(Group, Group)> {
        Some((Group::of_term(self.was?)?, Group::of_term(self.spec?)?))
    }
}

fn authored_steps<'a>(
    stream: &'a [Hash],
    by_hash: &'a BTreeMap<Hash, &'a Envelope>,
    untrusted: &'a Untrusted,
) -> impl Iterator<Item = Step<'a>> {
    let mut previous: Option<&Authored> = None;
    let mut held: Option<&Term> = None;
    stream.iter().filter_map(move |name| {
        let was = held;
        held = spec_written(name, by_hash, untrusted).or(was);
        let TodoEvent::Authored(record) = by_hash.get(name).and_then(|e| todo_event(e))? else {
            return None;
        };
        Some(Step {
            name,
            previous: previous.replace(record),
            was,
            record,
            spec: held,
        })
    })
}

/// Whether `group` names `todo` as a member of its own store.
fn names(group: &Group, todo: &str) -> bool {
    group
        .edges()
        .iter()
        .any(|edge| matches!(&edge.member, Referent::Here(here) if here.as_str() == todo))
}

/// The changes of calibration a step makes, as history lines, those `keep` accepts of the group it
/// became.
fn calibration(
    step: &Step<'_>,
    titled: &dyn Fn(&str) -> String,
    keep: impl Fn(&Group, &Change<'_>) -> bool,
) -> Vec<wire::FieldChange> {
    let Some((before, after)) = step.calibrated() else {
        return Vec::new();
    };
    calibration::between(&before, &after)
        .iter()
        .filter(|change| keep(&after, change))
        .map(|change| wire::FieldChange {
            field: change.field(titled),
            before: change.was(),
            after: change.now(),
        })
        .collect()
}

/// The todos whose calibration changed within the day before `now`: each group that was calibrated and
/// each member it moved, with the instant of the latest change.
#[must_use]
pub fn recalibrated(
    entries: &[Entry],
    by_hash: &BTreeMap<Hash, &Envelope>,
    untrusted: &Untrusted,
    now: fpl::Instant,
) -> BTreeMap<String, fpl::Instant> {
    let since = now - Duration::days(1);
    let mut out: BTreeMap<String, fpl::Instant> = BTreeMap::new();
    for group in entries {
        for step in authored_steps(&group.stream, by_hash, untrusted) {
            let at = fpl::instant_of(step.record.at);
            let Some((before, after)) = step.calibrated().filter(|_| at >= since) else {
                continue;
            };
            let changes = calibration::between(&before, &after);
            if changes.is_empty() {
                continue;
            }
            let moved = after
                .edges()
                .iter()
                .filter_map(|edge| match &edge.member {
                    Referent::Here(todo) => Some(todo.as_str()),
                    Referent::In { .. } => None,
                })
                .filter(|todo| changes.iter().any(|change| change.moves(todo)))
                .chain(std::iter::once(group.key.as_str()));
            for todo in moved {
                let latest = out.entry(todo.to_owned()).or_insert(at);
                *latest = (*latest).max(at);
            }
        }
    }
    out
}

/// The calibrations of other groups that moved `todo`, oldest first.
#[must_use]
pub fn calibrated(
    todo: &str,
    rows: &[Entry],
    by_hash: &BTreeMap<Hash, &Envelope>,
    untrusted: &Untrusted,
    titled: &dyn Fn(&str) -> String,
) -> Vec<wire::Calibrated> {
    let mut out: Vec<wire::Calibrated> = rows
        .iter()
        .filter(|group| group.key.as_str() != todo)
        .flat_map(|group| {
            authored_steps(&group.stream, by_hash, untrusted).filter_map(move |step| {
                let changes = calibration(&step, titled, |after, change| {
                    names(after, todo) && change.moves(todo)
                });
                let Some(wire::Holds::Event { actor, at, .. }) = by_hash
                    .get(step.name)
                    .map(|envelope| link(step.name, envelope).holds)
                else {
                    return None;
                };
                (!changes.is_empty()).then(|| wire::Calibrated {
                    group: group.key.as_str().to_owned(),
                    object: step.name.to_hex(),
                    actor,
                    at,
                    changes,
                })
            })
        })
        .collect();
    out.sort_by(|a, b| a.at.cmp(&b.at));
    out
}

/// The core's priced explanation tree at a moment, `None` where the todo is on a loop or does
/// not link then.
#[must_use]
pub fn explain(entry: &Entry, now: Datetime, env: &Env) -> Option<fpl::Explanation> {
    let now = fpl::instant_of(now);
    match entry.linked().at(now) {
        fpl::Standing::Term(closed) => Some(fpl::explained(closed, now, env)),
        fpl::Standing::OnLoop | fpl::Standing::Unknown(_) => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub place: Place,
    /// Its term: `Ref(todo)`, or the `Mean` of its children.
    pub term: Term,
    /// A todo's own standing; a group's term linked as no todo's function, which is on no loop.
    pub worth: Standing,
}

/// The open todos with content that are no decision, with that content.
fn listed<'a>(
    entries: &'a [Entry],
    by_hash: &'a BTreeMap<Hash, &'a Envelope>,
) -> Vec<(&'a Entry, &'a Authored)> {
    entries
        .iter()
        .filter(|entry| one_outcome(entry.outcome()).is_none())
        .filter_map(|entry| Some((entry, content_of(entry, by_hash)?)))
        .filter(|(_, record)| !record.payload.is_decision())
        .collect()
}

/// The sections of the listed groups.
#[must_use]
pub fn sections(entries: &[Entry], by_hash: &BTreeMap<Hash, &Envelope>) -> Sections {
    let terms = listed(entries, by_hash)
        .into_iter()
        .map(|(entry, _)| (entry.key.clone(), one_store::in_force(entry)));
    one_store::sections(&one_store::groups(terms))
}

/// The todos the list shows (open, with content, not a decision) as the classifiers read them.
#[must_use]
pub fn members(entries: &[Entry], by_hash: &BTreeMap<Hash, &Envelope>) -> Members {
    let listed = listed(entries, by_hash);
    let situations = situations(entries, by_hash);
    let mut parents = tree::parents(listed.iter().map(|(entry, _)| {
        Above {
            todo: &entry.key,
            specs: vec![one_store::in_force(entry)],
            moves: entry
                .reading
                .effects
                .iter()
                .flat_map(Effects::situations)
                .collect(),
        }
    }));
    listed
        .into_iter()
        .map(|(entry, record)| {
            let member = Member {
                title: suzatary_base::escape::markup_text(record.payload.body.as_str()),
                band: band(entry.price.standing()),
                kind: if situations.contains(&entry.key) {
                    Kind::Situation
                } else {
                    Kind::Todo
                },
                parents: parents.remove(&entry.key).unwrap_or_default(),
            };
            (entry.key.clone(), member)
        })
        .collect()
}

/// The title of each todo the list shows, as a group's notes name a member; an id the list does
/// not show names itself.
pub fn titled(entries: &[Entry], by_hash: &BTreeMap<Hash, &Envelope>) -> impl Fn(&str) -> String {
    name_by(naming(listed(entries, by_hash)))
}

/// [`titled`] over every row that has words, closed or not.
pub fn titled_closed_too(
    entries: &[Entry],
    by_hash: &BTreeMap<Hash, &Envelope>,
) -> impl Fn(&str) -> String {
    name_by(naming(
        entries
            .iter()
            .filter_map(|entry| Some((entry, content_of(entry, by_hash)?))),
    ))
}

/// Each row's id to the words of its body.
fn naming<'a>(
    rows: impl IntoIterator<Item = (&'a Entry, &'a Authored)>,
) -> BTreeMap<String, String> {
    rows.into_iter()
        .map(|(entry, record)| {
            (
                entry.key.as_str().to_owned(),
                suzatary_base::escape::markup_text(record.payload.body.as_str()),
            )
        })
        .collect()
}

/// A name for each id in `titles`; any other id names itself.
fn name_by(titles: BTreeMap<String, String>) -> impl Fn(&str) -> String {
    move |id| titles.get(id).cloned().unwrap_or_else(|| id.to_owned())
}

/// The todos the list shows that are situations.
fn situations(entries: &[Entry], by_hash: &BTreeMap<Hash, &Envelope>) -> BTreeSet<TodoId> {
    listed(entries, by_hash)
        .into_iter()
        .filter(|(_, record)| record.payload.is_situation())
        .map(|(entry, _)| entry.key.clone())
        .collect()
}

/// The todos of `entries` that are no action, a group or a situation: the ones a flat list leaves out.
#[must_use]
pub fn not_actions(entries: &[Entry], by_hash: &BTreeMap<Hash, &Envelope>) -> BTreeSet<TodoId> {
    let mut out = situations(entries, by_hash);
    out.extend(
        entries
            .iter()
            .filter(|entry| Group::of_term(one_store::in_force(entry)).is_some())
            .map(|entry| entry.key.clone()),
    );
    out
}

/// A standing's band: one on a loop or that does not link is a problem to fix.
#[must_use]
pub(crate) fn band(standing: &Standing) -> tree::Band {
    match standing {
        Standing::Value(value) => tree::Band::of(*value),
        Standing::OnLoop(_) | Standing::Unknown(_) => tree::Band::Problem,
    }
}

/// The list as one tree of terms, each priced by the core. A todo in `prices` stands at that
/// price, the price of doing it, and not at its own fulfillment.
#[must_use]
pub fn tree(
    entries: &[Entry],
    members: &Members,
    classifier: &Classifier,
    prices: &BTreeMap<TodoId, f64>,
    now: Datetime,
    env: &fpl::Env,
) -> Tree<Row> {
    const HOME: fpl::Prodrome = fpl::Prodrome::Legacy;
    let stores = fpl::Stores::new().with(
        HOME,
        fpl::Member {
            specs: entries
                .iter()
                .map(|entry| (entry.key.as_str().to_owned(), entry.spec().clone()))
                .collect(),
            env: env.clone(),
        },
    );
    let standings: BTreeMap<&str, &Standing> = entries
        .iter()
        .map(|entry| (entry.key.as_str(), entry.price.standing()))
        .collect();
    let now = fpl::instant_of(now);
    classifier
        .grow(members)
        .scan(&mut tree::term)
        .map(&mut |(place, term)| Row {
            worth: match &place {
                Place::At(Segment::Todo(todo) | Segment::Situation(todo)) | Place::Root(todo) => {
                    prices.get(todo).map_or_else(
                        || standings[todo.as_str()].clone(),
                        |price| Standing::Value(Some(*price)),
                    )
                }
                Place::All
                | Place::Sections
                | Place::At(Segment::Band(_) | Segment::Unattached) => {
                    match fpl::link_term(&term, &HOME, &stores).at(now) {
                        fpl::Standing::Term(closed) => {
                            Standing::Value(fpl::fulfillment(closed, now, env))
                        }
                        fpl::Standing::OnLoop => Standing::Value(None),
                        fpl::Standing::Unknown(nodes) => Standing::Unknown(nodes.clone()),
                    }
                }
            },
            place,
            term,
        })
        .cata(&mut |row, mut children: Vec<Tree<Row>>| {
            if !matches!(row.place, Place::Root(_) | Place::Sections) {
                children.sort_by(|a, b| urgency(&a.node.worth, &b.node.worth));
            }
            Tree {
                node: row,
                children,
            }
        })
}

#[must_use]
pub fn tree_node(tree: Tree<Row>, members: &Members, home: &Genesis) -> wire::TreeNode {
    use wire::{GroupBy, TreeNode};
    tree.cata(&mut |row: Row, children| {
        let (worth, term) = (worth(&row.worth, home), fpl::print_term(&row.term));
        match row.place {
            Place::All | Place::Sections => TreeNode::Group {
                by: GroupBy::All,
                label: String::new(),
                worth,
                term,
                children,
            },
            Place::Root(root) => TreeNode::Group {
                by: GroupBy::Root,
                label: root.as_str().to_owned(),
                worth,
                term,
                children,
            },
            Place::At(Segment::Unattached) => TreeNode::Group {
                by: GroupBy::Unattached,
                label: "unattached".to_owned(),
                worth,
                term,
                children,
            },
            Place::At(Segment::Band(band)) => TreeNode::Group {
                by: GroupBy::Urgency,
                label: band.label().to_owned(),
                worth,
                term,
                children,
            },
            Place::At(Segment::Situation(todo)) => TreeNode::Situation {
                title: members[&todo].title.clone(),
                todo: todo.as_str().to_owned(),
                worth,
                term,
                children,
            },
            Place::At(Segment::Todo(todo)) => TreeNode::Todo {
                title: members[&todo].title.clone(),
                todo: todo.as_str().to_owned(),
                worth,
                term,
                children,
            },
        }
    })
}

fn worth(worth: &Standing, home: &Genesis) -> wire::Worth {
    match worth {
        Standing::Value(Some(value)) => wire::Worth::Value(*value),
        Standing::Value(None) => wire::Worth::Absent,
        Standing::OnLoop(path) => wire::Worth::OnLoop(wire::Loop::of(reading::Loop { path, home })),
        Standing::Unknown(nodes) => {
            wire::Worth::Unknown(suzatary_signatures::believed::unlinked(nodes, home))
        }
    }
}

/// Sibling order: on a loop or unlinkable first, then ascending in value, then `∅`.
fn urgency(left: &Standing, right: &Standing) -> Ordering {
    let rank = |worth: &Standing| match worth {
        Standing::OnLoop(_) | Standing::Unknown(_) => (0, 0.0),
        Standing::Value(Some(value)) => (1, *value),
        Standing::Value(None) => (2, 0.0),
    };
    let (left, right) = (rank(left), rank(right));
    left.0
        .cmp(&right.0)
        .then_with(|| left.1.total_cmp(&right.1))
}

#[must_use]
pub fn by_hash(objects: &[(Hash, Envelope)]) -> BTreeMap<Hash, &Envelope> {
    objects
        .iter()
        .map(|(name, envelope)| (*name, envelope))
        .collect()
}

/// The rule of `entry`'s group in words, one line each; empty where the todo is no group.
#[must_use]
pub fn rule(
    entry: &Entry,
    by_hash: &BTreeMap<Hash, &Envelope>,
    untrusted: &Untrusted,
    now: fpl::Instant,
    titled: &dyn Fn(&str) -> String,
) -> Vec<String> {
    spec_of(entry, by_hash, untrusted, now)
        .and_then(Group::of_term)
        .map(|group| crate::rule::lines(&group, titled))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::seal_hash;
    use prodrome_reading::sides::Sided as _;
    use suzatary_record::record::{ChainEvent, MarkupSource, mk_authored, mk_source, stored};

    use prodrome_data::event::{Actor, mk_sealed};
    use prodrome_data::literal::Datetime as Stamp;
    use prodrome_todo::event::mk_completed;

    use super::*;
    use crate::render::Html;
    use suzatary_base::capability::RenderError;

    /// A render that echoes the markup, so a test sees which fragment reached it.
    struct Echo;
    impl suzatary_base::capability::Typeset for Echo {
        fn closed(&self, source: &str) -> Result<String, suzatary_base::capability::Rejected> {
            suzatary_base::capability::parsed(source)
                .map(|()| "<!DOCTYPE html><html><body></body></html>".to_owned())
        }
    }
    impl Render for Echo {
        fn html(&self, markup: &Escaped) -> Result<Html, RenderError> {
            Ok(Html::from_render(format!("<p>{}</p>", markup.as_str())))
        }
        fn cached(&self, markup: &Escaped) -> Option<Html> {
            Some(Html::from_render(format!("<p>{}</p>", markup.as_str())))
        }
        fn warm(&self, markup: &[Escaped]) -> usize {
            markup.len()
        }
        fn page(&self, page: &crate::template::Called) -> Result<Html, RenderError> {
            Ok(Html::from_render(page.job().state.clone()))
        }
    }

    fn at(day: u32) -> Stamp {
        Stamp::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
    }

    fn untrusted() -> Untrusted {
        Untrusted::of([Actor::new("triage").expect("valid")])
    }

    fn record(todo: &str, actor: &str) -> Authored {
        let TodoEvent::Authored(record) = mk_authored(
            todo,
            at(1),
            actor,
            "todo",
            at(1),
            MarkupSource::from_chain("File the \\*permit\\(s\\)\\* renewal"),
            fpl::mk_flat(0.4).expect("a spec"),
            vec!["Missing it is not recoverable.".to_owned()],
            "\\\"the lawyer\\\"",
            MarkupSource::empty(),
            Some(mk_source(
                "counsel",
                "Your deed",
                at(1),
                "abc123def",
                "",
                "",
            )),
            vec![],
            vec![],
            "",
        )
        .expect("a record") else {
            unreachable!("mk_authored answers an Authored")
        };
        *record
    }

    /// Two writes over one record, neither over the other: the wire carries both, and a completion
    /// beside a reopening is two states.
    #[test]
    fn a_conflict_reaches_the_wire_as_every_candidate() {
        let first = TodoEvent::Authored(Box::new(record("permit", "ada")));
        let root = mk_sealed(None, stored(first));
        let base = seal_hash(&root);
        let mut changed = record("permit", "ada");
        changed.payload.body = MarkupSource::from_chain("File the permit today");
        changed.at = at(2);
        let other = mk_sealed(Some(base), stored(TodoEvent::Authored(Box::new(changed))));
        let mut again = record("permit", "ada");
        again.payload.body = MarkupSource::from_chain("File the permit tomorrow");
        again.at = at(2);
        let another = mk_sealed(Some(base), stored(TodoEvent::Authored(Box::new(again))));
        let done = mk_sealed(
            Some(base),
            stored(mk_completed("permit", at(3), "ada", "").expect("an event")),
        );
        let objects: Vec<(Hash, Envelope)> = [root, other, another, done]
            .into_iter()
            .map(|object| (seal_hash(&object), object))
            .collect();
        let (nodes, bodies) = ChainEvent::sides(
            prodrome_dag::dag::Dag::from_iter(objects.clone())
                .nodes()
                .expect("a closed set reads"),
        );
        let entries =
            prodrome_reading::view::entries(&nodes, &bodies, at(4), &untrusted()).expect("folds");
        let shown = entry(
            &Echo,
            &entries[0],
            &Levels::default(),
            &by_hash(&objects),
            &untrusted(),
            at(4),
            Vec::new(),
        );
        let bodies: BTreeSet<String> = shown
            .candidates
            .iter()
            .map(|candidate| candidate.body.clone())
            .collect();
        assert_eq!(bodies.len(), 2, "{bodies:?}");
        assert!(
            bodies
                .iter()
                .all(|body| body.starts_with("File the permit t"))
        );
        assert_eq!(
            shown.authored.map(|record| record.body),
            shown.candidates.first().map(|c| c.body.clone())
        );
        assert_eq!(shown.states, vec![wire::EntryState::Completed]);
        assert_eq!(shown.state, wire::EntryState::Completed);
    }

    /// A completion stamped hours before the todo it rests on: before the stamp the todo reads
    /// as the chain without the act, from it done, unpriced until its record is believed.
    #[test]
    fn an_act_stamped_before_its_todos_first_event_is_read_without_misfiling() {
        let root = mk_sealed(
            None,
            stored(TodoEvent::Authored(Box::new(record("permit", "ada")))),
        );
        let early = Stamp::new(2026, 9, 1, 8, 2, 0, 0).expect("an instant");
        let done = mk_sealed(
            Some(seal_hash(&root)),
            stored(mk_completed("permit", early, "ada", "").expect("an event")),
        );
        let read = |objects: &[(Hash, Envelope)], t: Stamp| {
            let (nodes, bodies) = ChainEvent::sides(
                prodrome_dag::dag::Dag::from_iter(objects.to_vec())
                    .nodes()
                    .expect("a closed set reads"),
            );
            prodrome_reading::view::entries(&nodes, &bodies, t, &untrusted())
                .expect("folds")
                .iter()
                .map(|read| {
                    entry(
                        &Echo,
                        read,
                        &Levels::default(),
                        &by_hash(objects),
                        &untrusted(),
                        t,
                        Vec::new(),
                    )
                })
                .map(|shown| (shown.state, shown.value.and_then(wire::Fulfillment::number)))
                .collect::<Vec<_>>()
        };
        let alone: Vec<(Hash, Envelope)> = vec![(seal_hash(&root), root.clone())];
        let both: Vec<(Hash, Envelope)> = [root, done]
            .into_iter()
            .map(|object| (seal_hash(&object), object))
            .collect();
        let before = Stamp::new(2026, 9, 1, 7, 0, 0, 0).expect("an instant");
        assert_eq!(
            read(&both, before),
            read(&alone, before),
            "nothing moves before the stamp"
        );
        for (hour, minute, value) in [
            (8, 2, None),
            (10, 0, None),
            (12, 0, Some(1.0)),
            (23, 59, Some(1.0)),
        ] {
            let t = Stamp::new(2026, 9, 1, hour, minute, 0, 0).expect("an instant");
            assert_eq!(
                read(&both, t),
                vec![(wire::EntryState::Completed, value)],
                "at {hour}:{minute:02}"
            );
        }
    }

    #[test]
    fn an_untrusted_records_rich_is_four_nulls_and_its_source_is_whole() {
        let theirs = record("email-harrow", "triage");
        let mine = record("file-permit", "ada");
        let policy = untrusted();
        assert!(!renders(&theirs, &policy));
        assert!(renders(&mine, &policy));

        let hidden = authored(&Echo, &theirs, None, &policy);
        assert_eq!(hidden.rich.body, None);
        assert_eq!(hidden.rich.detail, None);
        assert_eq!(hidden.rich.rationale, None);
        assert_eq!(hidden.rich.waiting_on, None);
        assert_eq!(hidden.body, "File the \\*permit\\(s\\)\\* renewal");

        let shown = authored(&Echo, &mine, None, &policy);
        assert_eq!(
            shown.rich.body.as_deref(),
            Some("<p>File the \\*permit\\(s\\)\\* renewal</p>")
        );
    }

    #[test]
    fn an_untrusted_records_text_is_its_words_without_the_markup() {
        let mut theirs = record("email-harrow", "triage");
        theirs.payload.body = MarkupSource::from_chain(
            r#"Email *Harrow* about #link("https://example.org")[the deed]"#,
        );
        let hidden = authored(&Echo, &theirs, None, &untrusted());
        assert_eq!(hidden.rich.body, None);
        assert_eq!(hidden.text, "Email Harrow about the deed");
        assert_eq!(
            hidden.body,
            r#"Email *Harrow* about #link("https://example.org")[the deed]"#
        );
    }
}
