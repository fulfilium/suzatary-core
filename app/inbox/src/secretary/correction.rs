//! A correction of a changeset that waits for a tap: each act says something else about the same
//! todo, or goes because it changes nothing.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;

use crate::priced::percent;
use crate::secretary::changes::{self, Act, Building, Changeset};
use crate::secretary::proposal::{Draft, Reasons};
use crate::secretary::saying::{Remark, Saying};
use suzatary_base::refusal::{Refusal, shown};
use suzatary_record::moves::{MoveEdit, text};
use suzatary_record::todo::{Cycle, Patch, Price, TodoFields, TodoPatch};
use suzatary_signatures::believed::Preview;

/// What one change should say instead, in the fields it already states. A todo, a kind of act and
/// a store are no fields here, so a correction cannot name another.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Restated {
    /// The number of the change on its card, from 1.
    change: usize,
    body: Option<String>,
    detail: Option<String>,
    detail_append: Option<String>,
    rationale: Option<String>,
    waiting_on: Option<String>,
    cycle_from_priority: Option<String>,
    cycle_to_priority: Option<String>,
    note: Option<String>,
    /// For each goal the change already sets, its level as `0.7` or `0.7/0.4`.
    #[serde(default)]
    levels: BTreeMap<String, String>,
    /// `YYYY-MM-DD` or `none`.
    due: Option<String>,
    why: Option<String>,
}

/// A correction as it is asked for.
#[derive(Debug, Clone)]
pub struct Correction {
    pub changes: Vec<Restated>,
    /// The numbers of the changes that change nothing, which go.
    pub drop: Vec<usize>,
    /// The card's reason, said again.
    pub reason: Option<String>,
}

impl Correction {
    /// The card that `changeset` and `reasons` make once corrected: the same chain, the same
    /// sources and the acts that stay, in order.
    ///
    /// # Errors
    /// [`Refusal::bad_request`] for a change the card does not hold, a field a change does not
    /// state, a dropped change that changes something, and a correction that leaves nothing.
    pub fn of(
        &self,
        changeset: &Changeset,
        reasons: &Reasons,
        chain: &Preview,
        building: &Building<'_>,
    ) -> Result<(Changeset, Reasons), Refusal> {
        let mut acts = changeset.acts().to_vec();
        for restated in &self.changes {
            let act = numbered(restated.change, acts.len()).map(|index| &mut acts[index])?;
            restated.clone().onto(act)?;
        }
        let acts = self.kept(changeset.chain(), acts, chain, building)?;
        let corrected = Changeset::new(changeset.chain(), acts).map_err(|_| {
            Refusal::bad_request(
                "no change would be left on the card: withdraw it with `triage_withdraw`",
            )
        })?;
        let reasons_now = said_again(reasons, self.reason.as_deref())?;
        Ok((corrected, reasons_now))
    }

    fn kept(
        &self,
        name: &str,
        acts: Vec<Act>,
        chain: &Preview,
        building: &Building<'_>,
    ) -> Result<Vec<Act>, Refusal> {
        if self.drop.is_empty() {
            return Ok(acts);
        }
        let dropped = self
            .drop
            .iter()
            .map(|number| numbered(*number, acts.len()))
            .collect::<Result<Vec<_>, _>>()?;
        let idle = changes::idle(name, &acts, chain, building)?;
        if let Some(index) = dropped.iter().find(|index| !idle.contains(index)) {
            return Err(Refusal::bad_request(format!(
                "change {} changes {}, so it stays on the card",
                index + 1,
                acts[*index].todo(),
            )));
        }
        Ok(acts
            .into_iter()
            .enumerate()
            .filter(|(index, _)| !dropped.contains(index))
            .map(|(_, act)| act)
            .collect())
    }
}

/// What a mail the box refused should say instead. Who it goes to, the account it leaves from and
/// what it carries are no fields here: the round that writes it reads words anyone can send.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestatedMail {
    subject: Option<String>,
    body: Option<String>,
}

impl RestatedMail {
    #[must_use]
    pub fn of(self, draft: &Draft) -> Draft {
        let mut draft = draft.clone();
        let Self {
            mut subject,
            mut body,
        } = self;
        over(&mut subject, &mut draft.subject);
        over(&mut body, &mut draft.body);
        draft
    }
}

/// `reasons` with `reason` as its words, where one is given, and the same sources.
///
/// # Errors
/// [`Refusal::bad_request`] for a reason that says nothing.
pub fn said_again(reasons: &Reasons, reason: Option<&str>) -> Result<Reasons, Refusal> {
    match reason {
        None => Ok(reasons.clone()),
        Some(reason) => Reasons::new(reason.trim(), reasons.sources().to_vec())
            .map_err(|failed| Refusal::bad_request(failed.to_string())),
    }
}

/// The index of change `number` on a card of `held` changes.
fn numbered(number: usize, held: usize) -> Result<usize, Refusal> {
    number
        .checked_sub(1)
        .filter(|index| *index < held)
        .ok_or_else(|| {
            Refusal::bad_request(format!(
                "the card has no change {number}: it holds {held}, numbered from 1"
            ))
        })
}

impl Restated {
    /// Writes each field over what `act` states there. Each arm takes the fields its act can
    /// state, and a field that is left is refused.
    fn onto(mut self, act: &mut Act) -> Result<(), Refusal> {
        match act {
            Act::Add(addition) => self.add(&mut addition.fields)?,
            Act::Update(revision) => self.update(&mut revision.fields)?,
            Act::Complete { note, .. }
            | Act::Cancel { note, .. }
            | Act::Reopen { note, .. }
            | Act::Tend { note, .. } => over(&mut self.note, note),
            Act::Moves {
                moves, due, why, ..
            } => {
                self.relevel(moves)?;
                over_set(&mut self.due, due);
                over(&mut self.why, why);
            }
            Act::Reprice { rationale, .. } => over(&mut self.rationale, rationale),
            Act::Situation { title, why, .. } => {
                over(&mut self.body, title);
                over(&mut self.why, why);
            }
            Act::Note(Remark { saying, .. }) => match saying {
                Saying::New { words, .. } | Saying::Revise { words, .. } => {
                    over(&mut self.note, words);
                }
                Saying::Retire { .. } => {}
            },
            Act::Members { .. } => {}
        }
        match self.left() {
            None => Ok(()),
            Some(field) => Err(Refusal::bad_request(format!(
                "change {} is to {} {} and states no {field}: a correction says again what a \
                 change states, and adds nothing to it",
                self.change,
                act.word(),
                act.todo(),
            ))),
        }
    }

    fn add(&mut self, fields: &mut TodoFields) -> Result<(), Refusal> {
        over(&mut self.body, &mut fields.body);
        over(&mut self.detail, &mut fields.detail);
        over(&mut self.rationale, &mut fields.rationale);
        over(&mut self.waiting_on, &mut fields.waiting_on);
        fields
            .price
            .as_mut()
            .map_or(Ok(()), |price| self.cycle(price))
    }

    fn update(&mut self, fields: &mut TodoPatch) -> Result<(), Refusal> {
        over_set(&mut self.body, &mut fields.body);
        over_set(&mut self.detail, &mut fields.detail);
        over_set(&mut self.detail_append, &mut fields.detail_append);
        over_set(&mut self.rationale, &mut fields.rationale);
        over_set(&mut self.waiting_on, &mut fields.waiting_on);
        match &mut fields.price {
            Patch::Keep => Ok(()),
            Patch::Set(price) => self.cycle(price),
        }
    }

    fn cycle(&mut self, price: &mut Price) -> Result<(), Refusal> {
        let (Price::Recur(cycle) | Price::Periodic(cycle)) = price;
        let Cycle {
            days: _,
            from_percent,
            to_percent,
        } = cycle;
        if let Some(from) = self.cycle_from_priority.take() {
            *from_percent = percent(&from, "cycle_from_priority")?;
        }
        if let Some(to) = self.cycle_to_priority.take() {
            *to_percent = percent(&to, "cycle_to_priority")?;
        }
        Ok(())
    }

    fn relevel(&mut self, moves: &mut String) -> Result<(), Refusal> {
        let edits = text::edits(moves)
            .map_err(Refusal::bad_request)?
            .into_iter()
            .map(|edit| match edit {
                MoveEdit::Set(link) => match self.levels.remove(link.goal.as_str()) {
                    Some(level) => text::move_edit(&format!("+{}={level}", link.goal.as_str())),
                    None => Ok(MoveEdit::Set(link)),
                },
                MoveEdit::Drop(goal) => Ok(MoveEdit::Drop(goal)),
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(Refusal::bad_request)?;
        *moves = edits
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        Ok(())
    }

    /// A field no arm took, by its name.
    fn left(&self) -> Option<String> {
        let Restated {
            change: _,
            body,
            detail,
            detail_append,
            rationale,
            waiting_on,
            cycle_from_priority,
            cycle_to_priority,
            note,
            levels,
            due,
            why,
        } = self;
        [
            ("body", body),
            ("detail", detail),
            ("detail_append", detail_append),
            ("rationale", rationale),
            ("waiting_on", waiting_on),
            ("cycle_from_priority", cycle_from_priority),
            ("cycle_to_priority", cycle_to_priority),
            ("note", note),
            ("due", due),
            ("why", why),
        ]
        .into_iter()
        .find_map(|(name, field)| field.is_some().then(|| name.to_owned()))
        .or_else(|| {
            levels
                .keys()
                .next()
                .map(|goal| format!("level for {}", shown(goal)))
        })
    }
}

fn over(said: &mut Option<String>, stated: &mut String) {
    if let Some(said) = said.take() {
        *stated = said;
    }
}

fn over_set(said: &mut Option<String>, stated: &mut Patch<String>) {
    if let Patch::Set(stated) = stated {
        over(said, stated);
    }
}
