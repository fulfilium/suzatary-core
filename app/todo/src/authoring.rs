//! Building `Authored` records from typed fields. Pure: it builds a record, and the caller
//! appends it.
//!
//! A todo's body and detail are markup, admitted through [`MarkupSource::checked`] whoever writes
//! them; a blocker stays a string, escaped as data. Callers differ in the actor only, so a
//! refusal has one spelling.

use std::sync::LazyLock;

use chrono::{Duration, NaiveDate};
use prodrome_data::event::TodoId;
use prodrome_data::instant::instant_of;
use prodrome_data::policy::{Everything, Untrusted};
use prodrome_fpl::fpl;
use prodrome_reading::fold;
use prodrome_term::term::{KernelF, Term, TermF};
use prodrome_todo::event::mk_spec_revised;
use prodrome_todo::group::Edge;
use regex::Regex;
use suzatary_record::record::{
    Authored, MarkupSource, Sides, Source, SubTodo, TodoEvent, mk_authored,
};

use suzatary_base::capability::{Datetime, Typeset};
use suzatary_base::escape::escape_string;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::Moment;
use suzatary_record::todo::{Cycle, Patch, TodoFields, TodoPatch};
use suzatary_signatures::believed::Believed;

use crate::held::Held;
use crate::members::{Parent, recompose};
use crate::undo::Stated;
use crate::waits::Waits;

/// A todo id, as authoring spells one: narrower than the chain's `[a-z0-9_-]+`, because ids
/// are referenced by hand forever.
static ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A[a-z][a-z0-9]{2,63}\z").expect("a literal pattern"));

pub(crate) const ID_CHARS: usize = 24;

/// An id from its action line: its ASCII letters and digits after leading digits, or a digest where
/// under three are left, as in Greek or Arabic.
#[must_use]
pub fn slug(body: &str) -> String {
    let joined: String = body
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let trimmed = joined.trim_start_matches(|c: char| c.is_ascii_digit());
    if trimmed.len() < 3 {
        let mut digest = suzatary_base::answer::sha(body);
        digest.truncate(ID_CHARS - 1);
        return format!("t{digest}");
    }
    suzatary_base::spelling::shorten(trimmed, ID_CHARS).to_owned()
}

/// `base`, or the first `base<n>` the chain has never mentioned: no id is used twice, a cancelled
/// todo's included.
#[must_use]
pub fn fresh_id(base: &str, known: &std::collections::BTreeSet<String>) -> String {
    let mut id = base.to_owned();
    let mut n = 1u32;
    while known.contains(&id) {
        n += 1;
        let suffix = n.to_string();
        let head: String = base
            .chars()
            .take(ID_CHARS.saturating_sub(suffix.len()))
            .collect();
        id = head + &suffix;
    }
    id
}

use suzatary_record::decoration::KINDS;

/// What an edit that changes nothing is told.
const UNCHANGED: &str = "nothing to save, this is what the todo already says";

/// A cycle in force in a term, by what starts each round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recurrence {
    /// Each pass starts it again.
    AfterAPass(Cycle),
    OnTheCalendar(Cycle),
}

impl Recurrence {
    /// The first in `term` at `now`; `None` where nothing recurs or the body is not a ramp
    /// `Cycle::ramp` wrote.
    #[must_use]
    pub fn in_force(term: &Term, now: fpl::Instant) -> Option<Recurrence> {
        match term.out() {
            TermF::Kernel(KernelF::Recur { term: body, .. }) => {
                ramp_of(body).map(Recurrence::AfterAPass)
            }
            TermF::Kernel(KernelF::Periodic {
                period, term: body, ..
            }) => ramp_of(body)
                .filter(|cycle| Duration::days(cycle.days.into()) == *period)
                .map(Recurrence::OnTheCalendar),
            TermF::Kernel(KernelF::Piecewise(schedule)) => {
                Recurrence::in_force(schedule.at(now), now)
            }
            other => other
                .children()
                .into_iter()
                .find_map(|child| Recurrence::in_force(child, now)),
        }
    }

    /// Every how many days it is due.
    #[must_use]
    pub fn days(self) -> u32 {
        match self {
            Recurrence::AfterAPass(cycle) => cycle.every_days().unwrap_or(cycle.days),
            Recurrence::OnTheCalendar(cycle) => cycle.days,
        }
    }

    /// "every 60 days after a pass, from 100% to 30%".
    #[must_use]
    pub fn words(self) -> String {
        let days = self.days();
        match self {
            Recurrence::AfterAPass(cycle) if cycle.every_days().is_some() => {
                format!("every {days} days after a pass")
            }
            Recurrence::AfterAPass(cycle) => {
                format!("every {days} days after a pass, {}", ends(cycle))
            }
            Recurrence::OnTheCalendar(cycle) => {
                format!("every {days} days on the calendar, {}", ends(cycle))
            }
        }
    }
}

fn ends(cycle: Cycle) -> String {
    format!("from {}% to {}%", cycle.from_percent, cycle.to_percent)
}

/// The cycle whose ramp `body` is.
fn ramp_of(body: &Term) -> Option<Cycle> {
    let TermF::Kernel(KernelF::Curve { points }) = body.out() else {
        return None;
    };
    let [start, end] = points.as_slice() else {
        return None;
    };
    let percent = |value: f64| format!("{:.0}", value * 100.0).parse().ok();
    Some(Cycle {
        days: u32::try_from((end.at - start.at).num_days()).ok()?,
        from_percent: percent(start.value)?,
        to_percent: percent(end.value)?,
    })
}

#[derive(Debug, Clone)]
pub struct NewTodo {
    /// The id, checked against `ID`.
    pub todo: String,
    pub fields: TodoFields,
    pub source: Option<Source>,
    pub subtodos: Vec<SubTodo>,
}

/// The rationale as comment lines of about 72 columns. Required: it is the only record of why
/// a number is what it is.
pub fn wrap(rationale: &str) -> Result<Vec<String>, Refusal> {
    if rationale.trim().is_empty() {
        return Err(Refusal::bad_request(
            "rationale is required: say WHY this priority, in one sentence. It is \
             recorded as the comment above it and is the only record of the reasoning.",
        ));
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in rationale.split_whitespace() {
        if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > 72 {
            lines.push(std::mem::take(&mut current));
            current.push_str(word);
        } else if current.is_empty() {
            current.push_str(word);
        } else {
            current.push(' ');
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    Ok(lines)
}

/// A field's markup through the one door, or the refusal naming the field and where typst
/// stopped; every writer's markup comes here.
pub fn admitted(field: &str, text: &str, typeset: &dyn Typeset) -> Result<MarkupSource, Refusal> {
    MarkupSource::checked(text, typeset).map_err(|refused| {
        Refusal::bad_request(format!(
            "{field} is typst markup, and this is not markup this box renders: {}",
            refused.said(text)
        ))
    })
}

/// A new todo's kind and id, which an edit does not recheck: an edit of a todo created before
/// [`ID`] tightened would be refused.
fn checked_kind_and_id(kind: &str, todo: &str) -> Result<(), Refusal> {
    if !KINDS.contains(&kind) {
        return Err(Refusal::bad_request(format!(
            "kind must be one of {:?}, got {}",
            sorted(KINDS),
            shown(kind)
        )));
    }
    if !ID.is_match(todo) {
        return Err(Refusal::bad_request(format!(
            "todo_id must be 3-64 lowercase letters/digits starting with a letter, \
             got {} — ids are referenced by mark and record, so no punctuation, \
             spaces or capitals",
            shown(todo)
        )));
    }
    Ok(())
}

fn sorted(names: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
    out.sort();
    out
}

/// A new todo's `Authored` record, created on the day of `at`.
pub fn build_todo(
    new: &NewTodo,
    now: Moment,
    actor: &str,
    waits: &Waits,
    typeset: &dyn Typeset,
) -> Result<TodoEvent, Refusal> {
    let fields = &new.fields;
    if fields.body.trim().is_empty() {
        return Err(Refusal::bad_request(
            "body is the action line and cannot be empty",
        ));
    }
    checked_kind_and_id(&fields.kind, &new.todo)?;
    let created = created_on(now)?;
    let body = admitted("body", &fields.body, typeset)?;
    waits.admit(&new.todo, &fields.waiting_on)?;
    let waiting_on = if fields.waiting_on.is_empty() {
        String::new()
    } else {
        escape_string(&fields.waiting_on).as_str().to_owned()
    };
    let detail = if fields.detail.trim().is_empty() {
        MarkupSource::empty()
    } else {
        admitted("detail", &fields.detail, typeset)?
    };
    // A reason explains a number, and a todo with no cycle has none.
    let rationale = if fields.price.is_some() {
        wrap(&fields.rationale)?
    } else {
        Vec::new()
    };
    mk_authored(
        &new.todo,
        now.at,
        actor,
        &fields.kind,
        created,
        body,
        fields.spec(&new.todo, now)?,
        rationale,
        &waiting_on,
        detail,
        new.source.clone(),
        new.subtodos.clone(),
        Vec::new(),
        "",
    )
    .map_err(|e| Refusal::bad_request(e.to_string()))
}

/// The owner's day, stored as that day's midnight: `created` is a day.
fn created_on(now: Moment) -> Result<Datetime, Refusal> {
    fpl::datetime_of(now.today().and_time(chrono::NaiveTime::MIN))
        .map_err(|e| Refusal::bad_request(e.to_string()))
}

/// A price and the reason for it.
type Priced = (Term, Vec<String>);

/// The spec the change writes, and the rationale of its record. A change that states no number
/// writes no spec, a new rationale alone included: the reason is words of the record, and a spec
/// written beside it would judge the todo anew. A new price needs a fresh rationale, since the
/// old sentence beside a new number reads as reviewed reasoning and is not.
fn repricing(before: &Held, edit: &TodoPatch, now: Moment) -> Result<Priced, Refusal> {
    let todo = before.record().header.todo.as_str();
    if let Patch::Set(to) = edit.defer_to {
        if !edit.price.is_keep() {
            return Err(Refusal::bad_request(
                "give at most one of priority or defer_to — a deferral carries no \
                 number of its own, so a fresh price and a deferral cannot both \
                 land on one edit",
            ));
        }
        let deferred = before.respec(|spec| {
            let parent = Parent::of(spec);
            let Some(own) = parent.own() else {
                return Err(Refusal::bad_request(format!(
                    "{} has no priority to defer",
                    shown(todo)
                )));
            };
            let deferred = defer(own, to, now)?;
            parent.priced(todo, deferred)
        })?;
        return Ok((deferred, wrap(&format!("deferred to {to}"))?));
    }
    let Patch::Set(price) = &edit.price else {
        let Patch::Set(rationale) = &edit.rationale else {
            return Ok((fpl::mk_absent(), before.record().payload.rationale.clone()));
        };
        if before
            .specs()
            .iter()
            .all(|spec| Parent::of(spec).own().is_none())
        {
            return Err(Refusal::bad_request(format!(
                "{} has no priority to annotate",
                shown(todo)
            )));
        }
        return Ok((fpl::mk_absent(), wrap(rationale)?));
    };
    let Some(rationale) = edit.rationale.set().filter(|r| !r.trim().is_empty()) else {
        return Err(Refusal::bad_request(
            "changing priority requires a rationale: the comment above the number \
             is the only record of why, and leaving the old one in place beside a \
             new number misrepresents it as reviewed",
        ));
    };
    Ok((
        before.respec(|spec| {
            let parent = Parent::of(spec);
            let term = price.term(todo, now, parent.own())?;
            parent.priced(todo, term)
        })?,
        wrap(rationale)?,
    ))
}

/// A deferral: `Piecewise(Flat(1.0), [(to, term)])` with `term` unshifted; deferring again
/// replaces the deferral. Refused for a day not after today.
pub fn defer(term: &Term, to: NaiveDate, now: Moment) -> Result<Term, Refusal> {
    let today = now.today();
    if to <= today {
        return Err(Refusal::bad_request(format!(
            "defer to a date after today ({today}), got {to}"
        )));
    }
    let to_instant = now.zone.start(to);
    let inner = already_deferred(term)
        .cloned()
        .unwrap_or_else(|| term.clone());
    let head = fpl::mk_flat(1.0).map_err(|e| Refusal::bad_request(e.to_string()))?;
    fpl::mk_piecewise(head, vec![(to_instant, inner)])
        .map_err(|e| Refusal::bad_request(e.to_string()))
}

/// The deferred term, if `term` is exactly one deferral's shape (`Flat(1.0)` head, one piece),
/// so [`defer`] replaces it instead of nesting.
fn already_deferred(term: &Term) -> Option<&Term> {
    let TermF::Kernel(KernelF::Piecewise(schedule)) = term.out() else {
        return None;
    };
    let [(_, inner)] = schedule.knots() else {
        return None;
    };
    let TermF::Kernel(KernelF::Flat { value }) = schedule.head().out() else {
        return None;
    };
    if (value - 1.0).abs() < 1e-9 {
        Some(inner)
    } else {
        None
    }
}

/// The todo's record with the patch's fields changed; prose is escaped as on the way in.
///
/// `note` is the write's own why (`Record.note`); only a person's edit in the app passes one.
pub fn update_todo(
    held: &Held,
    edit: &TodoPatch,
    now: Moment,
    actor: &str,
    waits: &Waits,
    note: &str,
    typeset: &dyn Typeset,
) -> Result<TodoEvent, Refusal> {
    if edit.is_empty() {
        return Err(Refusal::bad_request(UNCHANGED));
    }
    if !edit.detail.is_keep() && !edit.detail_append.is_keep() {
        return Err(Refusal::bad_request(
            "give at most one of detail or detail_append — a replace and an \
             append cannot both land on one edit",
        ));
    }
    let before = held.record();
    let (spec, rationale) = repricing(held, edit, now)?;
    let body = match &edit.body {
        Patch::Keep => before.payload.body.clone(),
        Patch::Set(text) if text.trim().is_empty() => {
            return Err(Refusal::bad_request(
                "body is the action line and cannot be empty",
            ));
        }
        Patch::Set(text) => admitted("body", text, typeset)?,
    };
    let detail = match (&edit.detail, &edit.detail_append) {
        (Patch::Set(text), _) if text.trim().is_empty() => MarkupSource::empty(),
        (Patch::Set(text), _) => admitted("detail", text, typeset)?,
        (Patch::Keep, Patch::Set(text)) if text.trim().is_empty() => {
            return Err(Refusal::bad_request(UNCHANGED));
        }
        (Patch::Keep, Patch::Set(text)) => {
            let existing = before.payload.detail.as_str();
            if existing.trim().is_empty() {
                admitted("detail_append", text, typeset)?
            } else {
                admitted("detail", &format!("{existing}\n\n{text}"), typeset)?
            }
        }
        (Patch::Keep, Patch::Keep) => before.payload.detail.clone(),
    };
    let waiting_on = if edit.clear_waiting_on {
        String::new()
    } else {
        match &edit.waiting_on {
            Patch::Keep => before.payload.waiting_on.as_str().to_owned(),
            Patch::Set(text) => {
                waits.admit(before.header.todo.as_str(), text)?;
                escape_string(text).as_str().to_owned()
            }
        }
    };
    let subtodos = edit
        .subtodos
        .set()
        .unwrap_or(&before.payload.subtodos)
        .clone();
    mk_authored(
        before.header.todo.as_str(),
        now.at,
        actor,
        before.payload.kind.as_str(),
        before.payload.created,
        body,
        spec,
        rationale,
        &waiting_on,
        detail,
        before.payload.source.clone(),
        subtodos,
        before.payload.notes.clone(),
        note,
    )
    .map_err(|e| Refusal::bad_request(e.to_string()))
}

/// A subtodo, authored as one act: the child, and the parent's revision with the
/// child as one more member; a revision that would put the parent on a loop is refused. `stores` holds the
/// chain as [`Believed::stores`] keys it.
pub fn build_subtodo(
    new: &NewTodo,
    parent: &Held,
    stores: &fpl::Stores,
    now: Moment,
    actor: &str,
    waits: &Waits,
    typeset: &dyn Typeset,
) -> Result<(TodoEvent, TodoEvent), Refusal> {
    let child = build_todo(new, now, actor, waits, typeset)?;
    let stores = with_function(stores, &new.todo, new.fields.spec(&new.todo, now)?);
    let member = TodoId::new(&new.todo).map_err(|e| Refusal::bad_request(e.to_string()))?;
    let revision = recompose(
        parent,
        &[Edge::to(member)],
        &[],
        &Patch::Keep,
        &stores,
        now.at,
        actor,
    )?;
    Ok((child, revision))
}

/// `stores` with `term` as `todo`'s function in the chain's member.
fn with_function(stores: &fpl::Stores, todo: &str, term: Term) -> fpl::Stores {
    let mut member = stores.member(&Believed::HOME).cloned().unwrap_or_default();
    member.specs.insert(todo.to_owned(), term);
    stores.clone().with(Believed::HOME, member)
}

/// The loop `todo` would be on at `at` once revised to `spec` at `at`, in the Prodrome's words:
/// the revise's own instant alone decides, since a loop in an earlier piece reads nothing then.
pub(crate) fn off_loop(
    stores: &fpl::Stores,
    todo: &str,
    spec: &Term,
    at: Datetime,
) -> Result<(), String> {
    let at = fpl::instant_of(at);
    let revised = match stores
        .member(&Believed::HOME)
        .and_then(|m| m.specs.get(todo))
    {
        Some(before) => fpl::mk_piecewise(before.clone(), vec![(at, spec.clone())])
            .map_err(|failed| failed.to_string())?,
        None => spec.clone(),
    };
    let node = fpl::Node::new(Believed::HOME, todo);
    match fpl::loop_path(&with_function(stores, todo, revised), &node, at) {
        Some(path) => Err(prodrome_reading::view::Loop {
            path: &path,
            home: &None,
        }
        .to_string()),
        None => Ok(()),
    }
}

/// A confirmation: the latest provisional record re-appended, same content, by a trusted actor,
/// with no new event kind or flag, since the authorship projection reads the latest writer. It
/// holds the number in force only where an untrusted actor wrote that number: a number a trusted
/// actor stated is not in doubt, and writing it again would be a new judgment of the todo.
///
/// The two refusals of an actor are the policy: content a trusted actor already wrote has nothing
/// in doubt, and a provisional actor confirming is an agent agreeing with itself.
///
/// # Errors
/// Those two, a todo with no record, or a number in conflict that an untrusted actor wrote.
pub fn confirm_todo(
    sides: &Sides,
    todo: &str,
    at: Datetime,
    actor: &str,
    untrusted: &Untrusted,
    note: &str,
) -> Result<Vec<TodoEvent>, Refusal> {
    let Some(before) = crate::todos::current(&sides.0, at, todo) else {
        return Err(Refusal::no_todo(todo));
    };
    let is_untrusted = |name: &str| untrusted.actors().iter().any(|a| a.as_str() == name);
    if !is_untrusted(before.header.actor.as_str()) {
        return Err(Refusal::conflict(format!(
            "{} is confirmed already, {} wrote it last",
            shown(before.header.todo.as_str()),
            shown(before.header.actor.as_str())
        )));
    }
    if is_untrusted(actor) {
        return Err(Refusal::conflict(format!(
            "cannot confirm as {} — a provisional actor cannot confirm its own content",
            shown(actor)
        )));
    }
    match claimed_number(sides, &before.header.todo, at, is_untrusted)? {
        Some(number) => number.again(Some(&before), &before.header.todo, at, actor, note),
        None => Ok(vec![respecified(
            &before,
            fpl::mk_absent(),
            at,
            actor,
            note,
        )?]),
    }
}

/// The number of `todo` where an untrusted actor wrote it, a revision its policy does not let
/// bind included, and `None` where a trusted actor did.
fn claimed_number(
    sides: &Sides,
    todo: &TodoId,
    at: Datetime,
    is_untrusted: impl Fn(&str) -> bool,
) -> Result<Option<Stated>, Refusal> {
    let folded = prodrome_dag::registers::fold(&sides.0);
    let written: Vec<_> = folded
        .prodromes()
        .values()
        .filter_map(|prodrome| prodrome.get(todo))
        .map(|stream| fold::read(stream, Some(instant_of(at)), &Everything))
        .collect();
    let writes: Vec<_> = written
        .iter()
        .flat_map(fold::Registers::spec_writes)
        .map(|stamp| stamp.event.clone())
        .collect();
    if !writes
        .iter()
        .any(|event| is_untrusted(event.header.actor.as_str()))
    {
        return Ok(None);
    }
    let mut numbers = writes.into_iter().filter_map(|event| Stated::of(&event));
    let number = numbers.next();
    if numbers.any(|other| Some(&other) != number.as_ref()) {
        return Err(Refusal::conflict(format!(
            "{} holds two priorities written apart: set its priority, then confirm it",
            shown(todo.as_str())
        )));
    }
    Ok(number)
}

/// A new `Authored` of the content of `before`, whose spec `Absent` leaves the spec in force
/// alone.
pub fn respecified(
    before: &Authored,
    spec: Term,
    at: Datetime,
    actor: &str,
    note: &str,
) -> Result<TodoEvent, Refusal> {
    mk_authored(
        before.header.todo.as_str(),
        at,
        actor,
        before.payload.kind.as_str(),
        before.payload.created,
        before.payload.body.clone(),
        spec,
        before.payload.rationale.clone(),
        before.payload.waiting_on.as_str(),
        before.payload.detail.clone(),
        before.payload.source.clone(),
        before.payload.subtodos.clone(),
        before.payload.notes.clone(),
        note,
    )
    .map_err(|e| Refusal::bad_request(e.to_string()))
}

/// The event that takes its repeat from a todo, and keeps the members beside it; `None` for a todo
/// that does not repeat.
///
/// # Errors
/// The todo holds two specs written apart.
pub fn stop_repeating(held: &Held, now: Moment, actor: &str) -> Result<Option<TodoEvent>, Refusal> {
    let at = instant_of(now.at);
    let repeats = |spec: &Term| {
        Parent::of(spec)
            .own()
            .is_some_and(|own| Recurrence::in_force(own, at).is_some())
    };
    if !held.specs().iter().any(repeats) {
        return Ok(None);
    }
    let todo = held.record().header.todo.as_str();
    let spec = held.respec(|spec| Parent::of(spec).priced(todo, fpl::mk_absent()))?;
    mk_spec_revised(todo, now.at, actor, spec, "")
        .map(Some)
        .map_err(|e| Refusal::bad_request(e.to_string()))
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDateTime;
    use proptest::strategy::Strategy as _;

    fn on(day: NaiveDate) -> Moment {
        Moment {
            at: fpl::datetime_of(
                day.and_time(chrono::NaiveTime::from_hms_opt(12, 0, 0).expect("noon")),
            )
            .expect("an instant"),
            zone: suzatary_base::zone::Zone::UTC,
        }
    }
    use prodrome_data::event::Actor;
    use suzatary_base::capability::Parses;

    use super::*;
    use suzatary_record::record::event_of;

    fn at(day: u32) -> Datetime {
        Datetime::new(2026, 9, day, 12, 30, 0, 0).expect("a real instant")
    }

    fn untrusted() -> Untrusted {
        Untrusted::of([Actor::new("triage").expect("valid")])
    }

    fn a_todo() -> NewTodo {
        NewTodo {
            todo: "filething".to_owned(),
            fields: TodoFields {
                body: "File the *permit* renewal".to_owned(),
                rationale: "Missing it is not recoverable.".to_owned(),
                kind: "todo".to_owned(),
                category: String::new(),
                price: None,
                detail: String::new(),
                waiting_on: String::new(),
            },
            source: None,
            subtodos: Vec::new(),
        }
    }

    fn record_in(event: &TodoEvent) -> Authored {
        authored_of(event).expect("an Authored")
    }

    fn moment(day: u32) -> Moment {
        Moment {
            at: at(day),
            zone: suzatary_base::zone::Zone::UTC,
        }
    }

    fn built_at(todo: &NewTodo, now: Moment, actor: &str) -> Result<TodoEvent, Refusal> {
        build_todo(todo, now, actor, &Waits::empty("life"), &Parses)
    }

    fn built(todo: &NewTodo, day: u32, actor: &str) -> Authored {
        record_in(&built_at(todo, moment(day), actor).expect("a record"))
    }

    /// A closed world whose every render carries a script: what the tripwire is for.
    struct Scripted;
    impl Typeset for Scripted {
        fn closed(&self, _: &str) -> Result<String, suzatary_base::capability::Rejected> {
            Ok("<body><script>x()</script></body>".to_owned())
        }
    }

    fn adding(body: &str, actor: &str, typeset: &dyn Typeset) -> Result<TodoEvent, Refusal> {
        let mut todo = a_todo();
        body.clone_into(&mut todo.fields.body);
        build_todo(&todo, moment(7), actor, &Waits::empty("life"), typeset)
    }

    /// The door refuses what does not parse, what would not stand inside `[..]`, and a render
    /// the tripwire flags, and says where typst stopped.
    #[test]
    fn the_door_refuses_what_does_not_parse_embed_or_render_cleanly() {
        let stray = adding("a ] b", "ada", &Parses).expect_err("a stray bracket");
        assert!(
            stray
                .message()
                .starts_with("body is typst markup, and this is not markup this box renders: 1:3: unexpected closing bracket"),
            "{}",
            stray.message()
        );
        let swallowed = adding("Call ada // later", "ada", &Parses).expect_err("a comment");
        assert!(
            swallowed.message().contains("[..] block"),
            "{}",
            swallowed.message()
        );
        let scripted = adding("Renew it", "ada", &Scripted).expect_err("a script");
        assert!(
            scripted.message().contains("an element typst never writes"),
            "{}",
            scripted.message()
        );
    }

    /// Who writes is never asked: the triage agent's text and the owner's meet one door.
    #[test]
    fn every_writer_meets_the_same_door() {
        for body in ["Renew *passport*", "a ] b", "Call ada // later"] {
            let mine = adding(body, "ada", &Parses).map(|e| record_in(&e).payload.body);
            let theirs = adding(body, "triage", &Parses).map(|e| record_in(&e).payload.body);
            assert_eq!(
                mine.map_err(|r| r.message().to_owned()),
                theirs.map_err(|r| r.message().to_owned()),
                "{body}"
            );
        }
    }

    /// `id` as a history of `events` holds it, read after all of them.
    fn held_in(id: &str, events: &[TodoEvent]) -> Held {
        let chain = suzatary_signatures::believed::Preview::chain(events);
        Held::read(chain.sides(), id, far(), &untrusted()).expect("a todo")
    }

    /// An appended detail is checked as the whole detail it makes.
    #[test]
    fn an_appended_detail_is_checked_whole() {
        let append = |events: &[TodoEvent], text: &str, day: u32| {
            update_todo(
                &held_in("filething", events),
                &TodoPatch {
                    detail_append: Patch::Set(text.to_owned()),
                    ..TodoPatch::default()
                },
                moment(day),
                "ada",
                &Waits::empty("life"),
                "",
                &Parses,
            )
        };
        let mut events = vec![adding("Renew it", "ada", &Parses).expect("a record")];
        events.push(append(&events, "First *note*", 8).expect("appends"));
        let twice = record_in(&append(&events, "Second", 9).expect("appends"));
        assert_eq!(twice.payload.detail.as_str(), "First *note*\n\nSecond");
        assert!(append(&events, "x ]", 9).is_err());
    }

    /// Confirmation is a trusted re-append of the same content, with a new actor and instant;
    /// nothing is confirmed twice and nobody confirms themselves.
    #[test]
    fn confirming_re_appends_the_same_content_under_the_trusted_actor() {
        let theirs = built(&a_todo(), 7, "triage");
        let confirm = |record: &Authored, actor: &str, note: &str| {
            let events = [event_of(record.clone())];
            let chain = suzatary_signatures::believed::Preview::chain(&events);
            confirm_todo(chain.sides(), "filething", at(8), actor, &untrusted(), note)
        };
        let mine = record_in(&confirm(&theirs, "ada", "checked the deadline").expect("confirms"));
        assert_eq!(mine.header.actor.as_str(), "ada");
        assert_eq!(mine.payload.body.as_str(), theirs.payload.body.as_str());
        assert_eq!(mine.payload.spec, theirs.payload.spec);
        assert_eq!(mine.payload.rationale, theirs.payload.rationale);
        assert_eq!(mine.payload.created, theirs.payload.created);
        assert_eq!(mine.payload.note, "checked the deadline");
        assert_ne!(mine.header.at, theirs.header.at);

        assert_eq!(
            confirm(&mine, "ada", "").unwrap_err().message(),
            "'filething' is confirmed already, 'ada' wrote it last"
        );
        assert_eq!(
            confirm(&theirs, "triage", "").unwrap_err().message(),
            "cannot confirm as 'triage' — a provisional actor cannot confirm its own content"
        );
    }

    /// 21:00 in New York on 2026-10-06 is 01:00 UTC on the 7th: every day the box reads is
    /// still the 6th, so tomorrow may be deferred to and the todo is created on the 6th.
    #[test]
    fn at_nine_in_the_evening_in_new_york_the_days_are_new_yorks() {
        let new_york = suzatary_base::zone::Zone::named("America/New_York").expect("a zone");
        let late = fpl::datetime_of(
            NaiveDate::from_ymd_opt(2026, 10, 7)
                .and_then(|d| d.and_hms_opt(1, 0, 0))
                .expect("an instant"),
        )
        .expect("in range");
        let now = Moment {
            at: late,
            zone: new_york,
        };
        let utc = Moment {
            at: late,
            zone: suzatary_base::zone::Zone::UTC,
        };
        let day = |d| NaiveDate::from_ymd_opt(2026, 10, d).expect("a day");
        let flat = fpl::mk_flat(0.35).expect("valid");

        assert_eq!(now.today(), day(6));
        let deferred = defer(&flat, day(7), now).expect("tomorrow, in New York");
        let TermF::Kernel(KernelF::Piecewise(schedule)) = deferred.out() else {
            panic!("a deferral is a piecewise")
        };
        assert_eq!(
            schedule.knots().first().map(|piece| piece.0),
            NaiveDate::from_ymd_opt(2026, 10, 7).and_then(|d| d.and_hms_opt(4, 0, 0)),
            "held at 100% until the 7th begins in New York"
        );
        assert!(
            defer(&flat, day(7), utc).is_err(),
            "in UTC the 7th is already today"
        );
        assert!(
            defer(&flat, day(6), now).is_err(),
            "and in New York the 6th is today"
        );

        let record = record_in(&built_at(&a_todo(), now, "ada").expect("a record"));
        assert_eq!(fpl::instant_of(record.payload.created).date(), day(6));
    }

    fn hash_of(i: usize) -> Hash {
        Hash::new(format!("{i:064x}")).expect("64 lowercase hex")
    }

    fn created(id: &str, day: u32) -> TodoEvent {
        prodrome_todo::event::mk_created(id, at(day), "ada", "", "").expect("valid")
    }

    fn completed(id: &str, day: u32) -> TodoEvent {
        mk_completed(id, at(day), "ada", "").expect("valid")
    }

    fn cancelled(id: &str, day: u32) -> TodoEvent {
        mk_cancelled(id, at(day), "ada", "").expect("valid")
    }

    #[test]
    fn a_pass_cannot_be_undone_because_the_tendings_only_grow() {
        let pass = prodrome_todo::event::mk_tended("alpha", at(2), "ada", "").expect("valid");
        let stream = [(hash_of(0), created("alpha", 1)), (hash_of(1), pass)];
        let refusal = undo(&stream, "alpha", at(3), "ada", &untrusted()).unwrap_err();
        assert!(
            refusal.message().starts_with("Tended cannot be undone"),
            "{}",
            refusal.message()
        );
    }

    /// A reversal's note reads back as the same reversal; any other note, an ordinary one or one
    /// whose tail is not a hash, reads as none.
    #[test]
    fn a_reversal_prints_and_reads_one_note() {
        for reversal in [
            Reversal::Undo { of: hash_of(1) },
            Reversal::Redo { of: hash_of(2) },
        ] {
            assert_eq!(Reversal::of_note(&reversal.note()), Some(reversal));
        }
        for note in [
            "",
            "undo of",
            "undo of not-a-hash",
            "moved to Friday",
            "Undo of x",
        ] {
            assert_eq!(Reversal::of_note(note), None, "{note:?}");
        }
    }

    #[test]
    fn undoing_a_reprice_restores_the_earlier_spec() {
        let first = fpl::mk_flat(0.4).expect("valid");
        let second = fpl::mk_flat(0.2).expect("valid");
        let stream = [
            (
                hash_of(0),
                mk_authored(
                    "alpha",
                    at(1),
                    "ada",
                    "todo",
                    at(1),
                    MarkupSource::escaped("body"),
                    first.clone(),
                    vec![],
                    "",
                    MarkupSource::empty(),
                    None,
                    vec![],
                    vec![],
                    "",
                )
                .expect("valid"),
            ),
            (
                hash_of(1),
                mk_spec_revised("alpha", at(2), "ada", second, "").expect("valid"),
            ),
        ];
        let appended = undo(&stream, "alpha", at(3), "ada", &untrusted()).expect("invertible");
        let EventKind::SpecRevised { spec, .. } = &appended.kind else {
            panic!("expected a SpecRevised, got {}", appended.kind_name())
        };
        assert_eq!(*spec, first);
    }

    /// A todo authored directly with real typst markup in `detail`.
    fn hand_authored_detail(detail: &str) -> Authored {
        record_in(
            &mk_authored(
                "filething",
                at(1),
                "ada",
                "todo",
                at(1),
                MarkupSource::escaped("body"),
                fpl::mk_flat(0.5).unwrap(),
                vec![],
                "",
                MarkupSource::from_chain(detail),
                None,
                vec![],
                vec![],
                "",
            )
            .expect("valid"),
        )
    }

    /// Appending carries stored markup through byte for byte, never re-escaped, followed by
    /// the escaped new paragraph after a blank line.
    #[test]
    fn appending_a_paragraph_keeps_existing_markup_byte_for_byte() {
        let markup = "*strong* and _emph_ and #quote[Rena's words]";
        let before = hand_authored_detail(markup);
        let id = before.header.todo.as_str().to_owned();
        let after = record_in(
            &update_todo(
                &held_in(&id, &[event_of(before)]),
                &TodoPatch {
                    detail_append: Patch::Set("Confirmed on 2026-09-11.".to_owned()),
                    ..TodoPatch::default()
                },
                moment(2),
                "ada",
                &Waits::empty("life"),
                "",
                &Parses,
            )
            .expect("a valid append"),
        );
        assert_eq!(
            after.payload.detail.as_str(),
            format!("{markup}\n\nConfirmed on 2026-09-11.")
        );
    }

    fn reopened_event(id: &str, day: u32) -> TodoEvent {
        mk_reopened(id, at(day), "ada", "").expect("valid")
    }

    /// One step of a todo's history. `ResolveThenReopen` is one step, so no generated
    /// `Reopened` is groundless: that would test a refusal, not the restoration law.
    #[derive(Debug, Clone)]
    enum Step {
        Author(Option<f64>),
        Reprice(f64),
        Complete,
        Cancel,
        ResolveThenReopen(bool),
    }

    fn step() -> impl proptest::strategy::Strategy<Value = Step> {
        use proptest::prelude::*;
        prop_oneof![
            proptest::option::of(0.0f64..1.0).prop_map(Step::Author),
            (0.0f64..1.0).prop_map(Step::Reprice),
            Just(Step::Complete),
            Just(Step::Cancel),
            any::<bool>().prop_map(Step::ResolveThenReopen),
        ]
    }

    /// A generated sequence with a `Complete`/`Cancel` on an already-resolved todo turned into
    /// `Author(None)`: undo maps a resolution to `Reopened` by kind alone, so a second
    /// resolution has no earlier reading for these properties to restore.
    fn normalize(steps: Vec<Step>) -> Vec<Step> {
        let mut resolved = false;
        steps
            .into_iter()
            .map(|step| match step {
                Step::Complete | Step::Cancel if resolved => Step::Author(None),
                Step::Complete | Step::Cancel => {
                    resolved = true;
                    step
                }
                Step::ResolveThenReopen(_) => {
                    resolved = false;
                    step
                }
                other @ (Step::Author(_) | Step::Reprice(_)) => other,
            })
            .collect()
    }

    fn stream_of(id: &str, steps: &[Step]) -> Vec<(Hash, TodoEvent)> {
        let mut out: Vec<(Hash, TodoEvent)> = Vec::new();
        let push = |event: TodoEvent, out: &mut Vec<(Hash, TodoEvent)>| {
            out.push((hash_of(out.len()), event));
        };
        push(
            mk_authored(
                id,
                at(1),
                "ada",
                "todo",
                at(1),
                MarkupSource::escaped("seed body"),
                fpl::mk_flat(0.5).unwrap(),
                vec![],
                "",
                MarkupSource::empty(),
                None,
                vec![],
                vec![],
                "",
            )
            .expect("valid"),
            &mut out,
        );
        let mut day = 2u32;
        for stepped in steps {
            match stepped {
                Step::Author(spec) => push(
                    mk_authored(
                        id,
                        at(day),
                        "ada",
                        "todo",
                        at(1),
                        MarkupSource::escaped(&format!("revised body {day}")),
                        spec.map_or_else(fpl::mk_absent, |v| fpl::mk_flat(v).unwrap()),
                        vec![],
                        "",
                        MarkupSource::empty(),
                        None,
                        vec![],
                        vec![],
                        "",
                    )
                    .expect("valid"),
                    &mut out,
                ),
                Step::Reprice(value) => push(
                    mk_spec_revised(id, at(day), "ada", fpl::mk_flat(*value).unwrap(), "")
                        .expect("valid"),
                    &mut out,
                ),
                Step::Complete => push(completed(id, day), &mut out),
                Step::Cancel => push(cancelled(id, day), &mut out),
                Step::ResolveThenReopen(as_completed) => {
                    if *as_completed {
                        push(completed(id, day), &mut out);
                    } else {
                        push(cancelled(id, day), &mut out);
                    }
                    day += 1;
                    push(reopened_event(id, day), &mut out);
                }
            }
            day += 1;
        }
        out
    }

    fn events_of(stream: &[(Hash, TodoEvent)]) -> Vec<TodoEvent> {
        stream.iter().map(|(_, event)| event.clone()).collect()
    }

    /// What the folds say about this one todo: its outcome's kind (a fresh append never claims the
    /// same instant), its spec, and its content.
    #[derive(Debug, PartialEq)]
    struct Reading {
        state: &'static str,
        spec: Option<Term>,
        content: Option<Record>,
    }

    fn reading_of(events: &[TodoEvent], t: Datetime, policy: &Untrusted, id: &str) -> Reading {
        let todo = prodrome_data::event::TodoId::new(id).expect("valid");
        let believed = suzatary_signatures::believed::Believed::of(
            suzatary_signatures::believed::Preview::chain(events).sides(),
            t,
            policy,
        )
        .expect("folds");
        let state = believed
            .env
            .outcomes
            .get(todo.as_str())
            .and_then(suzatary_signatures::believed::one_outcome)
            .map_or("open", |binding| binding.kind());
        let spec = believed
            .specs
            .get(&todo)
            .and_then(|specs| specs.first())
            .cloned();
        // `note` is blanked, as `same_content` ignores it; `spec` is what the event wrote, and the
        // register's is read above.
        let content = believed.record(&todo).map(|record| {
            let mut payload = record.payload.clone();
            payload.note = String::new();
            payload.spec = fpl::mk_absent();
            payload
        });
        Reading {
            state,
            spec,
            content,
        }
    }

    /// An instant strictly after anything [`stream_of`] can produce (day ≤ 13); `at(u32)` is a
    /// day of the month and cannot express it.
    fn later(n: u32) -> Datetime {
        let base = NaiveDate::from_ymd_opt(2026, 9, 30)
            .expect("a real day")
            .and_hms_opt(0, 0, 0)
            .expect("midnight")
            + Duration::hours(i64::from(n));
        fpl::datetime_of(base).expect("a real instant")
    }

    fn far() -> Datetime {
        later(250)
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(200))]

        /// Undo∘act restores the fold's reading for that todo, at a moment after everything.
        #[test]
        fn undo_restores_the_folds_reading(steps in proptest::collection::vec(step(), 1..6)) {
            let id = "alpha";
            let stream = stream_of(id, &normalize(steps));
            let before = reading_of(&events_of(&stream[..stream.len() - 1]), far(), &untrusted(), id);

            let appended = undo(&stream, id, later(200), "ada", &untrusted())
                .expect("the generator only ever produces an invertible last event");
            let mut after_stream = stream.clone();
            after_stream.push((hash_of(after_stream.len()), appended));
            let after = reading_of(&events_of(&after_stream), far(), &untrusted(), id);

            proptest::prop_assert_eq!(before, after);
        }

        /// Redo∘undo restores the reading right after the original last event.
        #[test]
        fn redo_after_undo_restores_the_folds_reading(steps in proptest::collection::vec(step(), 1..6)) {
            let id = "alpha";
            let stream = stream_of(id, &normalize(steps));
            let original = reading_of(&events_of(&stream), far(), &untrusted(), id);

            let undone = undo(&stream, id, later(200), "ada", &untrusted()).expect("invertible");
            let mut after_undo = stream.clone();
            after_undo.push((hash_of(after_undo.len()), undone));

            let redone = redo(&after_undo, id, later(210), "ada", &untrusted())
                .expect("the undo just appended is structurally recognised");
            let mut after_redo = after_undo.clone();
            after_redo.push((hash_of(after_redo.len()), redone));
            let restored = reading_of(&events_of(&after_redo), far(), &untrusted(), id);

            proptest::prop_assert_eq!(original, restored);
        }

        /// Undo of undo is the same act `redo` would append.
        #[test]
        fn undo_of_undo_is_redo(steps in proptest::collection::vec(step(), 1..6)) {
            let id = "alpha";
            let stream = stream_of(id, &steps);
            let undone = undo(&stream, id, later(200), "ada", &untrusted()).expect("invertible");
            let mut after_undo = stream.clone();
            after_undo.push((hash_of(after_undo.len()), undone));

            let undo_of_undo = undo(&after_undo, id, later(210), "ada", &untrusted())
                .expect("undo is an involution over its own history");
            let redo_of_it = redo(&after_undo, id, later(220), "ada", &untrusted())
                .expect("structurally recognised");

            proptest::prop_assert!(same_act(&undo_of_undo, &redo_of_it));
        }
    }

    fn day(text: &str) -> NaiveDate {
        suzatary_base::day::parse_day(text).expect("a real day")
    }

    /// A deferred term is in `mk_piecewise`'s normal form: it round-trips through the literal
    /// printer and parser.
    #[test]
    fn a_deferred_term_round_trips_through_the_literal_printer() {
        let decay = fpl::mk_decay(
            0.6,
            0.05,
            NaiveDateTime::from(day("2026-10-01")),
            Duration::weeks(1),
            None,
        )
        .expect("a valid decay");
        let deferred = defer(&decay, day("2026-09-20"), on(day("2026-09-10"))).expect("defers");
        let printed = fpl::print_term(&deferred);
        let reparsed = fpl::parse_term(&printed).expect("prints as valid FPL");
        assert_eq!(reparsed, deferred);
    }

    fn child(id: &str) -> NewTodo {
        let mut child = a_todo();
        id.clone_into(&mut child.todo);
        child
    }

    fn reference(todo: &str) -> Term {
        fpl::mk_ref(todo.to_owned()).expect("a ref")
    }

    /// The parent, then each named subtodo added to it in turn.
    fn parent_with(children: &[&str]) -> Held {
        let mut events = vec![event_of(built(&a_todo(), 7, "ada"))];
        for id in children {
            let (_, revision) = build_subtodo(
                &child(id),
                &held_in("filething", &events),
                &fpl::Stores::new(),
                moment(8),
                "ada",
                &Waits::empty("life"),
                &Parses,
            )
            .expect("a subtodo");
            events.push(revision);
        }
        held_in("filething", &events)
    }

    fn attached(parent: &Held, child: &str, stores: &fpl::Stores) -> Result<TodoEvent, Refusal> {
        let member = Edge::to(TodoId::new(child).expect("an id"));
        recompose(parent, &[member], &[], &Patch::Keep, stores, at(8), "ada")
    }

    #[test]
    fn a_parent_that_would_close_a_loop_is_refused() {
        let parent = parent_with(&[]);
        let stores = fpl::Stores::new().with(
            Believed::HOME,
            fpl::Member {
                specs: std::collections::BTreeMap::from([
                    ("scanforms".to_owned(), reference("printer")),
                    ("printer".to_owned(), reference("filething")),
                ]),
                env: fpl::Env::new(),
            },
        );
        let refused = attached(&parent, "scanforms", &stores).expect_err("a loop");
        assert!(
            refused
                .message()
                .contains("on a loop: filething → scanforms → printer → filething"),
            "{}",
            refused.message()
        );
        let none = fpl::Stores::new();
        let own = attached(&parent, "filething", &none).expect_err("itself");
        assert!(own.message().contains("on a loop"), "{}", own.message());
        let twice = parent_with(&["scanforms"]);
        assert!(attached(&twice, "scanforms", &none).is_err());
    }

    /// Suffixing beats refusing, and no id is ever reused.
    #[test]
    fn a_taken_id_takes_the_next_free_suffix() {
        let mut known: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        assert_eq!(fresh_id("water", &known), "water");
        known.insert("water".to_owned());
        assert_eq!(fresh_id("water", &known), "water2");
        known.insert("water2".to_owned());
        assert_eq!(fresh_id("water", &known), "water3");
        // The suffix eats into the cut, so the id never grows past its cap.
        let long = "a".repeat(ID_CHARS);
        known.insert(long.clone());
        let next = fresh_id(&long, &known);
        assert_eq!(next.chars().count(), ID_CHARS);
        assert!(next.ends_with('2'));
    }

    proptest::proptest! {
        /// A todo can be added in any script: a line that is not blank has an id authoring takes.
        #[test]
        fn a_line_in_any_script_has_a_valid_id(
            line in proptest::prop_oneof![
                "\\PC{1,40}",
                "\\p{Greek}{1,30}",
                "[\\p{Arabic}\\p{Hebrew} ]{1,30}",
                "[a-z0-9]{0,2}\\p{M}{1,8}",
                "[\u{1F300}-\u{1F64F}\u{200D}]{1,8}",
                "[0-9 ]{1,40}",
            ]
            .prop_filter("not blank", |line| !line.trim().is_empty())
        ) {
            let id = slug(&line);
            proptest::prop_assert!(ID.is_match(&id), "{line:?} gave {id:?}");
            proptest::prop_assert_eq!(slug(&line), id);
        }
    }
}
