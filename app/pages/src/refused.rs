//! A line of the person's the box refused for good, kept on the device until they act on it: a
//! question placed into an empty composer, and shown with Try again in its conversation; anything else is shown
//! with Copy and Dismiss. Placing the same words twice is one write, and acting is a join of names, so any number of
//! tabs may do either.

use std::collections::BTreeSet;

use components::{Go, button};
use suzatary_topics::wire::topics::{Doing, GivenBack, Ruling, Waiting};
use viewtree::{Node, view};

use crate::chrome::para;
use crate::composer;

pub(crate) enum Row<'a> {
    Words {
        line: &'a str,
        why: &'a str,
        words: &'a GivenBack,
    },
    Act {
        own: &'a str,
        act: Doing,
        why: &'a str,
    },
}

/// An erasure refused on several turns is one row.
pub(crate) fn rows(waiting: &[Waiting]) -> Vec<Row<'_>> {
    let mut seen: Vec<&str> = Vec::new();
    waiting
        .iter()
        .filter_map(|w| match &w.ruling {
            Ruling::Refused { why, words } => Some(Row::Words {
                line: w.line.as_str(),
                why: why.as_str(),
                words,
            }),
            Ruling::Declined { why, act, own } if !seen.contains(&own.as_str()) => {
                seen.push(own.as_str());
                Some(Row::Act {
                    own: own.as_str(),
                    act: *act,
                    why: why.as_str(),
                })
            }
            Ruling::Declined { .. } | Ruling::Unsent | Ruling::Trust | Ruling::Later { .. } => None,
        })
        .collect()
}

/// The turn and own line of each refused `act`.
pub(crate) fn declined(waiting: &[Waiting], act: Doing) -> Vec<(&str, &str)> {
    waiting
        .iter()
        .filter_map(|w| match &w.ruling {
            Ruling::Declined { act: done, own, .. } if *done == act => {
                Some((w.line.as_str(), own.as_str()))
            }
            Ruling::Declined { .. }
            | Ruling::Refused { .. }
            | Ruling::Unsent
            | Ruling::Trust
            | Ruling::Later { .. } => None,
        })
        .collect()
}

fn declined_words(act: Doing, why: &str) -> String {
    let (what, kept) = match act {
        Doing::Stop => ("Stop", ""),
        Doing::Regenerate => ("Regenerate", ""),
        Doing::Erase => ("Erase", ": it still holds the words"),
    };
    format!("The box did not take your {what}: {why}. Nothing changed at the box{kept}.")
}

/// The first refusal that is a question, its line and its words as the composer holds what was
/// sent: what a composer that takes words back places. A title is never placed: no place the
/// device keeps edits one, so it stays here until the person acts.
pub(crate) fn question(
    waiting: &[Waiting],
    skip: &BTreeSet<String>,
) -> Option<(String, composer::Sent)> {
    rows(waiting).into_iter().find_map(|row| match row {
        Row::Words { line, words, .. } if !skip.contains(line) => {
            Some((line.to_owned(), sent(words)?))
        }
        Row::Words { .. } | Row::Act { .. } => None,
    })
}

/// The line, why and words of a refused question.
pub(crate) fn asked(w: &Waiting) -> Option<(&str, &str, composer::Sent)> {
    match &w.ruling {
        Ruling::Refused { why, words } => Some((&w.line, why, sent(words)?)),
        Ruling::Declined { .. } | Ruling::Unsent | Ruling::Trust | Ruling::Later { .. } => None,
    }
}

/// A question taken back, as the composer holds what was sent.
fn sent(words: &GivenBack) -> Option<composer::Sent> {
    match words {
        GivenBack::Question {
            text,
            references,
            files,
            attachments,
        } => Some(composer::Sent {
            text: text.clone(),
            references: references.clone(),
            files: files.clone(),
            attachments: attachments.iter().map(|a| a.0.clone()).collect(),
            mode: composer::Mode::Asking,
        }),
        GivenBack::Edit {
            question,
            text,
            references,
            files,
            attachments,
        } => Some(composer::Sent {
            text: text.clone(),
            references: references.clone(),
            files: files.clone(),
            attachments: attachments.iter().map(|a| a.0.clone()).collect(),
            mode: composer::Mode::Editing {
                question: question.clone(),
            },
        }),
        GivenBack::Title { .. } => None,
    }
}

/// The words as they are copied.
fn quoted(words: &GivenBack) -> &str {
    match words {
        GivenBack::Question { text, .. } | GivenBack::Edit { text, .. } => text,
        GivenBack::Title { title } => title,
    }
}

/// Each refusal the person has not acted on, with its words to copy or let go.
pub(crate) fn view<M: Clone + 'static>(
    waiting: &[Waiting],
    copy: impl Fn(String) -> M,
    dismiss: impl Fn(String) -> M,
) -> Node<M> {
    view! { Div "ownrefused" [rows(waiting).into_iter().map(|row| match row {
        Row::Words { line, why, words } => view! { Div "ownrefusal" [
            para("problem", format!("The box refused what you wrote: {why}")),
            view! { P "ownwords" [quoted(words)] },
            button("Copy", Go::Act(copy(quoted(words).to_owned()))),
            button("Dismiss", Go::Act(dismiss(line.to_owned()))),
        ] },
        Row::Act { own, act, why } => view! { Div "ownrefusal" [
            para("problem", declined_words(act, why)),
            button("Dismiss", Go::Act(dismiss(own.to_owned()))),
        ] },
    }).collect::<Vec<_>>()] }
}
