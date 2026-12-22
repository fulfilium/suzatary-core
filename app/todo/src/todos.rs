//! A record as the agent reads it, as the block that shows it, and [`open_todos`], the dedup
//! reference.
//!
//! Absence is openness, so there is no open record to keep in sync. `untrusted` is required so a
//! provisional triage event cannot close or reprice a todo; content is folded from every actor.

use std::collections::BTreeMap;

use prodrome_data::event::TodoId;
use prodrome_data::instant::instant_of;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{FplError, Stores};
use prodrome_reading::groups::{Moves, Plan, located};
use prodrome_reading::view;
use prodrome_term::fpl::Outcome;
use prodrome_term::term::Term;
use prodrome_todo::payload::Payload as _;
use suzatary_record::record::{Authored, Node, Sides};
use suzatary_signatures::believed::{Believed, one_outcome, records};

use suzatary_base::escape::markup_text;
use suzatary_base::refusal::Refusal;
use suzatary_record::decoration::{DecorationError, block, render_verified, shown_of};

/// [`block::raise_block`]'s refusal is the caller's request being wrong.
fn refusal_of(DecorationError(message): &DecorationError) -> Refusal {
    Refusal::bad_request(message.clone())
}

pub(crate) fn render_todo(
    a: &Authored,
    state: Option<Outcome>,
    price: Option<f64>,
) -> Result<String, Refusal> {
    let row = shown_of(a, price, state);
    let (call, leading) = block::raise_block(&row).map_err(|e| refusal_of(&e))?;
    render_verified(&call, &leading)
}

/// `a` as its block shows it now, priced against the chain's history with its lifecycle.
pub fn render_current(
    sides: &Sides,
    at: Datetime,
    untrusted: &Untrusted,
    a: &Authored,
) -> Result<String, Refusal> {
    let believed = Believed::of(sides, at, untrusted)
        .map_err(|e| Refusal::internal(format!("the chain's specs could not be folded: {e}")))?;
    let levels = levels(sides, at, untrusted)?;
    render_todo(
        a,
        one_outcome(&believed.outcome(&a.todo)),
        value(&believed, &believed.stores(), &levels, a, at),
    )
}

/// The level of a situation by the plan, and any other todo's own fulfillment.
fn value(
    believed: &Believed,
    stores: &Stores,
    levels: &BTreeMap<TodoId, f64>,
    a: &Authored,
    at: Datetime,
) -> Option<f64> {
    if a.payload.is_situation() {
        levels.get(&a.todo).copied()
    } else {
        believed.value(stores, &a.todo, at)
    }
}

#[must_use]
pub fn current(nodes: &[Node], at: Datetime, todo: &str) -> Option<Authored> {
    let id = TodoId::new(todo).ok()?;
    records(nodes, at).remove(&id)?.into_iter().next()
}

/// One open todo as the agent sees it: `body` and `waiting_on` are plain text, since this row is
/// read, not rendered, and `priority` is its value at the query moment, never a compiled number.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenTodo {
    pub id: TodoId,
    pub kind: String,
    /// A situation's level by the plan, or another todo's own fulfillment, as `"12.34%"`. `None`
    /// where there is no number: a record with no spec (`∅`), one on a loop, or one that does not
    /// link.
    pub priority: Option<String>,
    pub body: String,
    /// The latest revision.
    pub spec: Option<Term>,
    pub waiting_on: Option<String>,
    pub authored_by: String,
}

/// Every todo the chain holds content for and confirmed history has not closed, as of `at`,
/// ordered by id.
pub fn open_todos(
    sides: &Sides,
    at: Datetime,
    untrusted: &Untrusted,
) -> Result<Vec<OpenTodo>, Refusal> {
    let believed = Believed::of(sides, at, untrusted)
        .map_err(|e| Refusal::internal(format!("the chain's specs could not be folded: {e}")))?;
    let stores = believed.stores();
    let levels = levels(sides, at, untrusted)?;
    Ok(believed
        .content
        .keys()
        .filter(|todo| believed.is_open(todo))
        .filter_map(|todo| Some((todo, believed.record(todo)?)))
        .map(|(todo, a)| OpenTodo {
            id: todo.clone(),
            kind: a.payload.kind.as_str().to_owned(),
            priority: value(&believed, &stores, &levels, a, at)
                .map(|value| format!("{:.2}%", value * 100.0)),
            body: markup_text(a.payload.body.as_str()),
            spec: believed
                .specs
                .get(todo)
                .and_then(|specs| specs.first())
                .cloned()
                .or_else(|| a.payload.spec().cloned()),
            waiting_on: if a.payload.waiting_on.as_str().is_empty() {
                None
            } else {
                Some(crate::view::string_text(a.payload.waiting_on.as_str()))
            },
            authored_by: a.actor.as_str().to_owned(),
        })
        .collect())
}

/// The level of each todo that counts, by the plan.
fn levels(
    sides: &Sides,
    at: Datetime,
    untrusted: &Untrusted,
) -> Result<BTreeMap<TodoId, f64>, Refusal> {
    let refused =
        |e: FplError| Refusal::internal(format!("the chain's levels could not be read: {e}"));
    let read = view::read_with(&sides.0, &sides.1, at, untrusted, &Stores::new())
        .map_err(|e| refused(e.into()))?;
    let plan = Plan::read_unpriced(
        &read.entries,
        instant_of(at),
        &Moves::of(&read.entries),
        &read.set,
    )
    .map_err(refused)?;
    Ok(read
        .entries
        .iter()
        .filter_map(|entry| Some((entry.key.clone(), plan.level(&located(entry))?)))
        .collect())
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::Actor;
    use prodrome_fpl::fpl;
    use suzatary_record::record::{TodoEvent, mk_authored, mk_source};

    use super::*;

    fn at(day: u32) -> Datetime {
        Datetime::new(2026, 9, day, 12, 30, 0, 0).expect("a real instant")
    }

    fn midnight(day: u32) -> Datetime {
        Datetime::new(2026, 9, day, 0, 0, 0, 0).expect("a real instant")
    }

    fn a_record(actor: &str) -> Authored {
        match mk_authored(
            "filething",
            at(7),
            actor,
            "todo",
            midnight(7),
            suzatary_record::record::MarkupSource::from_chain(r"File the \*permit\* renewal"),
            fpl::mk_flat(0.35).expect("a term"),
            vec!["Missing it is not recoverable.".to_owned()],
            "",
            suzatary_record::record::MarkupSource::empty(),
            None,
            Vec::new(),
            Vec::new(),
            "",
        )
        .expect("a record")
        {
            TodoEvent::Authored(record) => *record,
            _ => unreachable!("mk_authored answers an Authored"),
        }
    }

    fn untrusted() -> Untrusted {
        Untrusted::of([Actor::new("triage").expect("valid")])
    }

    /// A source out of a hostile email is still one argument: the fields are escaped on the way
    /// in, so the block parses back to itself.
    #[test]
    fn a_source_field_cannot_alter_the_block() {
        let mut record = a_record("triage");
        record.payload.source = Some(mk_source(
            suzatary_base::escape::escape_string("evil\") name").as_str(),
            suzatary_base::escape::escape_string("re: \\ hello").as_str(),
            midnight(6),
            "abc123",
            "",
            "",
        ));
        let text = render_todo(&record, None, Some(0.35)).expect("renders");
        assert!(text.contains("source: ("), "{text}");
        assert!(
            text.contains("datetime(day: 6, month: 9, year: 2026)"),
            "{text}"
        );
    }

    /// A provisional close closes nothing: the list reads the trusted fold.
    #[test]
    fn a_triage_completion_leaves_the_todo_open() {
        let events = vec![
            TodoEvent::Authored(Box::new(a_record("ada"))),
            prodrome_todo::event::mk_completed("filething", at(8), "triage", "").expect("an event"),
        ];
        let open = open_todos(
            suzatary_signatures::believed::Preview::chain(&events).sides(),
            at(9),
            &untrusted(),
        )
        .expect("folds");
        assert_eq!(open.len(), 1, "a triage completion is provisional");
    }
}
