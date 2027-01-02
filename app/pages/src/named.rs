use components::Leads;
use std::collections::BTreeMap;

use suzatary_base::reference::Reference;
use suzatary_todo::wire::todo::EntryState;
use suzatary_topics::wire::topics::ProposalRow;
use viewtree::Node;
use viewtree::kit::Reading;

use crate::held::Folded;
use crate::places::linked;
use crate::runtime::{AppEffect, Effect, Listens, Local, Nameable, Register};
use crate::todoparts::headline;
use prosopon::{read, watch};
use viewtree::Answer;

/// A todo as the tab's fold holds it, by todo id: its headline and its state.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Titled {
    pub(crate) title: String,
    pub(crate) state: EntryState,
}

/// The todos the tab's fold holds, titled as the list titles them.
pub(crate) type Titles = BTreeMap<String, Titled>;

/// The words of the messages and cards the tab has heard, by the reference's text (`mail:<hash>`,
/// `thread:<id>`, `proposal:<conversation>/<n>`). The mail pages keep a subject in the tab's own
/// register as they read; the box says the rest.
pub(crate) type Subjects = BTreeMap<String, String>;

/// What a page holds that can name a reference: the host's todos, the mail subjects the tab has
/// read and the cards on the page.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Names<'a> {
    todos: &'a Titles,
    subjects: &'a Subjects,
    /// One conversation's cards, as its page holds them.
    cards: Option<(&'a str, &'a [ProposalRow])>,
}

static NOTHING_S: Subjects = Subjects::new();

impl<'a> Names<'a> {
    #[must_use]
    pub(crate) const fn of(todos: &'a Titles, cards: Option<(&'a str, &'a [ProposalRow])>) -> Self {
        Names {
            todos,
            subjects: &NOTHING_S,
            cards,
        }
    }
}

/// `refs`, each reference once and in order.
#[must_use]
pub(crate) fn once(refs: impl Iterator<Item = Reference>) -> Vec<Reference> {
    let mut refs: Vec<Reference> = refs.collect();
    refs.sort();
    refs.dedup();
    refs
}

/// The key of the tab register that keeps the subject of a mail or a thread.
#[must_use]
pub(crate) fn subject_key(r: &Reference) -> String {
    format!("subject/{r}")
}

/// A mail subject a page has read, kept for every page that names the message.
#[must_use]
pub(crate) fn keep_subject<A>(r: &Reference, subject: &str) -> Effect<A> {
    Effect::Other(AppEffect::SetRegister {
        register: Register::Ui {
            key: subject_key(r),
        },
        value: serde_json::Value::String(subject.to_owned()),
    })
}

/// What a page has heard of names. Which of it a page asks for follows from the references its
/// model draws (`listening`), so a page that names nothing opens no reading.
#[derive(Debug, Clone, Default, Hash)]
pub(crate) struct Known {
    titles: Titles,
    subjects: Subjects,
}

impl Known {
    #[must_use]
    pub(crate) fn names<'a>(&'a self, cards: Option<(&'a str, &'a [ProposalRow])>) -> Names<'a> {
        Names {
            todos: &self.titles,
            subjects: &self.subjects,
            cards,
        }
    }

    /// Only what `refs` read as, so a round that draws them is drawn again when one of them moves.
    #[must_use]
    pub(crate) fn within(&self, refs: &[Reference]) -> Known {
        let mut kept = Known::default();
        for r in refs {
            match r {
                Reference::Todo(todo) => {
                    if let Some(t) = self.titles.get(todo.id.as_str()) {
                        kept.titles.insert(todo.id.as_str().to_owned(), t.clone());
                    }
                }
                Reference::Mail { .. } | Reference::Thread { .. } | Reference::Proposal(_) => {
                    if let Some(s) = self.subjects.get(&r.to_string()) {
                        kept.subjects.insert(r.to_string(), s.clone());
                    }
                }
                Reference::Global(_)
                | Reference::Briefing { .. }
                | Reference::Batch { .. }
                | Reference::Target(_) => {}
            }
        }
        kept
    }

    /// Every todo the fold holds, by id.
    pub(crate) fn todos(&self) -> &Titles {
        &self.titles
    }

    /// The fold the tab shows (`Local::Fold`), each todo by its headline.
    pub(crate) fn hear_titles(&mut self, reading: Reading<Answer>) {
        if let Reading::Val { v } = read::<Option<Folded>>(reading) {
            self.hear_fold(v.as_ref());
        }
    }

    pub(crate) fn hear_fold(&mut self, fold: Option<&Folded>) {
        self.titles = fold.map_or_else(Titles::new, |f| {
            f.entries
                .iter()
                .map(|e| {
                    let titled = Titled {
                        title: headline(e),
                        state: e.state,
                    };
                    (e.todo.clone(), titled)
                })
                .collect()
        });
    }

    /// `of` is the reference's text, as `Hold::Subject` holds it.
    pub(crate) fn hear_subject(&mut self, of: &str, reading: Reading<Answer>) {
        if let Reading::Val { v } = read::<Option<String>>(reading) {
            match v {
                Some(subject) => self.subjects.insert(of.to_owned(), subject),
                None => self.subjects.remove(of),
            };
        }
    }

    /// The titles when `refs` holds a todo, and the words of each message and card.
    pub(crate) fn listening<H, A, S>(
        refs: &[Reference],
        titles: H,
        subject: impl Fn(String) -> H,
    ) -> Vec<Listens<H, A, S>> {
        let todos = refs
            .iter()
            .any(|r| matches!(r, Reference::Todo(_)))
            .then(|| watch(titles, Local::Fold));
        let words = refs.iter().filter_map(|r| {
            Nameable::of(r).map(|what| {
                watch(
                    subject(r.to_string()),
                    Local::Named {
                        key: subject_key(r),
                        what,
                    },
                )
            })
        });
        todos.into_iter().chain(words).collect()
    }
}

impl Nameable {
    /// What the box is asked for the words of `r`; a kind with no words of its own asks nothing.
    #[must_use]
    pub(crate) fn of(r: &Reference) -> Option<Nameable> {
        match r {
            Reference::Mail { hash } => Some(Nameable::Mail {
                hash: hash.as_str().to_owned(),
            }),
            Reference::Thread { id } => Some(Nameable::Thread {
                id: id.as_str().to_owned(),
            }),
            Reference::Proposal(p) => Some(Nameable::Card {
                conversation: p.conversation.as_str().to_owned(),
                index: p.index,
            }),
            Reference::Todo(_)
            | Reference::Global(_)
            | Reference::Briefing { .. }
            | Reference::Batch { .. }
            | Reference::Target(_) => None,
        }
    }
}

/// How a todo stands, where the reading says it is not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    Open,
    Done,
    Cancelled,
}

/// What a reference reads as on this page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Named<'a> {
    Titled { words: &'a str, standing: Standing },
    NotHeld { text: String },
}

impl<'a> Named<'a> {
    #[must_use]
    pub(crate) fn of(r: &Reference, held: Names<'a>) -> Named<'a> {
        let titled = |words, standing| Named::Titled { words, standing };
        let found = match r {
            Reference::Todo(todo) => held.todos.get(todo.id.as_str()).map(|t| {
                titled(
                    t.title.as_str(),
                    match t.state {
                        EntryState::Open => Standing::Open,
                        EntryState::Completed => Standing::Done,
                        EntryState::Cancelled => Standing::Cancelled,
                    },
                )
            }),
            Reference::Proposal(p) => held
                .cards
                .and_then(|(conversation, rows)| {
                    (conversation == p.conversation.as_str())
                        .then(|| rows.iter().find(|row| row.index == p.index))
                        .flatten()
                        .map(|row| row.card.title.as_str())
                })
                .or_else(|| held.subjects.get(&r.to_string()).map(String::as_str))
                .map(|words| titled(words, Standing::Open)),
            Reference::Mail { .. } | Reference::Thread { .. } => held
                .subjects
                .get(&r.to_string())
                .map(|subject| titled(subject.as_str(), Standing::Open)),
            Reference::Global(_)
            | Reference::Briefing { .. }
            | Reference::Batch { .. }
            | Reference::Target(_) => None,
        };
        found.unwrap_or_else(|| Named::NotHeld {
            text: match r {
                // The number of a card and the hash of a message say nothing to a person.
                Reference::Proposal(_) => "Proposal".to_owned(),
                Reference::Mail { .. } => "A message".to_owned(),
                Reference::Thread { .. } => "A mail thread".to_owned(),
                Reference::Briefing { date } => {
                    format!("Briefing of {}", suzatary_base::offsets::day_words(*date))
                }
                Reference::Todo(_)
                | Reference::Global(_)
                | Reference::Batch { .. }
                | Reference::Target(_) => r.to_string(),
            },
        })
    }
}

impl Named<'_> {
    /// The words a reference reads as, and what follows them where the todo is not open.
    fn parts(&self) -> (&str, Option<&'static str>) {
        match self {
            Named::Titled { words, standing } => (
                words,
                match standing {
                    Standing::Open => None,
                    Standing::Done => Some(", done"),
                    Standing::Cancelled => Some(", cancelled"),
                },
            ),
            Named::NotHeld { text } => (text, None),
        }
    }
}

#[must_use]
pub(crate) fn words(r: &Reference, held: Names<'_>) -> String {
    Named::of(r, held).parts().0.to_owned()
}

/// `r` as the run a part draws: a link to its place where it has one, reading as what `held`
/// names it.
#[must_use]
pub(crate) fn run(r: &Reference, held: Names<'_>) -> crate::part::ReferenceRun {
    let named = Named::of(r, held);
    let (words, state) = named.parts();
    crate::part::ReferenceRun {
        class: format!("reflink ref-{}", r.scheme()),
        href: linked(r),
        words: words.to_owned(),
        state: state.map(str::to_owned),
    }
}

/// `r` on a line of its own: what it names, and the page a press opens. The words are text, never
/// markup, and never decide where the link goes.
#[must_use]
pub(crate) fn mention<M: 'static>(r: &Reference, held: Names<'_>) -> Node<M> {
    let named = Named::of(r, held);
    let (words, state) = named.parts();
    let behind = match r {
        Reference::Todo(_) => "Todo",
        Reference::Global(_) => "Todo of a store that is not held here",
        Reference::Mail { .. } => "Message",
        Reference::Thread { .. } => "Mail thread",
        Reference::Briefing { .. } => "Briefing",
        Reference::Proposal(_) => "The talk about this card",
        Reference::Batch { .. } => "Inbox",
        Reference::Target(_) => "Conversation",
    };
    components::mention(
        words,
        linked(r).map_or(Leads::Nowhere, Leads::To),
        format!("{behind}{}", state.unwrap_or_default()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles() -> Titles {
        let mut t = Titles::new();
        t.insert(
            "x".to_owned(),
            Titled {
                title: "<b>todo:life/y</b>".to_owned(),
                state: EntryState::Completed,
            },
        );
        t
    }

    /// A title is words: it holds no markup, and where the link goes is the reference's.
    #[test]
    fn a_title_never_moves_the_link() {
        let r: Reference = "todo:life/x".parse().expect("a reference");
        let t = titles();
        let drawn = format!("{:?}", mention::<()>(&r, Names::of(&t, None)));
        assert!(drawn.contains("#/todo/x"), "{drawn}");
        assert!(drawn.contains("<b>todo:life/y</b>"), "{drawn}");
        assert!(!drawn.contains("#/todo/y"), "{drawn}");
        let words = drawn.find("<b>todo:life/y</b>").expect("the title");
        assert!(
            drawn[words..].contains(", done"),
            "the standing is under the title: {drawn}"
        );
    }

    /// A message reads as the subject the tab kept for it, and a label is words only: a subject
    /// that spells another reference neither moves the link nor becomes one.
    #[test]
    fn a_mail_reads_as_its_subject_and_a_label_is_words() {
        let r: Reference = "mail:0a1b2c3d".parse().expect("a reference");
        let mut known = Known::default();
        known.hear_subject(
            "mail:0a1b2c3d",
            Reading::Val {
                v: Answer::Done {
                    body: viewtree::Text::printed(&"<i>todo:life/y</i>"),
                },
            },
        );
        let ffffff: Reference = "mail:ffffff".parse().expect("a reference");
        assert_eq!(
            run(&r, known.names(None)),
            crate::part::ReferenceRun {
                class: "reflink ref-mail".to_owned(),
                href: crate::places::linked(&r),
                words: "<i>todo:life/y</i>".to_owned(),
                state: None,
            }
        );
        assert_eq!(run(&ffffff, known.names(None)).words, "A message");
        let drawn = format!("{:?}", mention::<()>(&r, known.names(None)));
        assert!(drawn.contains("/mail/0a1b2c3d"), "{drawn}");
    }

    /// A card of a conversation the page does not hold is asked of the box and reads as the title
    /// the box says, on a page that holds no cards.
    #[test]
    fn a_card_of_another_conversation_reads_as_the_title_the_box_says() {
        let r: Reference = "proposal:c/2".parse().expect("a reference");
        let asked = Known::listening::<String, (), ()>(
            std::slice::from_ref(&r),
            "titles".to_owned(),
            |of| of,
        );
        assert_eq!(asked.len(), 1);
        let mut known = Known::default();
        assert_eq!(run(&r, known.names(None)).words, "Proposal");
        known.hear_subject(
            "proposal:c/2",
            Reading::Val {
                v: Answer::Done {
                    body: viewtree::Text::printed(&"Reply to Ada"),
                },
            },
        );
        assert_eq!(run(&r, known.names(None)).words, "Reply to Ada");
    }
}
