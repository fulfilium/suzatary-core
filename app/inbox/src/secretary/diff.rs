//! A changeset as a person deciding about it reads it: each event its acts build, as a row with
//! its before and after.
//!
//! Fields are shown as prose, not as canonical prints: a person accepting a sentence is shown the
//! sentence, and a price is its fulfillment at the record's own instant under the empty
//! environment, since a proposal is not on the chain.

use std::collections::BTreeMap;

use prodrome_data::event::TodoId;
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl;
use prodrome_todo::event::{EntryState, Word as _};
use prodrome_todo::payload::Payload as _;

use crate::wire::inbox as wire;
use suzatary_base::zone::{Moment, Zone};
use suzatary_record::level::Level;
use suzatary_record::record::{Authored, Sides, TodoEvent};
use suzatary_record::wire::Work;
use suzatary_signatures::believed::{Believed, Preview};
use suzatary_todo::view::holding;

/// Every row of one changeset, read in order, so a todo added and then edited shows the first
/// row's after as the second row's before.
///
/// # Errors
/// What the plan refuses of the chain with these rows on it.
pub fn shown(
    chain: &Preview,
    rows: &[TodoEvent],
    untrusted: &Untrusted,
    zone: Zone,
) -> Result<Vec<wire::ProposedObject>, ProdromeError> {
    // Folded at the latest claimed instant, not a clock, so "before" does not depend on when the
    // page was opened.
    let horizon = chain
        .sides()
        .0
        .iter()
        .filter_map(|node| node.event())
        .map(TodoEvent::at)
        .chain(rows.iter().map(TodoEvent::at))
        .max();
    let mut current: BTreeMap<TodoId, Authored> = match horizon {
        Some(at) => standing(&Believed::of(chain.sides(), at, untrusted)?),
        None => BTreeMap::new(),
    };
    // Fixed before the walk, so an earlier row filling `current` cannot make a later one look
    // settled.
    let on_chain: std::collections::BTreeSet<TodoId> = current.keys().cloned().collect();
    // Filled as the walk goes: acting on a todo this same proposal adds is self-contained.
    let mut authored: std::collections::BTreeSet<TodoId> = std::collections::BTreeSet::new();
    let mut ahead = chain.clone();
    rows.iter()
        .enumerate()
        .map(|(index, event)| {
            ahead.ahead(event.clone())?;
            let after = After {
                sides: ahead.sides(),
                untrusted,
                zone,
            };
            shown_object(
                index + 1,
                event,
                after,
                &mut current,
                &on_chain,
                &mut authored,
            )
        })
        .collect()
}

/// Each todo's record with its spec in force, the first candidate of each.
fn standing(believed: &Believed) -> BTreeMap<TodoId, Authored> {
    believed
        .content
        .iter()
        .filter_map(|(todo, candidates)| {
            let spec = believed.specs.get(todo).and_then(|specs| specs.first());
            Some((todo.clone(), holding(candidates.first()?, spec)))
        })
        .collect()
}

/// The chain with a row of the changeset on it.
#[derive(Clone, Copy)]
struct After<'a> {
    sides: &'a Sides,
    untrusted: &'a Untrusted,
    zone: Zone,
}

/// One row, and the running "before" advanced past it.
fn shown_object(
    position: usize,
    event: &TodoEvent,
    after: After<'_>,
    current: &mut BTreeMap<TodoId, Authored>,
    on_chain: &std::collections::BTreeSet<TodoId>,
    authored: &mut std::collections::BTreeSet<TodoId>,
) -> Result<wire::ProposedObject, ProdromeError> {
    let todo = event.todo().clone();
    let about = |current: &BTreeMap<TodoId, Authored>,
                 authored: &std::collections::BTreeSet<TodoId>| {
        wire::ProposedTodo {
            todo: todo.as_str().to_owned(),
            // The action line as of this object; "" when nothing has authored one.
            body: current
                .get(&todo)
                .map(|record| suzatary_base::escape::markup_text(record.payload.body.as_str()))
                .unwrap_or_default(),
            at: iso(event.at()),
            actor: event.actor().as_str().to_owned(),
            // True only for a todo that another card would put on the chain.
            pending_todo: !on_chain.contains(&todo) && !authored.contains(&todo),
        }
    };
    let act = match event {
        TodoEvent::Authored(record) => {
            let before = current.get(&todo).cloned();
            let spec = record
                .payload
                .spec()
                .or_else(|| before.as_ref().and_then(|held| held.payload.spec()));
            let after = holding(record, spec);
            // Both sides at the row's instant: a price that only time moved is no change of the row.
            let was = before.as_ref().map(|held| Authored {
                at: record.at,
                ..held.clone()
            });
            let changes = changed(was.as_ref(), &after);
            current.insert(todo.clone(), after);
            authored.insert(todo.clone());
            let todo = about(current, authored);
            if before.is_none() {
                wire::ObjectAct::Added { todo, changes }
            } else if changes
                .iter()
                .all(|c| matches!(c.field.as_str(), "priority" | "rationale"))
                && changes.iter().any(|c| c.field == "priority")
            {
                // Only the number and its reason moved: the edit `todo_update` refuses without a
                // fresh rationale.
                wire::ObjectAct::Repriced { todo, changes }
            } else {
                wire::ObjectAct::Edited { todo, changes }
            }
        }
        TodoEvent::Created(e) => wire::ObjectAct::Created {
            todo: about(current, authored),
            note: e.note.clone(),
        },
        TodoEvent::Completed(e) => wire::ObjectAct::Completed {
            todo: about(current, authored),
            note: e.note.clone(),
        },
        TodoEvent::Cancelled(e) => wire::ObjectAct::Cancelled {
            todo: about(current, authored),
            note: e.note.clone(),
        },
        TodoEvent::Reopened(e) => wire::ObjectAct::Reopened {
            todo: about(current, authored),
            note: e.note.clone(),
        },
        TodoEvent::Tended(e) => wire::ObjectAct::Tended {
            todo: about(current, authored),
            note: e.note.clone(),
        },
        TodoEvent::SpecRevised(e) => {
            if let Some(held) = current.get_mut(&todo) {
                held.payload.spec = e.spec.clone();
            }
            wire::ObjectAct::Respecified {
                todo: about(current, authored),
                note: e.note.clone(),
            }
        }
        // What doing the todo moves, as it stands after this row; the row before it is not kept.
        TodoEvent::EffectsRevised(_) => wire::ObjectAct::Edited {
            todo: about(current, authored),
            changes: vec![wire::ProposedChange {
                field: "moves".to_owned(),
                before: String::new(),
                after: moves_words(after, &todo, event.at())?,
            }],
        },
        // The words of an entry, under the word of its kind: gone where the entry is retired.
        TodoEvent::EntryRevised(revised) => {
            let words = suzatary_base::escape::markup_text(revised.entry.words.as_str());
            let (before, after) = match revised.state {
                EntryState::InForce => (String::new(), words),
                EntryState::Retired => (words, String::new()),
            };
            wire::ObjectAct::Edited {
                todo: about(current, authored),
                changes: vec![wire::ProposedChange {
                    field: revised.entry.kind.as_str().to_owned(),
                    before,
                    after,
                }],
            }
        }
    };
    Ok(wire::ProposedObject { position, act })
}

/// Every changed field a person prices or reads, before and after.
///
/// `created`, `subtodos`, `notes` and `source` are left to the todo page: they are not what the
/// todo says, or not what this surface writes.
fn changed(before: Option<&Authored>, after: &Authored) -> Vec<wire::ProposedChange> {
    type Reader = (&'static str, fn(&Authored) -> String);
    let readers: [Reader; 5] = [
        ("body", |r| {
            suzatary_base::escape::markup_text(r.payload.body.as_str())
        }),
        ("detail", |r| {
            suzatary_base::escape::markup_text(r.payload.detail.as_str())
        }),
        ("priority", price),
        ("rationale", |r| {
            suzatary_base::escape::markup_text(&r.payload.rationale.join(" "))
        }),
        ("waiting_on", |r| {
            suzatary_todo::view::string_text(r.payload.waiting_on.as_str())
        }),
    ];
    readers
        .into_iter()
        .filter_map(|(field, read)| {
            let was = before.map(read).unwrap_or_default();
            let now = read(after);
            (was != now).then(|| wire::ProposedChange {
                field: field.to_owned(),
                before: was,
                after: now,
            })
        })
        .collect()
}

/// A record's spec as its fulfillment at its own instant under the empty environment, plus its
/// recurrence in words: before its first pass a recurrence prices as what it replaced, so a
/// number alone would show no change.
fn price(record: &Authored) -> String {
    let Some(term) = record.payload.spec() else {
        return String::new();
    };
    let now = fpl::instant_of(record.at);
    // A spec that refers to other todos has no value on its own; the diff
    // shows none rather than link against a chain it does not hold.
    let number = Level::words(term).or_else(|| {
        fpl::Closed::of(term).map(|closed| {
            fpl::fulfillment(&closed, now, &fpl::Env::new()).map_or_else(
                || "no price".to_owned(),
                |value| format!("{:.0}%", value * 100.0),
            )
        })
    });
    [
        number,
        suzatary_todo::authoring::Recurrence::in_force(term, now)
            .map(suzatary_todo::authoring::Recurrence::words),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("; ")
}

/// What `todo` does for its goals once the row is written, one clause for each line.
fn moves_words(after: After<'_>, todo: &TodoId, at: Datetime) -> Result<String, ProdromeError> {
    let read = prodrome_reading::view::read_with(
        &after.sides.0,
        &after.sides.1,
        at,
        after.untrusted,
        &fpl::Stores::new(),
    )?;
    let now = Moment {
        at,
        zone: after.zone,
    };
    let works = suzatary_record::moves::shown_of(&read.entries, todo, now, &read.set)?;
    Ok(if works.is_empty() {
        "helps no goal".to_owned()
    } else {
        works
            .iter()
            .flat_map(Work::lines)
            .collect::<Vec<_>>()
            .join("; ")
    })
}

/// An instant through `fpl::iso`, the one spelling every `at` on the wire uses.
fn iso(at: prodrome_data::literal::Datetime) -> String {
    fpl::iso(fpl::instant_of(at))
}
