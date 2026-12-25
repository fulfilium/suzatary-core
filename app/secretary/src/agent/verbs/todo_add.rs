use std::marker::PhantomData;
use suzatary_inbox::secretary::addition::{Addition, Provenance};

use prodrome_fpl::fpl;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::Written;
use crate::agent::sourced::Sourced;
use crate::agent::{Holds, Named};
use crate::verb::{Chained, Verb};
use suzatary_base::refusal::Refusal;
use suzatary_inbox::priced::{Priced, day_of};
use suzatary_inbox::secretary::changes::Act;
use suzatary_inbox::secretary::episode::Episode;
use suzatary_inbox::verb::Caught;
use suzatary_record::todo::TodoFields;

/// Author a new todo, as the surface writes.
pub struct TodoAdd<S>(PhantomData<S>);

/// The secretary names a todo by its id.
#[derive(Deserialize, JsonSchema)]
pub struct ById {
    todo_id: String,
}

impl Named for ById {
    fn todo_id(self) -> Result<String, Refusal> {
        Ok(self.todo_id)
    }
}

/// Triage names a todo by its id, or, for a note that something fails, by the failure.
#[derive(Deserialize, JsonSchema)]
pub struct ByIdOrFailure {
    todo_id: Option<String>,
    failing: Option<String>,
    failing_since: Option<String>,
}

impl Named for ByIdOrFailure {
    fn todo_id(self) -> Result<String, Refusal> {
        match (self.todo_id, self.failing, self.failing_since) {
            (Some(id), None, None) => Ok(id),
            (None, Some(thing), Some(since)) => {
                Episode::new(&thing, day_of(&since, "failing_since")?)
                    .map(|episode| episode.todo_id())
                    .ok_or_else(|| Refusal::bad_request("`failing` names nothing"))
            }
            _ => Err(Refusal::bad_request(
                "give `todo_id`, or `failing` with `failing_since` and no `todo_id`",
            )),
        }
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct TodoAddArgs<N> {
    #[serde(flatten)]
    name: Box<N>,
    body: String,
    rationale: String,
    #[serde(flatten)]
    priced: Priced,
    #[serde(default)]
    detail: String,
    waiting_on: Option<String>,
    #[serde(default)]
    source_sender: Caught<Option<String>>,
    #[serde(default)]
    source_subject: Caught<Option<String>>,
    #[serde(default)]
    source_date: Caught<Option<String>>,
    #[serde(default)]
    source_hash: Caught<Option<String>>,
    date: Option<String>,
    parent: Option<String>,
    /// What the todo does for its goals, comma-separated: `+goal=0.7` says that the situation
    /// `goal` stands at 0.7 once the todo is done, all else as it is now, so the level is above
    /// the one it has now; `+goal=0.7/0.4` also says that it stands at 0.4 if the todo misses its
    /// deadline, which a todo with a deadline needs for each goal.
    moves: Option<String>,
    /// The todo's deadline: a day, or `none`.
    due: Option<String>,
}

impl<N: Named> TodoAddArgs<N> {
    /// The add, and the moves of the todo it adds where the call names any.
    fn acts(self) -> Result<Vec<Act>, Refusal> {
        let todo = self.name.todo_id()?;
        let source = Sourced {
            sender: self.source_sender,
            subject: self.source_subject,
            date: self.source_date,
            hash: self.source_hash,
        }
        .source()?;
        let created = self
            .date
            .as_deref()
            .map(|text| {
                fpl::datetime_of(chrono::NaiveDateTime::from(day_of(text, "date")?))
                    .map_err(|failed| Refusal::bad_request(failed.to_string()))
            })
            .transpose()?;
        let moves = match (self.moves, self.due) {
            (None, None) => None,
            (moves, due) => Some(Act::Moves {
                todo: todo.clone(),
                moves: moves.unwrap_or_default(),
                due: due.into(),
                why: self.rationale.clone(),
            }),
        };
        let add = Act::Add(Addition {
            todo,
            fields: TodoFields {
                body: self.body,
                rationale: self.rationale,
                kind: suzatary_record::todo::fields::plain_kind(),
                category: String::new(),
                price: self.priced.price()?,
                detail: self.detail,
                waiting_on: self.waiting_on.unwrap_or_default(),
            },
            from: Provenance {
                source,
                created,
                parent: self.parent,
            },
        });
        Ok(std::iter::once(add).chain(moves).collect())
    }
}

impl<S: Holds> Verb for TodoAdd<S> {
    type Surface = S;
    type Args = Chained<Written<TodoAddArgs<S::Name>, S::Filing>>;
    type Answer = Value;
    const NAME: &'static str = "todo_add";
    const DESCRIPTION: &'static str = S::SAYS.todo_add;

    fn run(call: &S::Call<'_>, Chained(written): Self::Args) -> Result<Value, Refusal> {
        S::write(call, written.args.acts()?, written.filing)
    }
}
