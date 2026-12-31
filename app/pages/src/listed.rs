//! A page's rows as the library's list, kept in the order the page has them.

use components::{Answered, Empty, Go, Title, item, link, list};
use viewtree::Node;
use viewtree::gap::Mark;
use viewtree::optic::{All, Entries};

/// Rows under names of their own, in the order given. The library's rows are a map's entries, and a
/// map would order these by name.
struct InOrder<T>(Vec<(String, T)>);

impl<T: 'static> Entries for InOrder<T> {
    type Key = (usize, String);
    type Item = T;

    fn keys(&self) -> Vec<(usize, String)> {
        self.0
            .iter()
            .enumerate()
            .map(|(at, (name, _))| (at, name.clone()))
            .collect()
    }

    fn get(&self, (at, _): &(usize, String)) -> Option<&T> {
        self.0.get(*at).map(|(_, row)| row)
    }
}

/// One row: a title over its facts, what a tap on it opens, and its button.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Line<A> {
    pub(crate) title: String,
    pub(crate) facts: Vec<Fact>,
    pub(crate) opens: Option<String>,
    pub(crate) press: Press<A>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Fact {
    Words(String),
    Link { words: String, href: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Press<A> {
    Without,
    Sends {
        label: &'static str,
        act: A,
    },
    /// Asked and not yet answered: the button's room stays.
    Spent {
        label: &'static str,
    },
    /// The box refused the act: its words stand where the facts stood, so the row keeps its
    /// height, and the button asks again.
    Refused {
        label: &'static str,
        act: A,
        words: String,
    },
}

fn draw<A: Clone + 'static>(
    _: &(usize, String),
    line: &Line<A>,
    mark: Mark<'_>,
    (): &(),
) -> Node<A> {
    let facts = line.facts.iter().map(|f| match f {
        Fact::Words(words) => words.as_str().into(),
        Fact::Link { words, href } => link(words.as_str(), href.as_str()),
    });
    let row = item(Title::new(line.title.as_str()).facts(facts.collect::<Vec<_>>()));
    let row = match &line.opens {
        Some(href) => row.opens(Go::Link(href.clone())),
        None => row,
    };
    match &line.press {
        Press::Without => row.draw(mark),
        Press::Sends { label, act } => row.press(*label, act.clone()).draw(mark),
        Press::Spent { label } => row.spent(*label).draw(mark),
        Press::Refused { label, act, words } => {
            row.press(*label, act.clone()).draw(Mark::Refused { words })
        }
    }
}

/// The rows as a list of `class`, or `empty` where there are none.
pub(crate) fn listed<A, M>(
    class: &'static str,
    rows: Vec<(String, Line<A>)>,
    empty: impl Into<Empty<M>>,
    lift: fn(&(usize, String), A) -> M,
) -> Node<M>
where
    A: Clone + std::hash::Hash + 'static,
    M: Clone + 'static,
{
    list(
        &All::<InOrder<Line<A>>>::new(),
        &InOrder(rows),
        Answered::In,
        0,
        class,
        empty,
        &(),
        draw,
        |(_, name)| name.clone(),
        lift,
    )
}
