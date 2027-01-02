//! The plans a fixture's store can hold: situations with their levels, the groups over them, and
//! the actions that move them, so the box prices each action by what it does.

use std::cell::RefCell;

use chrono::Duration;
use prodrome_data::event::{Hash, TodoId};
use prodrome_data::level::Level;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_reading::work::Link;
use prodrome_term::fpl::{self, PRIORITY_POWER, mk_flat};
use prodrome_todo::event::mk_created;
use prodrome_todo::group::{Edge, Group};
use suzatary_base::zone::{Moment, Zone};
use suzatary_connect::cast::CAST;
use suzatary_record::moves::{Due as DueDay, MoveEdit, Moving};
use suzatary_record::record::{MarkupSource, TodoEvent, mk_authored};
use suzatary_record::todo::patch::Patch;
use suzatary_signatures::believed::Preview;
use suzatary_todo::work::revise_moves;

/// A goal the plan states a level for.
struct Situation {
    id: &'static str,
    title: &'static str,
    level: f64,
}

/// A group over situations or other groups.
struct Component {
    id: &'static str,
    title: &'static str,
    members: &'static [&'static str],
}

/// The end of an action's time, in days from now, and the level a missed one leaves its first
/// situation: one deadline has one say, so the others follow from it.
#[derive(Clone, Copy)]
struct Due {
    days: i64,
    missed: f64,
}

/// An action, and the level that each situation reaches once it is done. One that moves nothing has
/// a high fulfillment of its own.
struct Action {
    id: String,
    title: String,
    detail: &'static str,
    moves: Vec<(&'static str, f64)>,
    due: Option<Due>,
    /// What it waits on, as `waiting_on` spells it.
    waits: &'static str,
}

impl Action {
    fn new(id: &str, title: &str, moves: &[(&'static str, f64)]) -> Action {
        Action {
            id: id.to_owned(),
            title: title.to_owned(),
            detail: "",
            moves: moves.to_vec(),
            due: None,
            waits: "",
        }
    }

    fn due(self, days: i64, missed: f64) -> Action {
        Action {
            due: Some(Due { days, missed }),
            ..self
        }
    }

    fn waits(self, waits: &'static str) -> Action {
        Action { waits, ..self }
    }

    fn detail(self, detail: &'static str) -> Action {
        Action { detail, ..self }
    }
}

pub(super) struct Plan {
    situations: Vec<Situation>,
    components: Vec<Component>,
    actions: Vec<Action>,
}

/// Three situations under two groups and one root, and nine actions.
pub(super) fn planned() -> Plan {
    Plan {
        components: vec![
            HOUSEHOLD,
            RECORDS,
            Component {
                id: "plan",
                title: "The plan",
                members: &["household", "records"],
            },
        ],
        ..unrooted()
    }
}

/// The planned store without its root, so nothing is ranked.
pub(super) fn split() -> Plan {
    Plan {
        components: vec![HOUSEHOLD, RECORDS],
        ..unrooted()
    }
}

const HOUSEHOLD: Component = Component {
    id: "household",
    title: "The household",
    members: &["home", "garden"],
};
const RECORDS: Component = Component {
    id: "records",
    title: "The records",
    members: &["papers"],
};

/// The planned store without a group.
pub(super) fn unrooted() -> Plan {
    let situation = |id, title, level| Situation { id, title, level };
    Plan {
        situations: vec![
            situation("home", "The house keeps out the weather", 0.5),
            situation("garden", "The garden is ready for spring", 0.6),
            situation("papers", "The household papers are filed", 0.45),
        ],
        components: Vec::new(),
        actions: vec![
            Action::new(
                "roof",
                "Ask two roofers for a quote before the autumn rains",
                &[("home", 0.68), ("garden", 0.65)],
            ),
            Action::new("gutters", "Clear the gutters", &[("home", 0.6)]),
            Action::new(
                "seeds",
                "Order the seeds for the vegetable beds",
                &[("garden", 0.75)],
            ),
            Action::new("fence", "Paint the garden fence", &[("garden", 0.7)]),
            Action::new("boiler", "Book the boiler service", &[("home", 0.55)]),
            Action::new("annual", "File the annual return", &[("papers", 0.8)]).due(5, 0.2),
            Action::new(
                "receipts",
                "Sort last year's receipts into the folder",
                &[("papers", 0.5)],
            ),
            Action::new(
                "insurance",
                "Renew the house insurance and send the new certificate to the lender",
                &[("home", 0.55), ("papers", 0.5)],
            ),
            Action::new("novel", "Read the novel for the book club", &[]),
        ],
    }
}

/// Sixty actions over nine situations, as a person's store is after some months: long titles, four
/// deadlines ahead and two missed, two actions that wait on others, and one that serves two
/// situations.
pub(super) fn stall() -> Plan {
    let situation = |id, title, level| Situation { id, title, level };
    let situations = vec![
        situation("trade", "The stall may trade", 0.6),
        situation("insured", "We are insured", 0.74),
        situation("shelves", "The shelves are stocked", 0.7),
        situation("books", "The books balance", 0.58),
        situation("taxes", "Taxes are filed", 0.68),
        situation("kitchen", "The kitchen works", 0.55),
        situation("roof", "The roof keeps the rain out", 0.8),
        situation("teeth", "My teeth are looked after", 0.64),
        situation("spanish", "I can hold a talk in Spanish", 0.72),
    ];
    let components = vec![
        Component {
            id: "stall",
            title: "The stall earns its keep",
            members: &["trade", "insured", "shelves", "books", "taxes"],
        },
        Component {
            id: "house",
            title: "The house is sound",
            members: &["kitchen", "roof"],
        },
        Component {
            id: "self",
            title: "I am well",
            members: &["teeth", "spanish"],
        },
        Component {
            id: "all",
            title: "Everything",
            members: &["stall", "house", "self"],
        },
    ];
    let actions = urgent().into_iter().chain(small(&situations)).collect();
    Plan {
        situations,
        components,
        actions,
    }
}

/// The stall's actions with a date, a wait or two situations, and the ones beside them.
fn urgent() -> Vec<Action> {
    vec![
        Action::new(
            "licence",
            "Send the stall licence renewal to the council, with the new insurance certificate and \
             the signed form in one envelope",
            &[("trade", 0.9), ("insured", 0.8)],
        )
        .due(3, 0.1)
        .detail("The council takes the form by post alone. The envelope needs two stamps."),
        Action::new(
            "reference",
            "Find the letter with the tax reference, in the blue folder or in the box under the \
             stairs, and copy the number down",
            &[("taxes", 0.7)],
        ),
        Action::new("return", "File the tax return", &[("taxes", 0.95)])
            .due(38, 0.3)
            .waits("todo:life/reference"),
        Action::new(
            "dentist",
            "Book the dentist for the check-up and ask whether the broken filling can be repaired \
             at the same visit instead",
            &[("teeth", 0.8)],
        )
        .due(15, 0.5),
        Action::new(
            "hinge",
            "Order the replacement hinge for the oven door from the maker's shop, after measuring \
             the old one, because the first one did not fit",
            &[("kitchen", 0.65)],
        ),
        Action::new(
            "collect",
            "Collect the oven hinge from the depot",
            &[("kitchen", 0.65)],
        )
        .waits("todo:life/hinge"),
        Action::new(
            "match",
            "Match receipts to the accounts",
            &[("books", 0.79)],
        ),
        Action::new(
            "jars",
            "Order the jars for the winter market before the maker closes for the holidays",
            &[("shelves", 0.74)],
        )
        .due(-3, 0.6),
        Action::new(
            "labels",
            "Print the new labels for the jam",
            &[("shelves", 0.73)],
        )
        .due(-6, 0.65),
        Action::new(
            "supplier",
            "Agree the spring prices with the fruit supplier",
            &[("shelves", 0.74)],
        )
        .due(25, 0.55)
        .waits("their price list"),
        Action::new("reading", "Read the novel for the book club", &[]),
    ]
}

/// The stall's small actions: each task over each thing, for a gain of a few points.
fn small(situations: &[Situation]) -> Vec<Action> {
    let tasks = [
        ("Write down what is left of", 0.01),
        ("Ask for a second price for", 0.02),
        ("Put away and label", 0.03),
        ("Check with a neighbour about", 0.01),
        ("Set a day in January for", 0.02),
        ("Take a photograph of", 0.03),
        ("Throw away what is broken of", 0.01),
    ];
    let things = [
        ("shelves", "the paper bags and the string"),
        ("books", "the invoices of the autumn fair"),
        ("kitchen", "the shelf above the cooker"),
        ("roof", "the loose tile over the porch"),
        ("teeth", "the plan the dentist wrote"),
        ("spanish", "the evening class at the library"),
        ("insured", "the cover for the new trailer"),
    ];
    let mut actions = Vec::new();
    for (row, (task, gain)) in tasks.iter().enumerate() {
        for (column, (goal, thing)) in things.iter().enumerate() {
            actions.extend(situations.iter().filter(|s| s.id == *goal).map(|s| {
                Action::new(
                    &format!("small-{row}-{column}"),
                    &format!("{task} {thing}"),
                    &[(s.id, s.level + gain)],
                )
            }));
        }
    }
    actions
}

impl Plan {
    /// The ids of its actions, all open.
    pub(super) fn actions(&self) -> Vec<String> {
        self.actions
            .iter()
            .map(|action| action.id.clone())
            .collect()
    }

    /// What a person says of `action`: the level of each goal with it done, and its deadline with
    /// the level once that has passed.
    fn moving(action: &Action, now: fpl::Instant) -> anyhow::Result<Moving> {
        let missed = action.due.map(|due| Level::new(due.missed)).transpose()?;
        let links = action
            .moves
            .iter()
            .enumerate()
            .map(|(place, (situation, done))| {
                Ok(MoveEdit::Set(Link {
                    goal: TodoId::new(*situation)?,
                    now: None,
                    done: Some(Level::new(*done)?),
                    missed: missed.filter(|_| place == 0),
                }))
            });
        Ok(Moving {
            todo: action.id.clone(),
            edits: links.collect::<anyhow::Result<_>>()?,
            due: action.due.map_or(Patch::Keep, |due| {
                Patch::Set(DueDay::Day(Zone::UTC.day(now + Duration::days(due.days))))
            }),
            why: String::new(),
        })
    }

    /// Writes the plan through `write`, each todo born at `born_at` and authored at `made_at`.
    pub(super) fn write<E: std::error::Error + Send + Sync + 'static>(
        &self,
        write: &impl Fn(TodoEvent) -> Result<Hash, E>,
        now: fpl::Instant,
        born_at: Datetime,
        made_at: Datetime,
    ) -> anyhow::Result<()> {
        let owner = CAST.owner.actor;
        let held = RefCell::new(Preview::of(Vec::new())?);
        let write = |event: TodoEvent| {
            held.borrow_mut().ahead(event.clone())?;
            write(event).map_err(anyhow::Error::from)
        };
        let record = |id: &str, kind, title: &str, detail: &str, spec, waits: &str| {
            write(mk_created(id, born_at, owner, "", "")?)?;
            write(mk_authored(
                id,
                made_at,
                owner,
                kind,
                made_at,
                MarkupSource::from_chain(title),
                spec,
                vec!["a todo of the plan".to_owned()],
                waits,
                MarkupSource::from_chain(detail),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )?)?;
            anyhow::Ok(())
        };
        for Situation { id, title, level } in &self.situations {
            record(
                id,
                suzatary_record::role::SITUATION,
                title,
                "",
                mk_flat(*level)?,
                "",
            )?;
        }
        for Component { id, title, members } in &self.components {
            let edges = members
                .iter()
                .map(|id| Ok(Edge::to(TodoId::new(*id)?)))
                .collect::<anyhow::Result<Vec<_>>>()?;
            let spec = Group::new(PRIORITY_POWER, edges)?.term().clone();
            record(id, "todo", title, "", spec, "")?;
        }
        for action in &self.actions {
            let serves = !action.moves.is_empty();
            let spec = if serves {
                fpl::mk_absent()
            } else {
                mk_flat(0.9)?
            };
            record(
                &action.id,
                "todo",
                &action.title,
                action.detail,
                spec,
                action.waits,
            )?;
            if serves {
                let moment = Moment {
                    at: made_at,
                    zone: Zone::UTC,
                };
                let moving = Self::moving(action, now)?;
                let sides = held.borrow().sides().clone();
                let events = revise_moves(&sides, &moving, moment, owner, &Untrusted::none())
                    .map_err(|refused| anyhow::anyhow!("{}: {refused:?}", action.id))?;
                for event in events {
                    write(event)?;
                }
            }
        }
        Ok(())
    }
}
