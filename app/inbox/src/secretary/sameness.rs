//! When two changes of todos are one change to the person who said yes to it.
//!
//! They are the same when they name the same chain and the same todos, do the same acts in the same
//! order, and every sentence in them reads the same. Only the spelling of the sentences may
//! differ, which is what the box refuses a change for and a person never sees. `same` is the
//! kernel of [`outcome`], so it is an equivalence.

use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::{Call, Value};
use suzatary_base::capability::Datetime;
use suzatary_base::spoken::{Spoken, spoken};
use suzatary_record::moves::{MoveEdit, text};

use crate::secretary::addition::Addition;
use crate::secretary::changes::{Act, Changeset};

/// Whether a yes to `one` is a yes to `other`.
#[must_use]
pub fn same(one: &Changeset, other: &Changeset) -> bool {
    outcome(one) == outcome(other)
}

/// Whether no todo `changes` names was written at or after `since`, among `writes`, each the todo
/// it wrote and its instant. A yes is to the todos as they stood, so a later write ends it,
/// whoever made it: what a person taps is written in the assistant's name.
#[must_use]
pub fn untouched<'w>(
    changes: &Changeset,
    since: Datetime,
    writes: impl IntoIterator<Item = (&'w str, Datetime)>,
) -> bool {
    let named = names(changes);
    !writes
        .into_iter()
        .any(|(todo, at)| at >= since && named.iter().any(|name| name == todo))
}

/// What `changes` does, as its reader has it. The names stand beside the acts as they are stored,
/// because a name is its letters and never a sentence.
fn outcome(changes: &Changeset) -> (&str, Vec<String>, Vec<Value>) {
    let acts = changes.acts().iter().map(|act| read(act.to_value()));
    (changes.chain(), names(changes), acts.collect())
}

/// Every todo `changes` names, in order.
fn names(changes: &Changeset) -> Vec<String> {
    changes.acts().iter().flat_map(named).collect()
}

fn named(act: &Act) -> Vec<String> {
    let beside = match act {
        Act::Add(Addition { from, .. }) => from.parent.iter().cloned().collect(),
        Act::Situation { component, .. } => vec![component.clone()],
        Act::Moves { moves, .. } => text::edits(moves)
            .into_iter()
            .flatten()
            .map(|edit| match edit {
                MoveEdit::Set(link) => link.goal.to_string(),
                MoveEdit::Drop(goal) => goal.to_string(),
            })
            .collect(),
        Act::Members { add, remove, .. } => add.iter().chain(remove).cloned().collect(),
        Act::Update(_)
        | Act::Complete { .. }
        | Act::Cancel { .. }
        | Act::Reopen { .. }
        | Act::Tend { .. }
        | Act::Reprice { .. }
        | Act::Note(_) => Vec::new(),
    };
    std::iter::once(act.todo().to_owned())
        .chain(beside)
        .collect()
}

/// `value` with each string what a person reads in it.
fn read(value: Value) -> Value {
    match value {
        Value::Str(source) => Value::Tuple(
            spoken(&source)
                .into_iter()
                .map(|run| match run {
                    Spoken::Letters(said) => Value::Str(said),
                    Spoken::Code(source) => Value::Tuple(vec![Value::Str(source)]),
                })
                .collect(),
        ),
        Value::Tuple(values) => Value::Tuple(values.into_iter().map(read).collect()),
        Value::Call(Call { name, fields }) => Value::Call(Call::new(
            name,
            fields
                .into_iter()
                .map(|(field, value)| (field, read(value)))
                .collect(),
        )),
        value @ (Value::None
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::Datetime(_)
        | Value::Timedelta(_)) => value,
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use proptest::prelude::*;
    use suzatary_base::escape::escape_markup;
    use suzatary_record::todo::{Patch, TodoPatch};

    use super::*;
    use crate::secretary::revision::Revision;

    /// What an act is drawn from, its sentence still unspelled.
    #[derive(Debug, Clone)]
    struct Drawn {
        kind: u8,
        todo: String,
        beside: String,
        words: String,
        level: u32,
    }

    /// Few of each, so that two drawn apart are often equal.
    fn drawn() -> impl Strategy<Value = Drawn> {
        (0..5_u8, "_?[ab]_?", "[ab]", "[a#*$_@]{1,3}", 1..3_u32).prop_map(
            |(kind, todo, beside, words, level)| Drawn {
                kind,
                todo,
                beside,
                words,
                level,
            },
        )
    }

    fn act(drawn: &Drawn, spell: fn(&str) -> String) -> Act {
        let Drawn {
            todo,
            beside,
            words,
            level,
            ..
        } = drawn.clone();
        let words = spell(&words);
        match drawn.kind {
            0 => Act::Update(Revision {
                todo,
                fields: TodoPatch {
                    body: Patch::Set(words),
                    ..TodoPatch::default()
                },
            }),
            1 => Act::Moves {
                todo,
                moves: format!("+{beside}=0.{level}"),
                due: Patch::Keep,
                why: words,
            },
            2 => Act::Situation {
                situation: todo,
                title: words,
                component: beside,
                level,
                why: String::new(),
            },
            3 => Act::Complete { todo, note: words },
            _ => Act::Members {
                group: todo,
                add: vec![beside],
                remove: Vec::new(),
            },
        }
    }

    fn changes(acts: &[Drawn], spell: fn(&str) -> String) -> Changeset {
        Changeset::new("life", acts.iter().map(|a| act(a, spell)).collect()).expect("an act")
    }

    fn escaped(words: &str) -> String {
        escape_markup(words).as_str().to_owned()
    }

    fn by_number(words: &str) -> String {
        words.chars().fold(String::new(), |mut out, letter| {
            write!(out, "\\u{{{:x}}}", u32::from(letter)).expect("a string takes it");
            out
        })
    }

    proptest! {
        /// Two changes spelled in two ways are the same exactly when they are equal before they
        /// are spelled.
        #[test]
        fn a_yes_holds_for_another_spelling_and_for_nothing_else(
            one in prop::collection::vec(drawn(), 1..3),
            other in prop::collection::vec(drawn(), 1..3),
        ) {
            prop_assert!(same(&changes(&one, escaped), &changes(&one, by_number)));
            let equal = changes(&one, str::to_owned) == changes(&other, str::to_owned);
            prop_assert_eq!(same(&changes(&one, escaped), &changes(&other, by_number)), equal);
        }

        /// A yes is old once a todo it names is written again, and no other write ends it.
        #[test]
        fn a_later_write_to_a_named_todo_alone_ends_a_yes(
            acts in prop::collection::vec(drawn(), 1..3),
            writes in prop::collection::vec(("_?[a-c]_?", 1..4_u32), 0..4),
        ) {
            let day = |n| Datetime::new(2026, 10, n, 9, 0, 0, 0).expect("an instant");
            let changes = changes(&acts, str::to_owned);
            let named = |todo: &String| acts.iter().any(|act| {
                act.todo == *todo || (matches!(act.kind, 1 | 2 | 4) && act.beside == *todo)
            });
            let ended = writes.iter().any(|(todo, n)| *n >= 2 && named(todo));
            let writes = writes.iter().map(|(todo, n)| (todo.as_str(), day(*n)));
            prop_assert_eq!(untouched(&changes, day(2), writes), !ended);
        }
    }

    /// The words are the same and the place they lead to is not.
    #[test]
    fn a_yes_to_one_link_is_no_yes_to_another() {
        let to = |host: &str| {
            let note = format!("#link(\"https://{host}\")[the form]");
            let act = Act::Complete {
                todo: "file".to_owned(),
                note,
            };
            Changeset::new("life", vec![act]).expect("an act")
        };
        assert!(same(&to("a.test"), &to("a.test")));
        assert!(!same(&to("a.test"), &to("b.test")));
    }
}
