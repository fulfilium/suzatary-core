//! The law of an edit of a todo's moves: it is a function from effects to effects that touches the
//! goals it names. Each other link keeps its share and its missed level, whatever goal comes or
//! goes and whatever becomes of the deadline.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use prodrome_data::event::TodoId;
use prodrome_data::level::{Level, Likelihood, Share};
use prodrome_data::literal::Datetime;
use prodrome_data::moves::{Bound, Move, mk_outcome};
use prodrome_data::policy::Untrusted;
use prodrome_reading::work::Link;
use prodrome_term::fpl;
use prodrome_todo::event::{Effects, mk_effects_revised};
use proptest::prelude::*;
use suzatary_base::zone::{Moment, Zone};
use suzatary_record::moves::{Due, MoveEdit, Moving};
use suzatary_record::record::{EventKind, MarkupSource, Record, TodoEvent, mk_authored};
use suzatary_record::todo::Patch;
use suzatary_signatures::believed::Preview;
use suzatary_todo::authoring::revise_effects;

fn at(month: u32, day: u32) -> Datetime {
    Datetime::new(2026, month, day, 9, 0, 0, 0).expect("a real instant")
}

fn authored(id: &str, kind: &str, level: f64) -> TodoEvent {
    mk_authored(
        id,
        at(9, 1),
        "ada",
        kind,
        at(9, 1),
        MarkupSource::escaped("A title"),
        fpl::mk_flat(level).expect("a term"),
        vec!["a reason".to_owned()],
        "",
        MarkupSource::empty(),
        None,
        Vec::new(),
        Vec::new(),
        "",
    )
    .expect("a record")
}

fn id(goal: usize) -> TodoId {
    TodoId::new(format!("g{goal}")).expect("an id")
}

/// What the store holds of one goal, and what the edit asks of it.
#[derive(Debug, Clone)]
struct Goal {
    level: f64,
    held: Option<f64>,
    asked: Asked,
}

#[derive(Debug, Clone)]
enum Asked {
    Nothing,
    /// The part of the goal's shortfall that the stated level closes.
    Set(f64),
    Drop,
}

fn goal() -> impl Strategy<Value = Goal> {
    let part = || 0.01..0.99_f64;
    let held = prop::option::of(part()).prop_flat_map(move |held| {
        let set = part().prop_map(Asked::Set);
        let asked = match held {
            None => prop_oneof![Just(Asked::Nothing), set].boxed(),
            Some(_) => prop_oneof![Just(Asked::Nothing), set, Just(Asked::Drop)].boxed(),
        };
        (Just(held), asked)
    });
    (0.0..0.95_f64, held).prop_map(|(level, (held, asked))| Goal { level, held, asked })
}

fn due() -> impl Strategy<Value = Patch<Due>> {
    prop_oneof![
        Just(Patch::Keep),
        Just(Patch::Set(Due::Never)),
        (1..28_u32).prop_map(|day| {
            Patch::Set(Due::Day(
                NaiveDate::from_ymd_opt(2026, 11, day).expect("a day"),
            ))
        }),
    ]
}

/// Each link as it is stored: the bits of its share, and its missed level.
fn links(effects: &Effects) -> BTreeMap<TodoId, (u64, Option<Level>)> {
    let bits = |done: &Move| match done.bound {
        Bound::Closes { share } => share.get().to_bits(),
        Bound::AtLeast { .. } | Bound::AtMost { .. } => panic!("not a link: {done:?}"),
    };
    match effects {
        Effects::Open { moves } => moves
            .iter()
            .map(|(goal, done)| (goal.clone(), (bits(done), None)))
            .collect(),
        Effects::Due { moves, .. } => moves
            .iter()
            .map(|(goal, outcome)| {
                (
                    goal.clone(),
                    (bits(&outcome.done()), Some(outcome.missed())),
                )
            })
            .collect(),
    }
}

fn effects(goals: &[Goal], dated: bool) -> Effects {
    let held = goals.iter().enumerate().filter_map(|(n, goal)| {
        let done = Move {
            bound: Bound::Closes {
                share: Share::new(goal.held?).expect("a share"),
            },
            likelihood: Likelihood::CERTAIN,
        };
        Some((id(n), done, Level::new(goal.level / 2.0).expect("a level")))
    });
    if dated {
        Effects::Due {
            deadline: at(10, 20),
            moves: held
                .map(|(goal, done, missed)| (goal, mk_outcome(done, missed).expect("an outcome")))
                .collect(),
        }
    } else {
        Effects::Open {
            moves: held.map(|(goal, done, _)| (goal, done)).collect(),
        }
    }
}

proptest! {
    #[test]
    fn an_edit_touches_the_goals_it_names(
        goals in prop::collection::vec(goal(), 1..5),
        dated in any::<bool>(),
        due in due(),
    ) {
        let before = effects(&goals, dated);
        let mut history = vec![authored("t", "todo", 0.75)];
        history.extend(goals.iter().enumerate().map(|(n, goal)| {
            authored(id(n).as_str(), "situation", goal.level)
        }));
        history.push(
            mk_effects_revised::<Record>("t", at(9, 2), "ada", before.clone(), "")
                .expect("valid"),
        );
        let will_be_dated = match due {
            Patch::Keep => dated,
            Patch::Set(Due::Day(_)) => true,
            Patch::Set(Due::Never) => false,
        };
        let edits: Vec<MoveEdit> = goals
            .iter()
            .enumerate()
            .filter_map(|(n, goal)| match goal.asked {
                Asked::Nothing => None,
                Asked::Drop => Some(MoveEdit::Drop(id(n))),
                Asked::Set(part) => Some(MoveEdit::Set(Link {
                    goal: id(n),
                    done: Level::new(goal.level + part * (1.0 - goal.level)).expect("a level"),
                    missed: will_be_dated.then(|| Level::new(goal.level / 3.0).expect("a level")),
                })),
            })
            .collect();
        let stays = |goal: &Goal| goal.held.is_some() && matches!(goal.asked, Asked::Nothing);
        let unstated = !dated && will_be_dated && goals.iter().any(stays);
        let nothing = edits.is_empty() && dated == will_be_dated
            && !matches!(due, Patch::Set(Due::Day(_)));

        let revised = revise_effects(
            Preview::chain(&history).sides(),
            &Moving { todo: "t".to_owned(), edits, due, why: String::new() },
            Moment { at: at(9, 3), zone: Zone::UTC },
            "ada",
            &Untrusted::none(),
        );
        if unstated || nothing {
            prop_assert!(revised.is_err(), "{revised:?}");
            return Ok(());
        }
        let after = match revised {
            Ok(TodoEvent {
                kind: EventKind::EffectsRevised { effects, .. },
                ..
            }) => links(&effects),
            other => return Err(TestCaseError::fail(format!("{other:?}"))),
        };
        let before = links(&before);
        for (n, goal) in goals.iter().enumerate() {
            let now = after.get(&id(n));
            match (&goal.asked, before.get(&id(n))) {
                (Asked::Nothing, Some((share, missed))) => {
                    let missed = missed.filter(|_| will_be_dated);
                    prop_assert_eq!(now, Some(&(*share, missed)));
                }
                (Asked::Nothing, None) | (Asked::Drop, _) => prop_assert_eq!(now, None),
                (Asked::Set(_), _) => prop_assert!(now.is_some()),
            }
        }
    }
}
