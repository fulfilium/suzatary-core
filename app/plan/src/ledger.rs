//! What the store says about moves: each action closed done, with the moves in force when it
//! closed, and each situation's levels with the instant each was written.

use std::collections::BTreeMap;

use prodrome_dag::registers::fold;
use prodrome_data::event::TodoId;
use prodrome_data::instant::{Instant, instant_of};
use prodrome_data::moves::Move;
use prodrome_data::policy::Untrusted;
use prodrome_reading::fold::readings;
use prodrome_term::fpl::Outcome;
use prodrome_term::term::{KernelF, TermF};
use prodrome_todo::event::Effects;
use prodrome_todo::todo::Registers;
use suzatary_record::record::{Node, Record};

/// An action's moves, each as `(situation, move)`.
pub type Moves = Vec<(TodoId, Move)>;

/// The closes and the levels of a store read up to one instant.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ledger {
    /// Each action whose last ending is `Completed`, by that instant and its id, with the moves
    /// it held then. An action that moves nothing, or whose moves are in conflict or already
    /// missed, holds none.
    pub closed: BTreeMap<(Instant, TodoId), Moves>,
    /// For each situation, the bare levels its record held, by the instant each was written.
    pub levels: BTreeMap<TodoId, BTreeMap<Instant, f64>>,
}

impl Ledger {
    /// The ledger of `nodes` as they stand at `until`, under the chain's `untrusted` actors.
    #[must_use]
    pub fn of(nodes: &[Node], until: Instant, untrusted: &Untrusted) -> Ledger {
        let mut ledger = Ledger::default();
        for prodrome in fold(nodes).prodromes().values() {
            for (todo, stream) in prodrome {
                let schedule = readings(stream, Some(until), untrusted);
                ledger.close(todo, &schedule);
                ledger.level(todo, &schedule);
            }
        }
        ledger
    }

    fn close(&mut self, todo: &TodoId, schedule: &Schedule<'_>) {
        let Ok([Some(Outcome::Completed(at))]) =
            <[_; 1]>::try_from(schedule.last().outcomes().into_iter().collect::<Vec<_>>())
        else {
            return;
        };
        let Ok([effects]) = <[Effects; 1]>::try_from(schedule.at(at).effects_in_force()) else {
            return;
        };
        let moves: Moves = match effects {
            Effects::Open { moves } => moves.into_iter().collect(),
            Effects::Due { deadline, moves } if at <= instant_of(deadline) => moves
                .into_iter()
                .map(|(situation, outcome)| (situation, outcome.done()))
                .collect(),
            Effects::Due { .. } => Vec::new(),
        };
        if !moves.is_empty() {
            self.closed.insert((at, todo.clone()), moves);
        }
    }

    fn level(&mut self, todo: &TodoId, schedule: &Schedule<'_>) {
        let mut written = BTreeMap::new();
        for (_, registers) in schedule.knots() {
            let Ok([record]) = <[_; 1]>::try_from(registers.records()) else {
                continue;
            };
            if let TermF::Kernel(KernelF::Flat { value }) = record.payload.spec.out()
                && record.payload.is_situation()
            {
                written.insert(instant_of(record.at), *value);
            }
        }
        if !written.is_empty() {
            self.levels.insert(todo.clone(), written);
        }
    }
}

type Schedule<'a> = prodrome_term::schedule::Schedule<Registers<'a, Record>>;
