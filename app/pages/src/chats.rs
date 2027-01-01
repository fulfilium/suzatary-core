//! The secretary's conversations as a list, and the search over what was said, which replaces
//! the list (or the stream) while words are typed.

use chrono::NaiveDate;
use components::{Answered, Chosen, Go, Title, button, choice, item, rows};
use suzatary_conversations::secretary::search::{Hit, Side};
use suzatary_conversations::secretary::store::{AnswerState, Kind};
use suzatary_topics::wire::topics::{ConversationRow, Counted, RowWords, SearchPayload};
use viewtree::Attr::Role;
use viewtree::gap::Mark;
use viewtree::kit::Reading;
use viewtree::{Node, view};

use crate::chrome::{self, link, para, state};
use crate::places::Place;
use crate::runtime::{Effect, Listens, Local, Reach};
use crate::settings::Section;
use crate::zone::{Offset, recent};
use prosopon::{read, watch};

pub(crate) const DEBOUNCE_MS: u32 = 250;

const PAGE: usize = 30;

/// A topic opened with no name is named by the box after its first answer.
#[must_use]
pub(crate) fn named(title: &str) -> &str {
    if title.is_empty() { "New topic" } else { title }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Search {
    Off,
    /// The words trimmed, numbered by the typing that made them.
    On {
        q: String,
        n: u32,
        found: Found,
    },
}

/// Whether the search is asked yet: the typing must rest first, and a search not asked listens to
/// nothing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Found {
    Resting,
    Asked(Reading<SearchPayload>),
}

impl Found {
    /// What the page shows of it: a search not asked yet is a search not read yet.
    pub(crate) fn reading(&self) -> &Reading<SearchPayload> {
        match self {
            Found::Resting => &Reading::Loading,
            Found::Asked(r) => r,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asking {
    /// The rest after the typing numbered here.
    Rested(u32),
}

viewtree::kinded!(Asking: Rested);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Searching {
    typed: String,
    typings: u32,
    pub(crate) search: Search,
}

impl Default for Searching {
    fn default() -> Self {
        Searching {
            typed: String::new(),
            typings: 0,
            search: Search::Off,
        }
    }
}

impl Searching {
    /// The search goes off with no words, and is asked once the typing rests.
    pub(crate) fn typed<A>(
        &mut self,
        words: String,
        rested: impl Fn(Asking) -> A,
    ) -> Vec<Effect<A>> {
        let q = words.trim().to_owned();
        self.typed = words;
        self.typings += 1;
        match &self.search {
            _ if q.is_empty() => {
                self.search = Search::Off;
                Vec::new()
            }
            Search::On { q: was, .. } if *was == q => Vec::new(),
            Search::On { .. } | Search::Off => {
                self.search = Search::On {
                    q,
                    n: self.typings,
                    found: Found::Resting,
                };
                vec![Effect::Timer {
                    ask: rested(Asking::Rested(self.typings)),
                    after: DEBOUNCE_MS,
                }]
            }
        }
    }

    /// Asked unless another typing came since.
    pub(crate) fn rested(&mut self, n: u32) {
        if let Search::On {
            n: m,
            found: found @ Found::Resting,
            ..
        } = &mut self.search
            && *m == n
        {
            *found = Found::Asked(Reading::Loading);
        }
    }

    /// What the search is read from, while it is asked.
    pub(crate) fn listening<H, A, S>(&self, found: H) -> Option<Listens<H, A, S>> {
        match &self.search {
            Search::On {
                q,
                found: Found::Asked(_),
                ..
            } => Some(watch(found, Local::Search { q: q.clone() })),
            Search::On {
                found: Found::Resting,
                ..
            }
            | Search::Off => None,
        }
    }

    pub(crate) fn found(&mut self, r: Reading<viewtree::Answer>) {
        if let Search::On {
            found: Found::Asked(was),
            ..
        } = &mut self.search
        {
            *was = read::<SearchPayload>(r);
        }
    }

    /// A page waits on this before it has anything to show.
    #[must_use]
    pub(crate) fn waits(&self) -> bool {
        matches!(
            &self.search,
            Search::On { found, .. } if matches!(found.reading(), Reading::Loading)
        )
    }
}

pub(crate) fn head<M: Clone + 'static>(
    s: &Searching,
    reach: &Reach,
    typed: fn(String) -> M,
) -> Node<M> {
    let writes = match reach {
        Reach::Writes | Reach::Waits => None,
        Reach::Reads { .. } => Some(readonly(reach)),
    };
    view! { Div "chathead" [
        crate::form::field(
            &components::Field::new("chatsearch", "Search conversations", crate::form::SEARCH, &s.typed).prompt("Search"),
            &s.typed,
            typed,
        ),
        view! { Div "chatwrites" [writes] },
    ] }
}

/// Drawn for a login that may not write, where a box to write in would be.
#[must_use]
pub(crate) fn readonly<M>(reach: &Reach) -> Node<M> {
    match reach {
        Reach::Reads { said, settings, .. } => view! { P "readonly" {Role => "status"} [
            said.as_str(),
            settings.then(|| vec![viewtree::node::text(" "), link("", Place::Settings(Section::Top), "Open Settings")]),
        ] },
        Reach::Writes | Reach::Waits => viewtree::node::text(""),
    }
}

/// What a search read, where it may not have read every conversation: the device holds the
/// rest's words in part or not at all and asks for them, or is still hearing which there are.
fn covered<M: Clone + 'static>(p: &SearchPayload) -> Option<Node<M>> {
    let said = match p.counted {
        Counted::SoFar => format!(
            "Searched {} of the {} conversations this device knows of so far; more are on their way.",
            p.searched, p.of
        ),
        Counted::Every if p.searched < p.of => format!(
            "Searched {} of {} conversations on this device; the rest are on their way.",
            p.searched, p.of
        ),
        Counted::Every => return None,
    };
    Some(state("chatsaid", said))
}

#[must_use]
pub(crate) fn hits<M: Clone + 'static>(
    q: &str,
    found: &Reading<SearchPayload>,
    offsets: &[Offset],
    today: NaiveDate,
) -> Node<M> {
    match found {
        Reading::Loading => components::waiting(chrome::LOADING),
        Reading::Error { e } => para("problem chatsaid", format!("The search did not run: {e}")),
        Reading::Val { v } if v.hits.is_empty() => match covered(v) {
            Some(said) => view! { Div "chathits" [said] },
            None => chrome::empty(&format!("Nothing said matches “{q}”.")),
        },
        Reading::Val { v } => {
            view! { Div "chathits" [covered(v), rows(found_rows(&v.hits, offsets, today))] }
        }
    }
}

fn found_rows<M: Clone + 'static>(
    hits: &[Hit],
    offsets: &[Offset],
    today: NaiveDate,
) -> Vec<(String, Node<M>)> {
    hits.iter()
        .map(|h| {
            let who = match h.side {
                Side::Person => "You",
                Side::Answer => "Secretary",
            };
            let place = Place::Conversation {
                id: h.conversation.as_str(),
                focus: false,
                at: u32::try_from(h.turn).ok(),
            };
            let title = Title::new(named(&h.title))
                .when(recent(offsets, &h.at, today))
                .facts([format!("{who}: {}", h.excerpt)]);
            let row = item(title).opens(Go::Link(place.href()));
            (
                format!("{}/{}", h.conversation, h.turn),
                row.draw(Mark::Quiet),
            )
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Filter {
    Topics,
    Reviews,
}

#[derive(Debug, Clone)]
pub(crate) struct List {
    pub(crate) rows: Reading<Vec<ConversationRow>>,
    pub(crate) filter: Filter,
    pub(crate) shown: usize,
}

impl Default for List {
    fn default() -> Self {
        List {
            rows: Reading::Loading,
            filter: Filter::Topics,
            shown: PAGE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ev {
    Filtered(Filter),
    More,
}

impl List {
    pub(crate) fn update(&mut self, ev: Ev) {
        match ev {
            Ev::Filtered(f) if f != self.filter => {
                self.filter = f;
                self.shown = PAGE;
            }
            Ev::Filtered(_) => {}
            Ev::More => self.shown += PAGE,
        }
    }
}

/// Listing opens nothing, so the default is pinned before it exists; following it opens it.
fn unopened() -> ConversationRow {
    ConversationRow {
        id: "default".to_owned(),
        kind: Kind::Default,
        opened: String::new(),
        turns: 0,
        last_at: String::new(),
        answer: AnswerState::Settled,
        words: RowWords::Read {
            title: "Secretary".to_owned(),
            last: String::new(),
            standing: 0,
            unplaced: Vec::new(),
        },
    }
}

/// A row stands where the skeleton puts it, whatever of its words the device holds: they fill
/// its title and its facts in place as they land.
fn row<M: Clone + 'static>(
    r: &ConversationRow,
    current: Option<&str>,
    offsets: &[Offset],
    today: NaiveDate,
) -> (String, Node<M>) {
    let (title, facts) = match &r.words {
        RowWords::Read {
            title,
            last,
            standing,
            unplaced,
        } => {
            let mut facts = told_of(*standing, unplaced.len());
            facts.extend((!last.is_empty()).then(|| last.clone()));
            (named(title), facts)
        }
        RowWords::NotHere { lines } => (
            "Not on this device yet",
            vec![
                turns(r.turns),
                format!(
                    "{lines} {} to come",
                    suzatary_base::spelling::plural(*lines, "line", "lines")
                ),
            ],
        ),
        RowWords::Unread {} => ("Its words do not read on this device", vec![turns(r.turns)]),
    };
    let row = item(
        Title::new(title)
            .when(recent(offsets, &r.last_at, today))
            .facts(facts),
    );
    let go = Go::Link(Place::conversation(&r.id).href());
    let row = if current == Some(r.id.as_str()) {
        row.current(go)
    } else {
        row.opens(go)
    };
    (r.id.clone(), row.draw(Mark::Quiet))
}

fn turns(n: u32) -> String {
    format!(
        "{n} {}",
        suzatary_base::spelling::plural(n, "turn", "turns")
    )
}

/// What of a conversation waits on the person, in words.
fn told_of(standing: usize, unplaced: usize) -> Vec<String> {
    let waiting = (standing > 0).then(|| format!("{standing} waiting on you"));
    let lost = (unplaced > 0).then(|| {
        format!(
            "{unplaced} proposal{} with no card on this device",
            suzatary_base::spelling::plural(unplaced, "", "s")
        )
    });
    waiting.into_iter().chain(lost).collect()
}

/// Those of `kind`, the latest said in first: the payload itself is ordered by when each was opened.
pub(crate) fn latest(all: &[ConversationRow], kind: Kind) -> Vec<&ConversationRow> {
    let mut rows: Vec<_> = all.iter().filter(|r| r.kind == kind).collect();
    // Instants and ids are ASCII, so their bytes order them.
    rows.sort_by(|a, b| b.last_at.cmp(&a.last_at).then_with(|| a.id.cmp(&b.id)));
    rows
}

pub(crate) fn view<M: Clone + 'static>(
    l: &List,
    current: Option<&str>,
    offsets: &[Offset],
    today: NaiveDate,
    ev: fn(Ev) -> M,
) -> Node<M> {
    let all = match &l.rows {
        Reading::Loading => return components::waiting(chrome::LOADING),
        Reading::Error { e } => {
            return para(
                "problem chatsaid",
                format!("The conversations did not load: {e}"),
            );
        }
        Reading::Val { v } => v,
    };
    let pinned: Vec<ConversationRow> = {
        let d: Vec<ConversationRow> = all
            .iter()
            .filter(|r| r.kind == Kind::Default)
            .cloned()
            .collect();
        if d.is_empty() { vec![unopened()] } else { d }
    };
    let want = match l.filter {
        Filter::Topics => Kind::Topic,
        Filter::Reviews => Kind::Review,
    };
    let listed = latest(&all, want);
    let reviews = all.iter().filter(|r| r.kind == Kind::Review).count();
    let filters = choice(
        "Which conversations",
        &Chosen::Required(l.filter),
        [
            (Filter::Topics, "Topics".into()),
            (Filter::Reviews, format!("Reviews · {reviews}").into()),
        ],
        move |f| Go::Act(ev(Ev::Filtered(*f))),
    );
    let older = listed.len().saturating_sub(l.shown);
    view! { Div "chatsections" [
        rows(pinned.iter().map(|r| row(r, current, offsets, today))),
        filters,
        components::rows(listed.iter().take(l.shown).map(|r| row(r, current, offsets, today))).answered(
            Answered::In,
            match l.filter {
                Filter::Topics => "No topics yet.",
                Filter::Reviews => "No reviews yet.",
            },
        ),
        (older > 0).then(|| button(format!("Show older · {older}"), Go::Act(ev(Ev::More)))),
    ] }
}
