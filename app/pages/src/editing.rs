//! The Edit sheet: the one place where a person types what a todo does, when it is due, and its words. One Save is one
//! act, which the box takes or refuses whole.

use std::collections::BTreeSet;

use chrono::NaiveDate;
use components::{
    Chosen, Disclosure, Field, Fold, Go, Role as ToggleRole, Switch, button, choice, toggle,
};
use prosopon::ToastKind;
use suzatary_api::wire::{Attachment, Edited, Grouped, Timing};
use suzatary_base::day::parse_day;
use suzatary_base::escape::{Escaped, unescape_markup};
use suzatary_record::wire::Work;
use suzatary_todo::wire::todo::{Authored, Entry};
use viewtree::kit::para;
use viewtree::node::slot;
use viewtree::{Node, view};

use crate::form::{self, LINE, Markup, Refusal};
use crate::groups::Chip;
use crate::held::Folded;
use crate::runtime::{Act, AppEffect, Effect, Secret, alert};
use crate::serves::{Asked, ServesMsg, Serving};
use crate::todoparts::{is_open, kind};

const BODY: &str = "edit-body";
const DUE: &str = "edit-due";
const DAYS: &str = "edit-days";
/// Where a refusal of the whole edit stands.
const WHOLE: &str = "edit";
/// When the todo is to be done, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
enum When {
    Deadline(String),
    Repeats(String),
    Neither,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhenKind {
    Deadline,
    Repeats,
    Neither,
}

const KINDS: [(WhenKind, &str); 3] = [
    (WhenKind::Deadline, "Deadline"),
    (WhenKind::Repeats, "Repeats"),
    (WhenKind::Neither, "Neither"),
];

impl When {
    fn kind(&self) -> WhenKind {
        match self {
            When::Deadline(_) => WhenKind::Deadline,
            When::Repeats(_) => WhenKind::Repeats,
            When::Neither => WhenKind::Neither,
        }
    }

    fn asked(&self) -> Asked {
        match self {
            When::Deadline(_) => Asked::DoneAndMissed,
            When::Repeats(_) | When::Neither => Asked::Done,
        }
    }

    fn read(&self) -> Result<Timing, (&'static str, &'static str)> {
        match self {
            When::Neither => Ok(Timing::Never),
            When::Deadline(day) => parse_day(day)
                .map(|day| Timing::Due { day })
                .map_err(|_| (DUE, "Give the day.")),
            When::Repeats(days) => form::days(days)
                .map(|days| Timing::Every { days })
                .map_err(|words| (DAYS, words)),
        }
    }
}

/// What an action does and when. A goal, a group and a settled todo have none.
#[derive(Debug, Clone)]
struct Plan {
    was: When,
    when: When,
    serving: Serving,
}

#[derive(Debug, Clone)]
pub(crate) struct Form {
    todo: String,
    of: Authored,
    unconfirmed: bool,
    body: Markup,
    detail: Markup,
    waiting: String,
    plan: Option<Plan>,
    /// The groups whose switch stands other than the store has it.
    switched: BTreeSet<String>,
    more: Fold,
    said: Option<(&'static str, Refusal)>,
}

/// The sheet and the form it holds. A sheet shut without a Save keeps its form, so a tap beside it loses no words; the
/// form goes when another todo is opened, when the todo has changed, and when it is saved. Save shuts the sheet at once,
/// and a refusal opens it again.
#[derive(Debug, Clone, Default)]
pub(crate) enum Editing {
    #[default]
    Empty,
    Shut(Box<Form>),
    Open(Box<Form>),
    Sent(Box<Form>),
}

#[derive(Debug, Clone)]
pub enum EditMsg {
    Shut,
    Body(String),
    Detail(String),
    Waiting(String),
    Kind(WhenKind),
    When(String),
    Serves(ServesMsg),
    Switch(String),
    More(Fold),
    Save,
}

/// What the page does after a message.
pub(crate) enum Asks {
    Nothing,
    Focus(String),
    Say {
        words: String,
        field: Option<String>,
    },
    Act(Act),
}

/// What the store lets the sheet edit of a todo.
pub(crate) enum Editable<'a> {
    Acts(Option<&'a Work>),
    Holds,
}

impl Asks {
    pub(crate) fn effects<A>(self, ask: A) -> Vec<Effect<A>> {
        match self {
            Asks::Nothing => Vec::new(),
            Asks::Focus(field) => vec![Effect::Focus { field }],
            Asks::Say { words, field } => std::iter::once(alert(words))
                .chain(field.map(|field| Effect::Focus { field }))
                .collect(),
            Asks::Act(act) => vec![Effect::Other(AppEffect::Act {
                ask,
                act,
                secret: Secret::None,
            })],
        }
    }
}

impl<'a> Editable<'a> {
    /// `works` are the todo's own readings; a store can hold a link from a goal, and only this sheet takes it off.
    pub(crate) fn of(e: &Entry, works: &'a [Work]) -> Editable<'a> {
        let linked = works.iter().any(|work| !work.goals.is_empty());
        let action = e.authored.as_ref().is_some_and(|a| kind(a) != "situation");
        if is_open(e) && (linked || action) {
            Editable::Acts(works.first())
        } else {
            Editable::Holds
        }
    }
}

/// The stored words as a person types them.
fn typed_form(stored: &str) -> String {
    unescape_markup(&Escaped::from_chain(stored.to_owned())).unwrap_or_else(|_| stored.to_owned())
}

/// The days of the repeat inside a todo's own spec.
fn repeats(spec: &serde_json::Value) -> Option<u32> {
    let own = || {
        matches!(spec.get("kind")?.as_str()?, "recur" | "periodic").then_some(())?;
        let points = spec.get("term")?.get("points")?.as_array()?;
        let [a, b] = points.as_slice() else {
            return None;
        };
        let at = |p: &serde_json::Value| crate::zone::ms(p.get("at")?.as_str()?);
        let value = |p: &serde_json::Value| p.get("value")?.as_f64();
        let days = u32::try_from((at(b)? - at(a)?) / 86_400_000).ok()?;
        // A repeat that is set from its days alone falls to nothing over twice as many.
        Some(if value(a)? >= 1.0 && value(b)? <= 0.0 {
            days / 2
        } else {
            days
        })
    };
    own().or_else(|| match spec {
        serde_json::Value::Object(members) => members.values().find_map(repeats),
        serde_json::Value::Array(members) => members.iter().find_map(repeats),
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => None,
    })
}

impl Form {
    fn of(e: &Entry, of: Authored, does: &Editable) -> Form {
        let plan = match does {
            Editable::Holds => None,
            Editable::Acts(work) => {
                let due = work.and_then(|work| work.due.clone());
                let when = due.map_or_else(
                    || {
                        of.spec
                            .as_deref()
                            .and_then(repeats)
                            .map_or(When::Neither, |days| When::Repeats(days.to_string()))
                    },
                    When::Deadline,
                );
                Some(Plan {
                    was: when.clone(),
                    when,
                    serving: Serving::of(work.map_or(&[], |work| &work.goals)),
                })
            }
        };
        Form {
            todo: e.todo.clone(),
            unconfirmed: e.unconfirmed,
            body: Markup::of(typed_form(&of.body)),
            detail: Markup::of(typed_form(&of.detail)),
            waiting: of.waiting_on.clone(),
            plan,
            switched: BTreeSet::new(),
            more: Fold::Shut,
            said: None,
            of,
        }
    }

    /// Whether the form still edits what `now` holds.
    fn edits(&self, now: &Authored) -> bool {
        let read = |a: &Authored| {
            (
                a.body.clone(),
                a.detail.clone(),
                a.waiting_on.clone(),
                a.spec.clone(),
            )
        };
        read(&self.of) == read(now)
    }

    fn edited(&mut self) {
        self.said = None;
        if let Some(plan) = &mut self.plan {
            plan.serving.edited();
        }
    }

    fn typed(&mut self, m: EditMsg) -> Asks {
        self.edited();
        match (m, &mut self.plan) {
            (EditMsg::Body(words), _) => self.body.text = words,
            (EditMsg::Detail(words), _) => self.detail.text = words,
            (EditMsg::Waiting(words), _) => self.waiting = words,
            (EditMsg::Kind(kind), Some(plan)) => {
                let blank = match kind {
                    WhenKind::Deadline => When::Deadline(String::new()),
                    WhenKind::Repeats => When::Repeats(String::new()),
                    WhenKind::Neither => When::Neither,
                };
                plan.when = if plan.was.kind() == kind {
                    plan.was.clone()
                } else {
                    blank
                };
            }
            (EditMsg::When(words), Some(plan)) => match &mut plan.when {
                When::Deadline(typed) | When::Repeats(typed) => *typed = words,
                When::Neither => {}
            },
            (EditMsg::Serves(m), Some(plan)) => match m {
                ServesMsg::Typed { goal, level, words } => plan.serving.typed(goal, level, words),
                ServesMsg::Find(words) => plan.serving.find(words),
                ServesMsg::Add(goal) => {
                    return plan.serving.add(goal).map_or(Asks::Nothing, Asks::Focus);
                }
                ServesMsg::TakeOff(goal) => plan.serving.take_off(goal),
                ServesMsg::Send => {}
            },
            (EditMsg::Switch(group), _) => {
                if !self.switched.remove(&group) {
                    self.switched.insert(group);
                }
            }
            (EditMsg::More(fold), _) => {
                self.detail.reopen();
                self.more = fold;
            }
            (EditMsg::Kind(_) | EditMsg::When(_) | EditMsg::Serves(_), None)
            | (EditMsg::Shut | EditMsg::Save, _) => {}
        }
        Asks::Nothing
    }

    fn chips(&self, rows: Option<&Folded>) -> Vec<Chip> {
        rows.map(|rows| rows.groups().chips(&self.todo))
            .unwrap_or_default()
    }

    /// The groups, each with how the edit leaves the todo in it.
    fn groups(&self, rows: Option<&Folded>) -> Vec<(String, Switch)> {
        self.chips(rows)
            .into_iter()
            .map(|chip| {
                let is_in = chip.tap == Attachment::Detach;
                let is_in = is_in != self.switched.contains(&chip.group);
                (chip.group, Switch::from(is_in))
            })
            .collect()
    }

    /// The edit as the box takes it: a part that nobody changed is not in it, and an edit of no part is none.
    fn read(&mut self, rows: Option<&Folded>) -> Result<Option<Edited>, (Option<String>, String)> {
        self.edited();
        let changed = |markup: &Markup, stored: &str| {
            let words = markup.text.trim();
            (words != typed_form(stored).trim()).then(|| words.to_owned())
        };
        let body = changed(&self.body, &self.of.body);
        if body.as_ref().is_some_and(String::is_empty) {
            return Err(self.refuse(BODY, "Say what is to be done."));
        }
        let detail = changed(&self.detail, &self.of.detail);
        let waiting = self.waiting.trim();
        let waiting_on = (waiting != self.of.waiting_on.trim()).then(|| waiting.to_owned());
        let timing = self
            .plan
            .as_ref()
            .filter(|plan| plan.when != plan.was)
            .map(|plan| plan.when.read())
            .transpose()
            .map_err(|(field, words)| self.refuse(field, words))?;
        let goals = self
            .plan
            .as_mut()
            .map(|plan| plan.serving.read(plan.when.asked(), rows))
            .transpose()
            .map_err(|(field, words)| (Some(field), words))?
            .unwrap_or_default();
        let groups: Vec<Grouped> = self
            .chips(rows)
            .into_iter()
            .filter(|chip| self.switched.contains(&chip.group))
            .map(|chip| Grouped {
                group: chip.group,
                how: chip.tap,
            })
            .collect();
        let untouched = body.is_none()
            && detail.is_none()
            && waiting_on.is_none()
            && timing.is_none()
            && goals.is_empty()
            && groups.is_empty();
        Ok((!untouched).then(|| Edited {
            todo: self.todo.clone(),
            body,
            detail,
            waiting_on,
            timing,
            goals,
            groups,
        }))
    }

    fn refuse(&mut self, field: &'static str, words: &str) -> (Option<String>, String) {
        let mut said = Refusal::default();
        said.say(words);
        self.said = Some((field, said));
        (Some(field.to_owned()), words.to_owned())
    }

    fn said_at(&self, field: &str) -> Refusal {
        self.said
            .as_ref()
            .filter(|(at, _)| *at == field)
            .map(|(_, said)| said.clone())
            .unwrap_or_default()
    }

    fn view(&self, rows: Option<&Folded>, today: NaiveDate) -> Node<EditMsg> {
        view! { Div "pickerhead draftform editform" [
            self.unconfirmed.then(|| para("meta", "Written by triage. A change you save makes it yours.")),
            view! { P "editlabel" ["Todo"] },
            self.body.view(BODY, "Todo", EditMsg::Body),
            self.said_at(BODY).view(),
            self.plan.as_ref().map(|plan| self.plan_view(plan, rows, today)),
            Disclosure::new("Details, what it waits on, groups", self.more, "editmore")
                .drawn("editmore", EditMsg::More(self.more.flip()), || self.more_view(rows)),
            view! { Div "addfoot" [
                self.said_at(WHOLE).view(),
                button("Save", Go::Act(EditMsg::Save)),
            ] },
        ] }
    }

    fn plan_view(
        &self,
        plan: &Plan,
        rows: Option<&Folded>,
        today: NaiveDate,
    ) -> Vec<Node<EditMsg>> {
        let kinds = choice(
            "When it is to be done",
            &Chosen::Required(plan.when.kind()),
            KINDS.map(|(kind, label)| (kind, label.into())),
            |kind| Go::Act(EditMsg::Kind(*kind)),
        );
        let when = match &plan.when {
            When::Neither => None,
            When::Deadline(day) => Some(form::day(
                DUE,
                "Do it by",
                (Some(today), None),
                day,
                &self.said_at(DUE),
                EditMsg::When,
                EditMsg::Save,
            )),
            When::Repeats(days) => {
                let field = Field::new(DAYS, "Repeats every … days", LINE, days.as_str())
                    .said(self.said_at(DAYS).said());
                Some(view! { Div "editdays" [
                    form::submits(&field, days, EditMsg::When, Some(EditMsg::Save)),
                    para("meta", "Each goal falls again until the next time."),
                ] })
            }
        };
        let serves = plan
            .serving
            .view(&self.todo, plan.when.asked(), rows)
            .map(|m| match m {
                ServesMsg::Send => EditMsg::Save,
                m => EditMsg::Serves(m),
            });
        vec![
            kinds,
            view! { Div "editwhen" [when] },
            view! { H2 "edithead" ["What it does for your goals"] },
            serves,
        ]
    }

    fn more_view(&self, rows: Option<&Folded>) -> Vec<Node<EditMsg>> {
        let groups = self.groups(rows);
        let switches = (!groups.is_empty()).then(|| {
            let switches: Vec<Node<EditMsg>> = groups
                .into_iter()
                .map(|(group, on)| {
                    toggle(
                        ToggleRole::Switch,
                        group.as_str(),
                        on,
                        Go::Act(EditMsg::Switch(group.clone())),
                    )
                })
                .collect();
            view! { Div "chipfield" [
                view! { Span "chipprompt" ["Groups"] },
                view! { Div "chiprow" [switches] },
            ] }
        });
        vec![
            view! { P "editlabel" ["Details"] },
            self.detail.view("edit-detail", "Details", EditMsg::Detail),
            form::submits(
                &Field::new("edit-waiting", "Waits on", LINE, self.waiting.as_str()),
                &self.waiting,
                EditMsg::Waiting,
                Some(EditMsg::Save),
            ),
            slot(switches),
        ]
    }
}

impl Editing {
    pub(crate) fn open(&mut self, e: &Entry, does: &Editable) {
        let Some(now) = e.authored.clone() else {
            return;
        };
        *self = match std::mem::take(self) {
            Editing::Shut(mut form) | Editing::Open(mut form) | Editing::Sent(mut form)
                if form.todo == e.todo && form.edits(&now) =>
            {
                form.body.reopen();
                form.detail.reopen();
                Editing::Open(form)
            }
            Editing::Empty | Editing::Shut(_) | Editing::Open(_) | Editing::Sent(_) => {
                Editing::Open(Box::new(Form::of(e, now, does)))
            }
        };
    }

    pub(crate) fn fold(&self) -> Fold {
        match self {
            Editing::Open(_) => Fold::Open,
            Editing::Empty | Editing::Shut(_) | Editing::Sent(_) => Fold::Shut,
        }
    }

    pub(crate) fn update(&mut self, chain: &str, rows: Option<&Folded>, m: EditMsg) -> Asks {
        let Editing::Open(form) = self else {
            return Asks::Nothing;
        };
        let (next, asks) = match m {
            EditMsg::Shut => (Editing::Shut as fn(_) -> _, Asks::Nothing),
            EditMsg::Save => match form.read(rows) {
                Err((field, words)) => return Asks::Say { words, field },
                Ok(None) => {
                    *self = Editing::Empty;
                    return Asks::Nothing;
                }
                Ok(Some(edited)) => (
                    Editing::Sent as fn(_) -> _,
                    Asks::Act(Act::Edit {
                        chain: chain.to_owned(),
                        edited: Box::new(edited),
                    }),
                ),
            },
            m => return form.typed(m),
        };
        if let Editing::Open(form) = std::mem::take(self) {
            *self = next(form);
        }
        asks
    }

    pub(crate) fn saved<A>(&mut self) -> Vec<Effect<A>> {
        if let Editing::Sent(_) = self {
            *self = Editing::Empty;
        }
        vec![Effect::Toast {
            words: "Saved".to_owned(),
            kind: ToastKind::Info,
        }]
    }

    /// The box took nothing: the form that was sent stands again as it was typed, with the reason above Save.
    pub(crate) fn refused<A>(&mut self, words: String) -> Vec<Effect<A>> {
        *self = match std::mem::take(self) {
            Editing::Sent(mut form) => {
                form.refuse(WHOLE, &words);
                Editing::Open(form)
            }
            editing @ (Editing::Empty | Editing::Shut(_) | Editing::Open(_)) => editing,
        };
        vec![alert(words)]
    }

    pub(crate) fn view(&self, rows: Option<&Folded>, today: NaiveDate) -> Vec<Node<EditMsg>> {
        match self {
            Editing::Open(form) => vec![form.view(rows, today)],
            Editing::Empty | Editing::Shut(_) | Editing::Sent(_) => Vec::new(),
        }
    }
}
