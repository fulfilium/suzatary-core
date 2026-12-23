//! Building `Authored` records from typed fields. Pure: it builds a record, and the caller
//! appends it.
//!
//! A todo's body and detail are markup, admitted through [`MarkupSource::checked`] whoever writes
//! them; a blocker stays a string, escaped as data. Callers differ in the actor only, so a
//! refusal has one spelling.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use chrono::{Duration, NaiveDate};
use prodrome_dag::policy::Policy;
use prodrome_data::event::{Hash, TodoId};
use prodrome_data::instant::instant_of;
use prodrome_data::level::{Level, Likelihood};
use prodrome_data::moves::{Bound, Move, mk_outcome};
use prodrome_data::policy::{Everything, Untrusted};
use prodrome_fpl::fpl;
use prodrome_fpl::plan::translate;
use prodrome_reading::fold;
use prodrome_reading::link::{self, Refused};
use prodrome_term::fpl::{delta_from_hours, mk_decay, mk_flat};
use prodrome_term::term::{Closed, KernelF, Member, Term, TermF};
use prodrome_todo::event::{Effects, mk_cancelled, mk_completed, mk_reopened, mk_spec_revised};
use prodrome_todo::group::{Group, Referent};
use prodrome_todo::payload::Payload as _;
use regex::Regex;
use suzatary_record::record::{
    Authored, MarkupSource, Record, Sides, Source, SubTodo, TodoEvent, is_absent, mk_authored,
    mk_source,
};

use suzatary_base::capability::{Datetime, Typeset};
use suzatary_base::escape::escape_string;
use suzatary_base::reference::Reference;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::Moment;
use suzatary_record::todo::{Patch, TodoFields, TodoPatch};
use suzatary_signatures::believed::Believed;

use crate::held::Held;
use crate::members;
use crate::waits::Waits;
use suzatary_record::moves::{Due, MoveEdit, Moving, Unfit};

/// A todo id, as authoring spells one: narrower than the chain's `[a-z0-9_-]+`, because ids
/// are referenced by hand forever.
static ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A[a-z][a-z0-9]{2,63}\z").expect("a literal pattern"));

pub(crate) const ID_CHARS: usize = 24;

/// A todo id from its action line: its words, lowercased, run together and cut, since the body is
/// the only handle a person can reproduce from what they see.
pub fn slug(body: &str) -> Result<String, Refusal> {
    let joined: String = body
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let trimmed = joined.trim_start_matches(|c: char| c.is_ascii_digit());
    if trimmed.chars().count() < 3 {
        return Err(Refusal::bad_request(format!(
            "cannot make an id from {} — give one explicitly as `id`",
            shown(body)
        )));
    }
    Ok(suzatary_base::spelling::shorten(trimmed, ID_CHARS).to_owned())
}

/// `base`, or the first `base<n>` the chain has never mentioned: no id is used twice, a cancelled
/// todo's included.
pub fn fresh_id(base: &str, known: &std::collections::BTreeSet<String>) -> Result<String, Refusal> {
    if !known.contains(base) {
        return Ok(base.to_owned());
    }
    for n in 2..100u32 {
        let suffix = n.to_string();
        let head: String = base
            .chars()
            .take(ID_CHARS.saturating_sub(suffix.len()))
            .collect();
        let candidate = format!("{head}{suffix}");
        if !known.contains(&candidate) {
            return Ok(candidate);
        }
    }
    Err(Refusal::bad_request(format!(
        "every id from {} to {base}99 is taken — give one explicitly as `id`",
        shown(base)
    )))
}

use suzatary_record::decoration::KINDS;

/// The recurrence in force in `term` at `now`, in words ("every 60 days after a pass, from
/// 100% to 30%"); `None` where nothing recurs or the body is not a ramp `Cycle::ramp` wrote.
#[must_use]
pub fn recurrence_words(term: &Term, now: fpl::Instant) -> Option<String> {
    match term.out() {
        TermF::Kernel(KernelF::Recur { term: body, .. }) => {
            ramp_words(body).map(|(days, ends)| format!("every {days} days after a pass, {ends}"))
        }
        TermF::Kernel(KernelF::Periodic {
            period, term: body, ..
        }) => ramp_words(body)
            .filter(|(days, _)| Duration::days(*days) == *period)
            .map(|(days, ends)| format!("every {days} days on the calendar, {ends}")),
        TermF::Kernel(KernelF::Piecewise(schedule)) => recurrence_words(schedule.at(now), now),
        other => other
            .children()
            .into_iter()
            .find_map(|child| recurrence_words(child, now)),
    }
}

fn ramp_words(body: &Term) -> Option<(i64, String)> {
    let TermF::Kernel(KernelF::Curve { points }) = body.out() else {
        return None;
    };
    let [start, end] = points.as_slice() else {
        return None;
    };
    Some((
        (end.at - start.at).num_days(),
        format!(
            "from {:.0}% to {:.0}%",
            start.value * 100.0,
            end.value * 100.0
        ),
    ))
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

/// What a held batch supplies to author the decision it asks for.
#[derive(Debug, Clone)]
pub struct NewDecision {
    pub body: String,
    /// What performs it, printed on `detail`'s first line so [`decision_reference`] can read it
    /// back: a `batch:` or a `proposal:`, never a todo.
    pub performs: Reference,
    /// Prose after the reference line.
    pub detail: String,
    /// The message it came from; "" is absent.
    pub source: String,
}

/// A decision record from fields: escaped, unpriced, its id from [`slug`] and [`fresh_id`], and
/// no `waiting_on`, since only the tap unblocks one.
pub fn build_decision(
    new: &NewDecision,
    now: Moment,
    actor: &str,
    known: &BTreeSet<String>,
) -> Result<TodoEvent, Refusal> {
    if new.body.trim().is_empty() {
        return Err(Refusal::bad_request(
            "body is the one sentence a person decides on and cannot be empty",
        ));
    }
    if new.detail.trim().is_empty() {
        return Err(Refusal::bad_request(
            "detail is what a person reads before deciding and cannot be empty",
        ));
    }
    let created = created_on(now)?;
    let id = fresh_id(&slug(&new.body)?, known)?;
    let body = MarkupSource::escaped(&new.body);
    // The reference is the first line: its text form holds no special character, so escaping
    // the block leaves it byte-identical and `decision_reference` reads it off the markup.
    let whole = format!("{}\n\n{}", new.performs, new.detail);
    let detail = MarkupSource::escaped(&whole);
    let source = if new.source.is_empty() {
        None
    } else {
        // Only the hash is known, so `date` is the decision's own `created`, not an invented one.
        Some(mk_source("", "", created, &new.source, "", ""))
    };
    mk_authored(
        &id,
        now.at,
        actor,
        "decision",
        created,
        body,
        fpl::mk_absent(),
        Vec::new(),
        "",
        detail,
        source,
        Vec::new(),
        Vec::new(),
        "",
    )
    .map_err(|e| Refusal::bad_request(e.to_string()))
}

/// What a decision performs, parsed off [`Record::detail`]'s first line and never trusted: an
/// unparseable line is `None`, drawn as text with no controls.
#[must_use]
pub fn decision_reference(record: &Record) -> Option<Reference> {
    record.detail.as_str().lines().next()?.parse().ok()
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
    let todo = before.record().todo.as_str();
    let own = |edit: &dyn Fn(&Term) -> Result<Term, Refusal>| {
        before.respec(|spec| {
            let composed = Composed::of(spec);
            let own = edit(&composed.own)?;
            Ok(Composed { own, ..composed }.spec())
        })
    };
    if let Patch::Set(to) = edit.defer_to {
        if !edit.price.is_keep() {
            return Err(Refusal::bad_request(
                "give at most one of priority or defer_to — a deferral carries no \
                 number of its own, so a fresh price and a deferral cannot both \
                 land on one edit",
            ));
        }
        let deferred = own(&|own| {
            if is_absent(own) {
                return Err(Refusal::bad_request(format!(
                    "{} has no priority to defer",
                    shown(todo)
                )));
            }
            defer(own, to, now)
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
            .all(|spec| is_absent(&Composed::of(spec).own))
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
        own(&|own| price.term(todo, now, (!is_absent(own)).then_some(own)))?,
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
        return Err(Refusal::bad_request(
            "an edit must change something — nothing here differs from what is on the chain",
        ));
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
            return Err(Refusal::bad_request(
                "an edit must change something — nothing here differs from what is on the chain",
            ));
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
                waits.admit(before.todo.as_str(), text)?;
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
        before.todo.as_str(),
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

/// A spec as a parent reads it: `Mean[own, Ref(c1) × w1, …, Ref(cn) × wn]` at `p`. `own` is a
/// member of weight 1 that stands first, and FPL's `Absent` is left out; a parent of subtodos alone
/// has no `own`. Any other shape is all `own`, at p = −4.
#[derive(Debug, Clone, PartialEq)]
pub struct Composed {
    pub own: Term,
    /// With weights, in the order added.
    pub children: Vec<(String, u32)>,
    pub p: f64,
}

impl Composed {
    #[must_use]
    pub fn of(spec: &Term) -> Composed {
        let whole = Composed {
            own: spec.clone(),
            children: Vec::new(),
            p: fpl::PRIORITY_POWER,
        };
        match spec.out() {
            TermF::Kernel(KernelF::Mean { members, p }) => {
                Self::mean(spec, members, *p).unwrap_or(whole)
            }
            _ => whole,
        }
    }

    /// An optional own term of weight 1, then bare references with whole weights, each named once.
    /// A group with offsets is no such parent.
    fn mean(spec: &Term, members: &[Member<Term>], p: f64) -> Option<Composed> {
        let first_ref = members
            .iter()
            .position(|member| local(&member.term).is_some())
            .unwrap_or(members.len());
        let (own, refs) = members.split_at(first_ref);
        let mut children: Vec<(String, u32)> = Vec::new();
        for member in refs {
            let entity = local(&member.term)?;
            if children.iter().any(|(held, _)| held == entity) {
                return None;
            }
            children.push((entity.to_owned(), whole_weight(member.weight)?));
        }
        let own = match own {
            [] => fpl::mk_absent(),
            [only] if only.weight.total_cmp(&1.0).is_eq() && Group::of_term(spec).is_none() => {
                only.term.clone()
            }
            _ => return None,
        };
        (!children.is_empty()).then_some(Composed { own, children, p })
    }

    #[must_use]
    pub fn spec(self) -> Term {
        if self.children.is_empty() {
            return self.own;
        }
        let own = (!is_absent(&self.own)).then_some(Member {
            weight: 1.0,
            term: self.own,
        });
        let children = self.children.into_iter().map(|(entity, weight)| Member {
            weight: f64::from(weight),
            term: Term::new(TermF::Ref {
                store: None,
                entity,
            }),
        });
        Term::new(TermF::Kernel(KernelF::Mean {
            members: own.into_iter().chain(children).collect(),
            p: self.p,
        }))
    }

    pub(crate) fn holds(&self, todo: &str) -> bool {
        self.children.iter().any(|(held, _)| held == todo)
    }

    /// One more reference to `todo`'s weight, or the todo at weight 1.
    pub(crate) fn attach(&mut self, todo: &str) {
        self.children.push((todo.to_owned(), 1));
    }

    /// One less of `todo`'s weight, and the todo gone at weight 1; whether it was held.
    pub(crate) fn detach(&mut self, todo: &str) -> bool {
        let Some(at) = self.children.iter().position(|(held, _)| held == todo) else {
            return false;
        };
        match &mut self.children[at].1 {
            weight if *weight > 1 => *weight -= 1,
            _ => {
                self.children.remove(at);
            }
        }
        true
    }
}

/// The todo of this store a bare reference names.
fn local(term: &Term) -> Option<&str> {
    match term.out() {
        TermF::Ref {
            store: None,
            entity,
        } => Some(entity.as_str()),
        _ => None,
    }
}

/// A weight that is a whole number of references, from 1 up.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_weight(weight: f64) -> Option<u32> {
    let whole =
        weight.fract().total_cmp(&0.0).is_eq() && (1.0..=f64::from(u32::MAX)).contains(&weight);
    whole.then_some(weight as u32)
}

/// A subtodo, authored as one act: the child, and the parent's revision whose spec gains
/// `Ref(child)`; a revision that would put the parent on a loop is refused. `stores` holds the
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
    let revision = add_subtodo(parent, &new.todo, &stores, now.at, actor)?;
    Ok((child, revision))
}

pub(crate) fn add_subtodo(
    parent: &Held,
    child: &str,
    stores: &fpl::Stores,
    at: Datetime,
    actor: &str,
) -> Result<TodoEvent, Refusal> {
    let parent_id = parent.record().todo.as_str();
    let spec = parent.respec(|spec| {
        let mut composed = Composed::of(spec);
        if composed.holds(child) {
            return Err(Refusal::conflict(format!(
                "{} is already a subtodo of {}",
                shown(child),
                shown(parent_id)
            )));
        }
        composed.attach(child);
        Ok(composed.spec())
    })?;
    off_loop(stores, parent_id, &spec, at)
        .map_err(|looped| {
            format!(
                "{} cannot be a subtodo of {}: {looped}",
                shown(child),
                shown(parent_id)
            )
        })
        .map_err(Refusal::conflict)?;
    respecified(
        parent.record(),
        spec,
        at,
        actor,
        &format!("subtodo {child}"),
    )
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
) -> Result<TodoEvent, Refusal> {
    let Some(before) = crate::todos::current(&sides.0, at, todo) else {
        return Err(Refusal::not_found(format!(
            "no todo with id {} on the chain",
            shown(todo)
        )));
    };
    let is_untrusted = |name: &str| untrusted.actors().iter().any(|a| a.as_str() == name);
    if !is_untrusted(before.actor.as_str()) {
        return Err(Refusal::conflict(format!(
            "{} was last authored by {}, a trusted actor — there is nothing to confirm",
            shown(before.todo.as_str()),
            shown(before.actor.as_str())
        )));
    }
    if is_untrusted(actor) {
        return Err(Refusal::conflict(format!(
            "cannot confirm as {} — a provisional actor cannot confirm its own content",
            shown(actor)
        )));
    }
    let spec = claimed_number(sides, &before.todo, at, is_untrusted)?;
    respecified(&before, spec, at, actor, note)
}

/// The number of `todo` where an untrusted actor wrote it, a revision its policy does not let
/// bind included, and `Absent` where a trusted actor did.
fn claimed_number(
    sides: &Sides,
    todo: &TodoId,
    at: Datetime,
    is_untrusted: impl Fn(&str) -> bool,
) -> Result<Term, Refusal> {
    let folded = prodrome_dag::registers::fold(&sides.0);
    let written: Vec<_> = folded
        .prodromes()
        .values()
        .filter_map(|prodrome| prodrome.get(todo))
        .map(|stream| fold::read(stream, Some(instant_of(at)), &Everything))
        .collect();
    if !written
        .iter()
        .flat_map(fold::Registers::spec_writes)
        .any(|stamp| is_untrusted(stamp.event.actor().as_str()))
    {
        return Ok(fpl::mk_absent());
    }
    let mut numbers = written.iter().flat_map(fold::Registers::specs);
    let number = numbers.next().cloned().unwrap_or_else(fpl::mk_absent);
    if numbers.any(|other| *other != number) {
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
        before.todo.as_str(),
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

/// The first event that gives the todo its whole moves after `moving`, and the events to append after it.
pub fn revise_effects(
    sides: &Sides,
    moving: &Moving,
    now: Moment,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<(TodoEvent, Vec<TodoEvent>), Refusal> {
    let todo = TodoId::new(&moving.todo).map_err(|e| Refusal::bad_request(e.to_string()))?;
    if crate::todos::current(&sides.0, now.at, todo.as_str()).is_none() {
        return Err(Refusal::not_found(format!(
            "no todo with id {} on the chain",
            shown(todo.as_str())
        )));
    }
    let rows = prodrome_reading::view::entries(&sides.0, &sides.1, now.at, untrusted)
        .map_err(|e| Refusal::internal(e.to_string()))?;
    if !link::movers(&rows).is_empty() {
        return Err(Refusal::conflict(
            "this store still holds moves with levels, which a link cannot rewrite: migrate it first",
        ));
    }
    let deadline = match &moving.due {
        Patch::Set(Due::Day(day)) => Some(
            prodrome_data::instant::datetime_of(now.zone.end(*day))
                .map_err(|e| Refusal::bad_request(e.to_string()))?,
        ),
        Patch::Set(Due::Never) => None,
        Patch::Keep => suzatary_record::moves::deadline_in_force(&rows, &todo, now.at)
            .map(prodrome_data::instant::datetime_of)
            .transpose()
            .map_err(|e| Refusal::bad_request(e.to_string()))?,
    };
    let believed = Believed::of(sides, now.at, untrusted)
        .map_err(|failed| Refusal::internal(failed.to_string()))?;
    let mut goals = BTreeSet::new();
    let mut leaving = Vec::new();
    for edit in &moving.edits {
        match edit {
            MoveEdit::Set(goal) => {
                let specs = believed.specs.get(goal).map_or(&[][..], Vec::as_slice);
                Unfit::of(believed.record(goal), specs, instant_of(now.at)).map_or(
                    Ok(()),
                    |unfit| {
                        Err(Refusal::bad_request(format!(
                            "{} {}, so {} cannot move it",
                            shown(goal.as_str()),
                            unfit.words(),
                            shown(todo.as_str())
                        )))
                    },
                )?;
                goals.insert(goal.clone());
            }
            MoveEdit::Drop(goal) => leaving.push(goal),
        }
    }
    let mut leaves = Vec::new();
    for goal in leaving {
        if goals.contains(goal) {
            return Err(Refusal::bad_request(format!(
                "{} is both set and dropped",
                shown(goal.as_str())
            )));
        }
        leaves.push(leaves_group(
            sides, &rows, &todo, goal, now.at, actor, untrusted,
        )?);
    }
    let writes = !goals.is_empty() || !matches!(moving.due, Patch::Keep) || leaves.is_empty();
    let linked = if writes {
        link::write(
            &rows,
            now.at,
            actor,
            &moves_note(moving),
            todo.clone(),
            naming(&goals, deadline)?,
        )
        .map_err(|refused| link_refusal(refused, &todo))?
    } else {
        Vec::new()
    };
    let mut events = leaves.into_iter().chain(linked);
    let Some(first) = events.next() else {
        return Err(Refusal::bad_request(
            "these moves change nothing in this store",
        ));
    };
    Ok((first, events.collect()))
}

/// What a course with a deadline reads before its lead-up: the Prodrome's own figure, which its
/// link writer keeps private.
const BEFORE_LEAD: f64 = 0.98;

/// The shortest lead-up of a course, in hours, as the Prodrome's link writer takes it.
const SHORTEST_LEAD_HOURS: f64 = 1.0;

/// The event that gives `todo` the own percent `percent`: its course is the constant percent, or,
/// where it has a deadline, the same decay to the same deadline and with the lead-up that the
/// Prodrome's link writer gives a course from its filing. The todo's links are untouched.
pub fn revise_percent(
    sides: &Sides,
    todo: &str,
    percent: Level,
    why: &str,
    now: Moment,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<TodoEvent, Refusal> {
    let todo = TodoId::new(todo).map_err(|e| Refusal::bad_request(e.to_string()))?;
    let rows = prodrome_reading::view::entries(&sides.0, &sides.1, now.at, untrusted)
        .map_err(|e| Refusal::internal(e.to_string()))?;
    let Some(entry) = rows.iter().find(|entry| entry.key == todo) else {
        return Err(Refusal::not_found(format!(
            "no todo with id {} on the chain",
            shown(todo.as_str())
        )));
    };
    let at = instant_of(now.at);
    if Group::of_term(prodrome_reading::groups::in_force(entry.spec(), at)).is_some() {
        return Err(Refusal::conflict(format!(
            "{} is a group, which reads its members and has no percent of its own",
            shown(todo.as_str())
        )));
    }
    let own = percent.get();
    let authored = match link::deadline_of(entry, now.at) {
        None => mk_flat(own),
        Some(deadline) => {
            let minutes = (deadline - instant_of(entry.begun)).num_minutes();
            let hours = (f64::from(i32::try_from(minutes).unwrap_or(i32::MAX)) / 60.0)
                .max(SHORTEST_LEAD_HOURS);
            mk_decay(
                BEFORE_LEAD.max(own),
                own,
                deadline,
                delta_from_hours(hours),
                None,
            )
        }
    }
    .map_err(|e| Refusal::bad_request(e.to_string()))?;
    let course = Closed::of(&authored)
        .and_then(|closed| translate(&closed))
        .map_or(authored, |closed| closed.term());
    mk_spec_revised(todo.as_str(), now.at, actor, course, why)
        .map_err(|e| Refusal::bad_request(e.to_string()))
}

/// The effects that name `goals`, which is how the Prodrome's link writer takes the goals to link
/// and a deadline for the course. A link keeps no level, so each goal is named with the one move
/// that the writer drops.
fn naming(goals: &BTreeSet<TodoId>, deadline: Option<Datetime>) -> Result<Effects, Refusal> {
    let move_of = |_: &TodoId| Move {
        bound: Bound::AtLeast { level: Level::ONE },
        likelihood: Likelihood::CERTAIN,
    };
    Ok(match deadline {
        None => Effects::Open {
            moves: goals
                .iter()
                .map(|goal| (goal.clone(), move_of(goal)))
                .collect(),
        },
        Some(deadline) => Effects::Due {
            deadline,
            moves: goals
                .iter()
                .map(|goal| {
                    mk_outcome(move_of(goal), Level::ONE)
                        .map(|outcome| (goal.clone(), outcome))
                        .map_err(|e| Refusal::bad_request(e.to_string()))
                })
                .collect::<Result<_, _>>()?,
        },
    })
}

/// The note of a write of moves: what it set and dropped, and why.
fn moves_note(moving: &Moving) -> String {
    let said = moving
        .edits
        .iter()
        .map(|edit| match edit {
            MoveEdit::Set(situation) => format!("+{situation}"),
            MoveEdit::Drop(situation) => format!("-{situation}"),
        })
        .chain(match &moving.due {
            Patch::Keep => None,
            Patch::Set(Due::Day(day)) => Some(format!("due {day}")),
            Patch::Set(Due::Never) => Some("due none".to_owned()),
        })
        .collect::<Vec<_>>();
    match moving.why.as_str() {
        "" => format!("moves {}", said.join(" ")),
        why => format!("moves {}: {why}", said.join(" ")),
    }
}

/// The refusal a link writer's refusal is, said of `todo`.
fn link_refusal(refused: Refused, todo: &TodoId) -> Refusal {
    match refused {
        Refused::NoSuchTodo(_) => Refusal::not_found(format!(
            "no todo with id {} on the chain",
            shown(todo.as_str())
        )),
        Refused::Costs(_) => Refusal::bad_request(
            "a cost cannot be a link yet, so this store cannot take a move with a cost",
        ),
        Refused::Store(e) => Refusal::bad_request(e.to_string()),
        Refused::Fpl(e) => Refusal::bad_request(e.to_string()),
    }
}

/// The revision of the goal `goal` with `todo` out of its group: the way a link is undone.
fn leaves_group(
    sides: &Sides,
    rows: &[prodrome_reading::view::Entry<TodoEvent>],
    todo: &TodoId,
    goal: &TodoId,
    at: Datetime,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<TodoEvent, Refusal> {
    if !link::goals_of(rows, todo, at).contains(goal) {
        return Err(Refusal::bad_request(format!(
            "the todo moves no {}, so there is no move to drop",
            shown(goal.as_str())
        )));
    }
    let member = Referent::Here(todo.clone());
    let believed = Believed::of(sides, at, untrusted)
        .map_err(|failed| Refusal::internal(failed.to_string()))?;
    members::recompose(
        &Held::of(&believed, goal.as_str())?.stretch(at),
        &[],
        &[member],
        &Patch::Keep,
        &believed.stores(),
        at,
        actor,
    )
}

// Undo and redo are appends, since the chain never rewrites: undo is an involution over a todo's
// own stream, so `redo` is `undo` again once the last event's inverse equals the event before it.

fn nothing_to_undo(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "nothing to undo for {} — its stream carries no event to invert",
        shown(todo)
    ))
}

/// `Created` cannot be undone: the id would dangle with no record at all.
fn created_cannot_be_undone(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "Created cannot be undone: undoing {}'s Created would leave the id \
         dangling with no record — cancel it instead if it should not stand",
        shown(todo)
    ))
}

/// A todo's first priority cannot be undone: a record with none leaves the priority in force.
fn first_number_cannot_be_undone(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "the first priority of {} cannot be undone: set another one instead",
        shown(todo)
    ))
}

/// A change of effects cannot be undone yet: no verb writes one, so nothing restores the effects before it.
fn effects_cannot_be_undone(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "EffectsRevised cannot be undone yet: nothing restores the effects of {} before it",
        shown(todo)
    ))
}

/// A revision of an entry cannot be undone: the entry before it is no event to restore, and the
/// way back is a revision with the old words, or a retirement.
fn entry_cannot_be_undone(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "EntryRevised cannot be undone: revise or retire the entry of {} with `todo note` instead",
        shown(todo)
    ))
}

/// `Tended` cannot be undone: the tendings are a grow-only set.
fn tended_cannot_be_undone(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "Tended cannot be undone: {}'s passes are a grow-only set, and a pass \
         recorded stays recorded",
        shown(todo)
    ))
}

fn not_an_undo(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "the last act on {} is not an undo — there is nothing to redo",
        shown(todo)
    ))
}

/// What an undo or a redo reverses, as its note spells it: `undo of <hash>` or `redo of <hash>`,
/// printed by [`Reversal::note`] alone and read back by [`Reversal::of_note`] alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reversal {
    Undo {
        of: Hash,
    },
    /// The object an undo undid, again: the undo named.
    Redo {
        of: Hash,
    },
}

impl Reversal {
    const UNDO: &'static str = "undo of ";
    const REDO: &'static str = "redo of ";

    #[must_use]
    pub fn note(&self) -> String {
        match self {
            Self::Undo { of } => format!("{}{}", Self::UNDO, of),
            Self::Redo { of } => format!("{}{}", Self::REDO, of),
        }
    }

    #[must_use]
    pub fn of_note(note: &str) -> Option<Self> {
        if let Some(of) = note.strip_prefix(Self::UNDO) {
            return Hash::new(of).ok().map(|of| Self::Undo { of });
        }
        let of = note.strip_prefix(Self::REDO)?;
        Hash::new(of).ok().map(|of| Self::Redo { of })
    }
}

/// Which lifecycle outcome a `Reopened` cleared, read off the stream since a `Reopened` does
/// not name it.
enum Resolution {
    Completed,
    Cancelled,
}

fn resolution_before(prefix: &[(Hash, TodoEvent)]) -> Option<Resolution> {
    prefix.iter().rev().find_map(|(_, event)| match event {
        TodoEvent::Completed(_) => Some(Resolution::Completed),
        TodoEvent::Cancelled(_) => Some(Resolution::Cancelled),
        _ => None,
    })
}

/// The spec over a todo's own causal prefix. An `Authored` spec counts from any actor, as the
/// spec register reads it; a `SpecRevised` only where the policy says it binds.
fn spec_before(prefix: &[(Hash, TodoEvent)], untrusted: &Untrusted) -> Option<Term> {
    let mut spec = None;
    for (name, event) in prefix {
        match event {
            TodoEvent::Authored(record) => {
                if let Some(term) = record.payload.spec() {
                    spec = Some(term.clone());
                }
            }
            TodoEvent::SpecRevised(revised) if Policy::standing(untrusted, name, event).binds() => {
                spec = Some(revised.spec.clone());
            }
            TodoEvent::Created(_)
            | TodoEvent::Completed(_)
            | TodoEvent::Cancelled(_)
            | TodoEvent::Reopened(_)
            | TodoEvent::Tended(_)
            | TodoEvent::SpecRevised(_)
            | TodoEvent::EffectsRevised(_)
            | TodoEvent::EntryRevised(_) => {}
        }
    }
    spec
}

fn authored_before(prefix: &[(Hash, TodoEvent)]) -> Option<Authored> {
    prefix.iter().rev().find_map(|(_, event)| match event {
        TodoEvent::Authored(record) => Some((**record).clone()),
        _ => None,
    })
}

/// Two content records say the same thing: every field but `note`, which is the write's own
/// reason and never part of what it means.
#[must_use]
pub(crate) fn same_content(a: &Record, b: &Record) -> bool {
    a.kind == b.kind
        && a.created == b.created
        && a.body == b.body
        && a.spec == b.spec
        && a.rationale == b.rationale
        && a.waiting_on == b.waiting_on
        && a.detail == b.detail
        && a.source == b.source
        && a.subtodos == b.subtodos
        && a.notes == b.notes
}

/// Two events are the same act: same kind and content, ignoring `todo`, `at`, `actor` and
/// `note`.
#[must_use]
fn same_act(a: &TodoEvent, b: &TodoEvent) -> bool {
    match (a, b) {
        (TodoEvent::Completed(_), TodoEvent::Completed(_))
        | (TodoEvent::Cancelled(_), TodoEvent::Cancelled(_))
        | (TodoEvent::Reopened(_), TodoEvent::Reopened(_)) => true,
        (TodoEvent::SpecRevised(x), TodoEvent::SpecRevised(y)) => x.spec == y.spec,
        (TodoEvent::Authored(x), TodoEvent::Authored(y)) => same_content(&x.payload, &y.payload),
        _ => false,
    }
}

fn with_note(event: TodoEvent, note: String) -> TodoEvent {
    match event {
        TodoEvent::Created(mut e) => {
            e.note = note;
            TodoEvent::Created(e)
        }
        TodoEvent::Completed(mut e) => {
            e.note = note;
            TodoEvent::Completed(e)
        }
        TodoEvent::Cancelled(mut e) => {
            e.note = note;
            TodoEvent::Cancelled(e)
        }
        TodoEvent::Reopened(mut e) => {
            e.note = note;
            TodoEvent::Reopened(e)
        }
        TodoEvent::Tended(mut e) => {
            e.note = note;
            TodoEvent::Tended(e)
        }
        TodoEvent::SpecRevised(mut e) => {
            e.note = note;
            TodoEvent::SpecRevised(e)
        }
        TodoEvent::EffectsRevised(mut e) => {
            e.note = note;
            TodoEvent::EffectsRevised(e)
        }
        TodoEvent::EntryRevised(mut e) => {
            e.note = note;
            TodoEvent::EntryRevised(e)
        }
        TodoEvent::Authored(mut e) => {
            e.payload.note = note;
            TodoEvent::Authored(e)
        }
    }
}

/// The inverse of the stream's last event, with an empty note.
fn inverse_of_last(
    stream: &[(Hash, TodoEvent)],
    todo: &str,
    at: Datetime,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<TodoEvent, Refusal> {
    let Some((_, last)) = stream.last() else {
        return Err(nothing_to_undo(todo));
    };
    let prefix = &stream[..stream.len() - 1];
    match last {
        TodoEvent::Created(_) => Err(created_cannot_be_undone(todo)),
        TodoEvent::Tended(_) => Err(tended_cannot_be_undone(todo)),
        TodoEvent::EffectsRevised(_) => Err(effects_cannot_be_undone(todo)),
        TodoEvent::EntryRevised(_) => Err(entry_cannot_be_undone(todo)),
        TodoEvent::Completed(_) | TodoEvent::Cancelled(_) => {
            mk_reopened(todo, at, actor, "").map_err(|e| Refusal::bad_request(e.to_string()))
        }
        TodoEvent::Reopened(_) => {
            match resolution_before(prefix) {
                Some(Resolution::Completed) => mk_completed(todo, at, actor, "")
                    .map_err(|e| Refusal::bad_request(e.to_string())),
                Some(Resolution::Cancelled) => mk_cancelled(todo, at, actor, "")
                    .map_err(|e| Refusal::bad_request(e.to_string())),
                None => Err(nothing_to_undo(todo)),
            }
        }
        TodoEvent::SpecRevised(_) => match spec_before(prefix, untrusted) {
            Some(spec) => mk_spec_revised(todo, at, actor, spec, "")
                .map_err(|e| Refusal::bad_request(e.to_string())),
            None => Err(nothing_to_undo(todo)),
        },
        TodoEvent::Authored(undone) => {
            let Some(previous) = authored_before(prefix) else {
                return Err(nothing_to_undo(todo));
            };
            let spec = match undone.payload.spec() {
                None => fpl::mk_absent(),
                Some(_) => spec_before(prefix, untrusted)
                    .ok_or_else(|| first_number_cannot_be_undone(todo))?,
            };
            respecified(&previous, spec, at, actor, "")
        }
    }
}

/// The inverse of the last event on this todo.
///
/// `stream` is this todo's own events in causal order, never filtered by a moment: undo reads
/// what the chain holds, not what an instant believes. `untrusted` says which earlier revision
/// binds when undoing a write of the spec.
pub fn undo(
    stream: &[(Hash, TodoEvent)],
    todo: &str,
    at: Datetime,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<TodoEvent, Refusal> {
    let hash = stream.last().ok_or_else(|| nothing_to_undo(todo))?.0;
    let inverse = inverse_of_last(stream, todo, at, actor, untrusted)?;
    Ok(with_note(inverse, Reversal::Undo { of: hash }.note()))
}

/// The undone event, again: the last event is a redo target exactly when its own inverse is the
/// same act as the event before it, with no stored marker.
pub fn redo(
    stream: &[(Hash, TodoEvent)],
    todo: &str,
    at: Datetime,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<TodoEvent, Refusal> {
    if stream.len() < 2 {
        return Err(not_an_undo(todo));
    }
    let hash = stream[stream.len() - 1].0;
    let candidate = inverse_of_last(stream, todo, at, actor, untrusted)
        .map_err(|_refused| not_an_undo(todo))?;
    let (_, before_last) = &stream[stream.len() - 2];
    if !same_act(&candidate, before_last) {
        return Err(not_an_undo(todo));
    }
    Ok(with_note(candidate, Reversal::Redo { of: hash }.note()))
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDateTime;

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

    fn authored_of(event: TodoEvent) -> Authored {
        match event {
            TodoEvent::Authored(record) => *record,
            other => panic!("expected an Authored, got {}", other.kind_name()),
        }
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
        authored_of(built_at(todo, moment(day), actor).expect("a record"))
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
            let mine = adding(body, "ada", &Parses).map(|e| authored_of(e).payload.body);
            let theirs = adding(body, "triage", &Parses).map(|e| authored_of(e).payload.body);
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
        let twice = authored_of(append(&events, "Second", 9).expect("appends"));
        assert_eq!(twice.payload.detail.as_str(), "First *note*\n\nSecond");
        assert!(append(&events, "x ]", 9).is_err());
    }

    /// Confirmation is a trusted re-append of the same content, with a new actor and instant;
    /// nothing is confirmed twice and nobody confirms themselves.
    #[test]
    fn confirming_re_appends_the_same_content_under_the_trusted_actor() {
        let theirs = built(&a_todo(), 7, "triage");
        let confirm = |record: &Authored, actor: &str, note: &str| {
            let events = [TodoEvent::Authored(Box::new(record.clone()))];
            let chain = suzatary_signatures::believed::Preview::chain(&events);
            confirm_todo(chain.sides(), "filething", at(8), actor, &untrusted(), note)
        };
        let mine = authored_of(confirm(&theirs, "ada", "checked the deadline").expect("confirms"));
        assert_eq!(mine.actor.as_str(), "ada");
        assert_eq!(mine.payload.body.as_str(), theirs.payload.body.as_str());
        assert_eq!(mine.payload.spec, theirs.payload.spec);
        assert_eq!(mine.payload.rationale, theirs.payload.rationale);
        assert_eq!(mine.payload.created, theirs.payload.created);
        assert_eq!(mine.payload.note, "checked the deadline");
        assert_ne!(mine.at, theirs.at);

        assert_eq!(
            confirm(&mine, "ada", "").unwrap_err().message(),
            "'filething' was last authored by 'ada', a trusted actor — there is nothing to confirm"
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

        let record = authored_of(built_at(&a_todo(), now, "ada").expect("a record"));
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
        let TodoEvent::SpecRevised(revised) = &appended else {
            panic!("expected a SpecRevised, got {}", appended.kind_name())
        };
        assert_eq!(revised.spec, first);
    }

    /// A todo authored directly with real typst markup in `detail`.
    fn hand_authored_detail(detail: &str) -> Authored {
        authored_of(
            mk_authored(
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
        let id = before.todo.as_str().to_owned();
        let after = authored_of(
            update_todo(
                &held_in(&id, &[TodoEvent::Authored(Box::new(before))]),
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

    fn performs() -> Reference {
        Reference::Proposal(suzatary_base::reference::ProposalRef {
            conversation: suzatary_base::conversation_id::ConversationId::new("2026-09-17-1")
                .expect("a slug"),
            index: 3,
        })
    }

    fn a_decision() -> NewDecision {
        NewDecision {
            body: "Send Re: the deed to Harrow".to_owned(),
            performs: performs(),
            detail: "To: counsel@example.test\n\nHere is where things stand.".to_owned(),
            source: String::new(),
        }
    }

    fn record_of(event: TodoEvent) -> Record {
        authored_of(event).payload
    }

    /// The reference round-trips off `detail`'s first line.
    #[test]
    fn the_reference_round_trips_off_the_first_line() {
        let record = record_of(
            build_decision(&a_decision(), moment(17), "assistant", &BTreeSet::new())
                .expect("a record"),
        );
        assert_eq!(decision_reference(&record), Some(performs()));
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
        let mut events = vec![TodoEvent::Authored(Box::new(built(&a_todo(), 7, "ada")))];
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

    #[test]
    fn a_spec_reads_back_as_itself() {
        let own = fpl::mk_flat(0.4).expect("a flat");
        let mean = |members: Vec<(f64, Term)>, p: f64| {
            let members = members
                .into_iter()
                .map(|(weight, term)| Member { weight, term })
                .collect();
            fpl::mk_mean(members, p).expect("a mean")
        };
        for spec in [
            fpl::mk_absent(),
            own.clone(),
            mean(
                vec![(1.0, own.clone()), (1.0, reference("aaa"))],
                fpl::PRIORITY_POWER,
            ),
            mean(
                vec![(1.0, reference("aaa")), (1.0, reference("bbb"))],
                fpl::PRIORITY_POWER,
            ),
            mean(
                vec![
                    (1.0, own.clone()),
                    (1.0, own.clone()),
                    (1.0, reference("aaa")),
                ],
                fpl::PRIORITY_POWER,
            ),
            mean(
                vec![(1.0, reference("aaa")), (1.0, own.clone())],
                fpl::PRIORITY_POWER,
            ),
            mean(
                vec![(2.0, own.clone()), (1.0, reference("aaa"))],
                fpl::PRIORITY_POWER,
            ),
            mean(vec![(1.0, own.clone()), (1.0, reference("aaa"))], 0.0),
            Composed {
                own: own.clone(),
                children: vec![("aaa".to_owned(), 2), ("bbb".to_owned(), 1)],
                p: 0.0,
            }
            .spec(),
        ] {
            assert_eq!(Composed::of(&spec).spec(), spec);
        }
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
        let refused = add_subtodo(&parent, "scanforms", &stores, at(8), "ada").expect_err("a loop");
        assert!(
            refused
                .message()
                .contains("on a loop: filething → scanforms → printer → filething"),
            "{}",
            refused.message()
        );
        let none = fpl::Stores::new();
        let own = add_subtodo(&parent, "filething", &none, at(8), "ada").expect_err("itself");
        assert!(own.message().contains("on a loop"), "{}", own.message());
        let twice = parent_with(&["scanforms"]);
        assert!(add_subtodo(&twice, "scanforms", &none, at(8), "ada").is_err());
    }

    /// Suffixing beats refusing, and no id is ever reused.
    #[test]
    fn a_taken_id_takes_the_next_free_suffix() {
        let mut known: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        assert_eq!(fresh_id("water", &known).expect("free"), "water");
        known.insert("water".to_owned());
        assert_eq!(fresh_id("water", &known).expect("free"), "water2");
        known.insert("water2".to_owned());
        assert_eq!(fresh_id("water", &known).expect("free"), "water3");
        // The suffix eats into the cut, so the id never grows past its cap.
        let long = "a".repeat(ID_CHARS);
        known.insert(long.clone());
        let next = fresh_id(&long, &known).expect("free");
        assert_eq!(next.chars().count(), ID_CHARS);
        assert!(next.ends_with('2'));
    }
}
