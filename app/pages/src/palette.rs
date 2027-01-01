// The command palette: the rows typed words find at once, and the mail asked for once typing rests.

use suzatary_api::wire::MailSearchPayload;
use suzatary_topics::wire::topics::{ConversationsPayload, RowWords};
use viewtree::Attr::{
    AriaDisabled, AriaLabel, AriaSelected, Autocomplete, Class, Data, Placeholder, Role,
    Spellcheck, Type, Value,
};
use viewtree::kit::Reading;
use viewtree::node::{Key, el};
use viewtree::{Node, Stroke, Tag, view};

use crate::chats::DEBOUNCE_MS;
use crate::chrome::told;
use crate::destination;
use crate::named::Known;
use crate::places::{GLANCE, Question};
use crate::rank::{Folded, Needle, rank};
use crate::route::Route;
use crate::runtime::Effect;
use prosopon::answered;
use viewtree::Answer;

/// The name of the field, which the host focuses.
pub(crate) const FIELD: &str = "palette";

/// How many local rows are shown.
const MOST: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Opened,
    Rested(String),
    Mail(String),
}

viewtree::kinded!(Ask: Opened, Rested, Mail);

/// What choosing a row does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Then {
    Go(Route),
    /// The act of the page beneath that has these words.
    Do(String),
}

/// Whether a row can be taken.
#[derive(Debug, Clone, PartialEq)]
enum Does {
    Takes(Then),
    /// It cannot, in words.
    Not(String),
}

/// What stands at the end of a row.
#[derive(Debug, Clone, PartialEq)]
enum Hint {
    Words(String),
    /// Each way to press it.
    Keys(Vec<Vec<Stroke>>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    label: String,
    hint: Hint,
    does: Does,
    /// What the typed words are matched against.
    search: Folded,
}

impl Row {
    fn new(label: &str, hint: &str, search: &str, then: Then) -> Row {
        Row {
            label: label.to_owned(),
            hint: Hint::Words(hint.to_owned()),
            does: Does::Takes(then),
            search: Folded::of(search),
        }
    }

    /// An act of the page beneath, pressed by `keys`, or why it cannot be done now.
    pub(crate) fn act(words: &str, keys: Vec<Vec<Stroke>>, can: Result<(), String>) -> Row {
        let (hint, does) = match can {
            Ok(()) => (Hint::Keys(keys), Does::Takes(Then::Do(words.to_owned()))),
            Err(why) => (Hint::Words(why.clone()), Does::Not(why)),
        };
        Row {
            label: words.to_owned(),
            hint,
            does,
            search: Folded::of(words),
        }
    }

    fn can(&self) -> bool {
        matches!(self.does, Does::Takes(_))
    }
}

/// The conversations as the tab holds them.
#[derive(Debug, Clone, PartialEq)]
enum Talks {
    Loading,
    Unavailable,
    /// The conversations whose words have landed.
    Held(Vec<Row>),
}

/// The box's mail for the typed words.
#[derive(Debug, Clone, PartialEq)]
enum Mail {
    /// The words are too short to ask for.
    Off,
    /// The typing has not rested.
    Waiting(String),
    Asking(String),
    Found(Vec<Row>),
    Failed,
}

/// What the palette has read: the places are drawn at once, and the todos and conversations are
/// read once the first frame is out, so opening costs nothing by the size of the stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    Opening,
    Reading,
}

#[derive(Debug, Clone)]
pub(crate) struct Find {
    stage: Stage,
    typed: String,
    /// The chosen row, counted over every row shown.
    at: usize,
    places: Vec<Row>,
    known: Known,
    todos: Vec<Row>,
    talks: Talks,
    mail: Mail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ev {
    Typed(String),
    /// The chosen row moves down (1) or up (-1), round the ends.
    Move(i8),
    /// The chosen row is taken.
    Enter,
    /// The row at this place is taken.
    Chose(usize),
}

/// The rows shown, in the order the chosen one moves over them.
struct Shown<'a> {
    local: Vec<&'a Row>,
    /// Acts that cannot be done now, which the chosen row passes over.
    refused: Vec<&'a Row>,
    mail: Group<'a>,
    talks: Group<'a>,
}

enum Group<'a> {
    Nothing,
    /// Said where its rows would be.
    Note(&'static str),
    Rows(Vec<&'a Row>),
}

impl<'a> Group<'a> {
    fn rows(&self) -> &[&'a Row] {
        match self {
            Group::Rows(r) => r,
            Group::Nothing | Group::Note(_) => &[],
        }
    }
}

impl<'a> Shown<'a> {
    /// The rows that can be taken.
    fn all(&self) -> Vec<&'a Row> {
        let mut all = self.local.clone();
        all.extend_from_slice(self.mail.rows());
        all.extend_from_slice(self.talks.rows());
        all
    }
}

/// One letter matches almost everything, so words under two characters ask no box.
fn asks_box(typed: &str) -> bool {
    typed.trim().chars().count() >= 2
}

impl Find {
    #[must_use]
    pub(crate) fn open() -> Find {
        let places = destination::all()
            .into_iter()
            .map(|d| {
                Row::new(
                    d.label,
                    "go",
                    &format!("go {}", d.label),
                    Then::Go(d.page.into()),
                )
            })
            .collect();
        Find {
            stage: Stage::Opening,
            typed: String::new(),
            at: 0,
            places,
            known: Known::default(),
            todos: Vec::new(),
            talks: Talks::Loading,
            mail: Mail::Off,
        }
    }

    pub(crate) fn stage(&self) -> Stage {
        self.stage
    }

    /// The first frame is out: the readings start.
    pub(crate) fn read(&mut self) {
        self.stage = Stage::Reading;
    }

    /// The fold the tab shows, each todo by the name references give it.
    pub(crate) fn todos(&mut self, fold: Reading<Answer>) {
        self.known.hear_titles(fold);
        self.todos = self
            .known
            .todos()
            .iter()
            .map(|(todo, t)| {
                Row::new(
                    &t.title,
                    todo,
                    &format!("{todo} {}", t.title),
                    Then::Go(Route::Todo { id: todo.clone() }),
                )
            })
            .collect();
    }

    pub(crate) fn talks(&mut self, rows: Reading<ConversationsPayload>) {
        self.talks = match rows {
            Reading::Loading => Talks::Loading,
            Reading::Error { .. } => Talks::Unavailable,
            Reading::Val { v } => Talks::Held(
                v.conversations
                    .iter()
                    // A row whose words have not landed has no title to match.
                    .filter_map(|c| match &c.words {
                        RowWords::Read { title, .. } => Some(Row::new(
                            title,
                            &format!(
                                "{} {}",
                                c.turns,
                                suzatary_base::spelling::plural(c.turns, "turn", "turns")
                            ),
                            title,
                            Then::Go(Route::Conversation {
                                id: c.id.clone(),
                                focus: false,
                                at: None,
                            }),
                        )),
                        RowWords::NotHere { .. } | RowWords::Unread {} => None,
                    })
                    .collect(),
            ),
        };
    }

    /// New words: the first row is chosen, and mail is asked for once the typing has rested.
    pub(crate) fn typed(&mut self, words: String) -> Vec<Effect<Ask>> {
        if words == self.typed {
            return Vec::new();
        }
        self.at = 0;
        let rest = asks_box(&words).then(|| words.clone());
        self.typed = words;
        if let Some(q) = rest {
            self.mail = Mail::Waiting(q.clone());
            vec![Effect::Timer {
                ask: Ask::Rested(q),
                after: DEBOUNCE_MS,
            }]
        } else {
            self.mail = Mail::Off;
            Vec::new()
        }
    }

    /// The typing of `q` rested: its mail is asked for, unless other words came since.
    pub(crate) fn rested(&mut self, q: String) -> Vec<Effect<Ask>> {
        match &self.mail {
            Mail::Waiting(w) if *w == q => {
                let path = Question::Glance { q: &q }.path();
                self.mail = Mail::Asking(q.clone());
                vec![Effect::Get {
                    ask: Ask::Mail(q),
                    path,
                }]
            }
            Mail::Waiting(_) | Mail::Off | Mail::Asking(_) | Mail::Found(_) | Mail::Failed => {
                Vec::new()
            }
        }
    }

    /// The box's answer for `q`, which a newer typing has dropped if it is not the one asked.
    pub(crate) fn found(&mut self, q: &str, answer: Answer) {
        let Mail::Asking(asked) = &self.mail else {
            return;
        };
        if asked != q {
            return;
        }
        self.mail = match answered::<MailSearchPayload>(answer) {
            Ok(p) => {
                let rows: Vec<Row> = p
                    .messages
                    .iter()
                    .map(|m| {
                        Row::new(
                            &m.subject,
                            &m.sender,
                            &format!("{} {}", m.subject, m.sender),
                            Then::Go(Route::Message { id: m.hash.clone() }),
                        )
                    })
                    .collect();
                let ranked = rank(&Needle::of(q), rows.iter().map(|r| &r.search), GLANCE);
                Mail::Found(
                    ranked
                        .into_iter()
                        .filter_map(|i| rows.get(i).cloned())
                        .collect(),
                )
            }
            Err(_) => Mail::Failed,
        };
    }

    /// The chosen row among `n`, which readings that move may have left past the end.
    fn chosen_of(&self, n: usize) -> usize {
        self.at.min(n.saturating_sub(1))
    }

    pub(crate) fn move_by(&mut self, acts: &[Row], by: i8) {
        let n = self.shown(acts).all().len();
        if n > 0 {
            self.at = (self.chosen_of(n) + n).saturating_add_signed(isize::from(by)) % n;
        }
    }

    /// What choosing the row at `at` does.
    #[must_use]
    pub(crate) fn choose(&self, acts: &[Row], at: usize) -> Option<Then> {
        match &self.shown(acts).all().get(at)?.does {
            Does::Takes(then) => Some(then.clone()),
            Does::Not(_) => None,
        }
    }

    /// What Enter chooses.
    #[must_use]
    pub(crate) fn chosen(&self, acts: &[Row]) -> Option<Then> {
        let n = self.shown(acts).all().len();
        self.choose(acts, self.chosen_of(n))
    }

    fn shown<'a>(&'a self, acts: &'a [Row]) -> Shown<'a> {
        let needle = Needle::of(&self.typed);
        let (open, shut): (Vec<&Row>, Vec<&Row>) = acts.iter().partition(|r| r.can());
        let texts: Vec<&Row> = self
            .places
            .iter()
            .chain(open.iter().copied())
            .chain(&self.todos)
            .collect();
        // Nothing typed: every place and every act, then todos while there is room.
        let (most, refused) = if self.typed.trim().is_empty() {
            (MOST.max(self.places.len() + open.len()), Vec::new())
        } else {
            let found = rank(&needle, shut.iter().map(|r| &r.search), shut.len());
            (
                MOST,
                found
                    .into_iter()
                    .filter_map(|i| shut.get(i).copied())
                    .collect(),
            )
        };
        let local = rank(&needle, texts.iter().map(|r| &r.search), most)
            .into_iter()
            .filter_map(|i| texts.get(i).copied())
            .collect();
        if !asks_box(&self.typed) {
            return Shown {
                local,
                refused,
                mail: Group::Nothing,
                talks: Group::Nothing,
            };
        }
        let mail = match &self.mail {
            Mail::Found(rows) if !rows.is_empty() => Group::Rows(rows.iter().collect()),
            Mail::Failed => Group::Note("Mail search unavailable"),
            Mail::Found(_) | Mail::Off | Mail::Waiting(_) | Mail::Asking(_) => Group::Nothing,
        };
        let talks = match &self.talks {
            Talks::Loading => Group::Nothing,
            Talks::Unavailable => Group::Note("Conversations unavailable"),
            Talks::Held(rows) => {
                let found: Vec<&Row> = rank(&needle, rows.iter().map(|r| &r.search), GLANCE)
                    .into_iter()
                    .filter_map(|i| rows.get(i))
                    .collect();
                if found.is_empty() {
                    Group::Nothing
                } else {
                    Group::Rows(found)
                }
            }
        };
        Shown {
            local,
            refused,
            mail,
            talks,
        }
    }

    pub(crate) fn view(&self, acts: &[Row]) -> Node<Ev> {
        let shown = self.shown(acts);
        let chosen = self.chosen_of(shown.all().len());
        let mut at = 0;
        let mut row = |r: &Row| {
            let on = at == chosen;
            at += 1;
            view! { Button {Type => "button", Class => if on { "palrow on" } else { "palrow" }, Role => "option", AriaSelected => if on { "true" } else { "false" }} @click(Ev::Chose(at - 1)) [
                drawn(r),
            ] }
        };
        let mut rows: Vec<Node<Ev>> = shown.local.iter().map(|r| row(r)).collect();
        rows.extend(shown.refused.iter().map(|r| {
            view! { Div "palrow shut" {Role => "option", AriaDisabled => "true"} [drawn(r)] }
        }));
        for (label, group) in [("Mail", &shown.mail), ("Conversations", &shown.talks)] {
            match group {
                Group::Nothing => {}
                Group::Note(words) => {
                    rows.push(told("palgroup", label));
                    rows.push(told("", *words));
                }
                Group::Rows(found) => {
                    rows.push(told("palgroup", label));
                    rows.extend(found.iter().map(|r| row(r)));
                }
            }
        }
        if rows.is_empty() {
            rows.push(told("", "Nothing matches."));
        }
        let field = el(Tag::Input)
            .set(Type, "text")
            .set(Class, "draftfield palettefield")
            .set(Placeholder, "Go to a page, or find a todo")
            .set(AriaLabel, "command palette")
            .set(Autocomplete, "off")
            .set(Spellcheck, "false")
            .set(Data("field"), FIELD)
            .set(Value, &self.typed)
            .input((), |(), words| Ev::Typed(words))
            .keydown((), pressed)
            .node();
        view! { Div "palette" [
            field,
            view! { Div "palettelist" {Role => "listbox", AriaLabel => "results"} [rows] },
            told("", "↑ ↓ to move, Enter to go, Escape to close."),
        ] }
    }
}

/// A row's words and what stands after them.
fn drawn(r: &Row) -> Vec<Node<Ev>> {
    let hint = match &r.hint {
        Hint::Words(words) => vec![viewtree::node::text(words.as_str())],
        Hint::Keys(keys) => keys.iter().flatten().map(|&key| key.keycap()).collect(),
    };
    vec![
        view! { Span "pallabel" [r.label.as_str()] },
        view! { Span "palhint" [hint] },
    ]
}

/// The field's own keys; every other key is the field's.
fn pressed((): (), k: Key) -> Option<Ev> {
    let Key { name, .. } = k;
    match name.as_str() {
        "ArrowDown" => Some(Ev::Move(1)),
        "ArrowUp" => Some(Ev::Move(-1)),
        "Enter" => Some(Ev::Enter),
        _ => None,
    }
}
