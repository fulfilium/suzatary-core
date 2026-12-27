//! The Edit sheet: the one place where a person types what a todo does, when it is due, and its words. One Save is one
//! act, which the box takes or refuses whole.

use std::collections::BTreeSet;

use crate::chrome::para;
use chrono::{NaiveDate, NaiveDateTime};
use components::{Chosen, Disclosure, Field, Fold, Go, Label, button, chips, choice};
use prosopon::ToastKind;
use suzatary_api::wire::{Attachment, Edited, Grouped, Timing};
use suzatary_base::day::parse_day;
use suzatary_base::escape::{Escaped, unescape_markup};
use suzatary_base::term_json;
use suzatary_record::role::SITUATION;
use suzatary_record::wire::Work;
use suzatary_todo::authoring::Recurrence;
use suzatary_todo::wire::todo::{Authored, Entry};
use viewtree::node::slot;
use viewtree::{Node, view};

use crate::form::{self, LINE, Markup, Refusal};
use crate::forms::{Draft, Forms};
use crate::groups::Chip;
use crate::held::Folded;
use crate::runtime::{self, Act, Effect, TodoWrite, act, alert};
use crate::serves::{Asked, ServesMsg, Serving};
use crate::todoparts::{is_open, kind};

const BODY: &str = "edit-body";
const DUE: &str = "edit-due";
const DAYS: &str = "edit-days";
/// Where a refusal of the whole edit stands.
const WHOLE: &str = "edit";
const CHANGED: &str =
    "This todo changed after you opened this form. Save again to put your words over that change.";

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

/// The sheet holds the open form. A sheet shut without a Save keeps its form, so a tap beside it loses no words. Save
/// shuts the sheet at once.
pub(crate) type Editing = Forms<Form>;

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

/// What the store lets the sheet edit of a todo.
pub(crate) enum Editable<'a> {
    Acts(Option<&'a Work>),
    Holds,
}

/// A todo as the store holds it now.
pub(crate) struct Stored<'a> {
    pub(crate) entry: &'a Entry,
    pub(crate) of: &'a Authored,
    pub(crate) does: Editable<'a>,
    pub(crate) now: NaiveDateTime,
}

/// Whether the store changed a part of the todo that was also typed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Meets {
    Apart,
    Clash,
}

impl<'a> Editable<'a> {
    /// `works` are the todo's own readings; a store can hold a link from a goal, and only this sheet takes it off.
    pub(crate) fn of(e: &Entry, works: &'a [Work]) -> Editable<'a> {
        let linked = works.iter().any(|work| !work.goals.is_empty());
        let action = e.authored.as_ref().is_some_and(|a| kind(a) != SITUATION);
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

impl Form {
    fn of(stored: &Stored) -> Form {
        let Stored {
            entry,
            of,
            does,
            now,
        } = stored;
        let plan = match does {
            Editable::Holds => None,
            Editable::Acts(work) => {
                let due = work.and_then(|work| work.due.clone());
                let when = due.map_or_else(
                    || {
                        of.spec
                            .as_deref()
                            .and_then(|spec| term_json::from_json(spec).ok())
                            .and_then(|term| Recurrence::in_force(&term, *now))
                            .map_or(When::Neither, |round| {
                                When::Repeats(round.days().to_string())
                            })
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
            todo: entry.todo.clone(),
            unconfirmed: entry.unconfirmed,
            body: Markup::of(typed_form(&of.body)),
            detail: Markup::of(typed_form(&of.detail)),
            waiting: of.waiting_on.clone(),
            plan,
            switched: BTreeSet::new(),
            more: Fold::Shut,
            said: None,
            of: (*of).clone(),
        }
    }

    /// Puts what is typed over what the store holds now. A part that nobody typed in takes the store's words.
    fn rebase(&mut self, stored: &Stored) -> Meets {
        let fresh = Form::of(stored);
        let mut meets = Meets::Apart;
        let mut takes = |typed: &str, was: &str, now: &str| {
            let (typed, was, now) = (typed.trim(), was.trim(), now.trim());
            if typed != was && was != now && typed != now {
                meets = Meets::Clash;
            }
            typed == was && was != now
        };
        for (mine, was, theirs) in [
            (&mut self.body, &self.of.body, fresh.body),
            (&mut self.detail, &self.of.detail, fresh.detail),
        ] {
            if takes(&mine.text, &typed_form(was), &theirs.text) {
                mine.reset(theirs.text);
            }
        }
        if takes(&self.waiting, &self.of.waiting_on, &fresh.waiting) {
            self.waiting = fresh.waiting;
        }
        match (&mut self.plan, fresh.plan) {
            (Some(plan), Some(now)) => {
                if plan.when == plan.was {
                    plan.when = now.was.clone();
                } else if plan.was != now.was && plan.when != now.was {
                    meets = Meets::Clash;
                }
                plan.was = now.was;
                plan.serving.rebase(now.serving);
            }
            (none @ None, now) => *none = now,
            (Some(_), None) => {}
        }
        self.unconfirmed = fresh.unconfirmed;
        self.of = fresh.of;
        meets
    }

    fn edited(&mut self) {
        self.said = None;
        if let Some(plan) = &mut self.plan {
            plan.serving.edited();
        }
    }

    /// The field that takes the focus.
    fn typed(&mut self, m: EditMsg) -> Option<String> {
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
                    return plan.serving.add(goal);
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
        None
    }

    fn chips(&self, rows: Option<&Folded>) -> Vec<Chip> {
        rows.map(|rows| rows.groups().chips(&self.todo))
            .unwrap_or_default()
    }

    /// New editors for the two texts, for a form that comes back to the page.
    fn reopen(&mut self) {
        self.body.reopen();
        self.detail.reopen();
    }

    /// The groups the edit leaves the todo in.
    fn lit(&self, of: &[Chip]) -> BTreeSet<String> {
        of.iter()
            .filter(|chip| (chip.tap == Attachment::Detach) != self.switched.contains(&chip.group))
            .map(|chip| chip.group.clone())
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
            return Err(self.say(BODY, "Say what is to be done."));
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
            .map_err(|(field, words)| self.say(field, words))?;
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

    fn say(&mut self, field: &'static str, words: &str) -> (Option<String>, String) {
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
                form::since(today),
                day,
                &self.said_at(DUE),
                EditMsg::When,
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
        let groups = self.chips(rows);
        let lit = self.lit(&groups);
        let switches = (!groups.is_empty()).then(|| {
            let options = groups.into_iter().map(|chip| {
                let words = Label::from(chip.group.as_str());
                (chip.group, words)
            });
            vec![
                view! { P "editlabel" ["Groups"] },
                chips("Groups", &lit, options, |group| {
                    Go::Act(EditMsg::Switch(group.clone()))
                }),
            ]
        });
        let mut parts = vec![
            view! { P "editlabel" ["Details"] },
            self.detail.view("edit-detail", "Details", EditMsg::Detail),
            form::submits(
                &Field::new("edit-waiting", "Waits on", LINE, self.waiting.as_str()),
                &self.waiting,
                EditMsg::Waiting,
                Some(EditMsg::Save),
            ),
        ];
        parts.extend(switches.into_iter().flatten());
        parts
    }
}

impl Draft for Form {
    fn todo(&self) -> &str {
        &self.todo
    }

    fn refuse(&mut self, words: &str) {
        self.reopen();
        self.say(WHOLE, words);
    }
}

impl Forms<Form> {
    pub(crate) fn open_sheet<A>(&mut self, stored: &Stored) -> Vec<Effect<A>> {
        let todo = &stored.entry.todo;
        if self.is_sent(todo) {
            return vec![Effect::Toast {
                words: "The last change to this todo is still being saved.".to_owned(),
                kind: ToastKind::Info,
            }];
        }
        self.open(todo, |typed| match typed {
            None => Form::of(stored),
            Some(mut form) => {
                form.reopen();
                if form.rebase(stored) == Meets::Clash {
                    form.say(WHOLE, CHANGED);
                }
                form
            }
        });
        Vec::new()
    }

    pub(crate) fn fold(&self) -> Fold {
        Fold::of_open(self.opened().is_some())
    }

    /// `stored` gives the todo as the store holds it, and `ask` names the todo that the act is about.
    pub(crate) fn update<'a, A>(
        &mut self,
        chain: &str,
        rows: Option<&Folded>,
        m: EditMsg,
        stored: impl FnOnce(&str) -> Option<Stored<'a>>,
        ask: impl FnOnce(String) -> A,
    ) -> Vec<Effect<A>> {
        let Some(form) = self.opened_mut() else {
            return Vec::new();
        };
        match m {
            EditMsg::Shut => {
                self.shut();
                Vec::new()
            }
            EditMsg::Save => {
                let meets = stored(&form.todo).map_or(Meets::Apart, |now| form.rebase(&now));
                if meets == Meets::Clash {
                    form.say(WHOLE, CHANGED);
                    return vec![alert(CHANGED.to_owned())];
                }
                match form.read(rows) {
                    Err((field, words)) => std::iter::once(alert(words))
                        .chain(field.map(|field| Effect::Focus { field }))
                        .collect(),
                    Ok(None) => {
                        self.forget();
                        Vec::new()
                    }
                    Ok(Some(edited)) => {
                        self.send();
                        let ask = ask(edited.todo.clone());
                        let edit = Act::Write {
                            chain: chain.to_owned(),
                            when: runtime::When::Now,
                            hold_ms: 0,
                            write: TodoWrite::Edit {
                                edited: Box::new(edited),
                            },
                        };
                        vec![act(ask, edit)]
                    }
                }
            }
            m => form
                .typed(m)
                .map(|field| Effect::Focus { field })
                .into_iter()
                .collect(),
        }
    }

    pub(crate) fn view(&self, rows: Option<&Folded>, today: NaiveDate) -> Node<EditMsg> {
        slot(self.opened().map(|form| form.view(rows, today)))
    }
}

pub(crate) fn saved<A>() -> Effect<A> {
    Effect::Toast {
        words: "Saved".to_owned(),
        kind: ToastKind::Info,
    }
}
