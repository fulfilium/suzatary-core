//! A conversation as the library's talk.

use components::{Answered, Bubble, By, Message, Tap, talk};
use viewtree::Node;
use viewtree::gap::Mark;
use viewtree::optic::Optic;

use crate::conversation::Msg;

/// Which message it is. A round is a question and what answered it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Key {
    Asked(String),
    Answered(String),
    /// An answer to a question no round holds yet.
    Landing,
    /// A question sent from this page that the window does not hold yet.
    Sent,
    /// A question the box refused, by its line.
    Refused(String),
}

impl Key {
    pub(crate) fn name(&self) -> String {
        match self {
            Key::Asked(round) => format!("asked/{round}"),
            Key::Answered(round) => format!("answered/{round}"),
            Key::Landing => "landing".to_owned(),
            Key::Sent => "sent".to_owned(),
            Key::Refused(line) => format!("refused/{line}"),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Item {
    pub(crate) key: Key,
    pub(crate) message: Message<Bubble<Msg>>,
    /// Why the box refused it.
    pub(crate) refused: Option<String>,
}

struct Listed;

impl Optic<Vec<Item>> for Listed {
    type Key = Key;
    type Focus = Item;
    fn keys(&self, items: &Vec<Item>) -> Vec<Key> {
        items.iter().map(|i| i.key.clone()).collect()
    }
    fn at<'a>(&self, items: &'a Vec<Item>, key: &Key) -> Option<&'a Item> {
        items.iter().find(|i| i.key == *key)
    }
    fn mark<'a>(&self, items: &'a Vec<Item>, key: &Key, _now: u64) -> Mark<'a> {
        match self.at(items, key).and_then(|i| i.refused.as_deref()) {
            Some(words) => Mark::Refused { words },
            None => Mark::Quiet,
        }
    }
}

pub(crate) fn view(items: &Vec<Item>) -> Node<Msg> {
    talk(
        &Listed,
        items,
        Answered::In,
        0,
        "Nothing said yet.",
        &(),
        |_, item: &Item, ()| item.message.clone(),
        Key::name,
        |key, tap| match tap {
            Tap::Said(msg) => msg,
            // Only a refused message has Try again: another's name is no line.
            Tap::Again => Msg::Resend(match key {
                Key::Refused(line) => line.clone(),
                Key::Asked(_) | Key::Answered(_) | Key::Landing | Key::Sent => key.name(),
            }),
        },
    )
}

#[must_use]
pub(crate) fn reached(words: Option<String>) -> By {
    By::Me(words.map_or(components::Reached::Saved, components::Reached::Further))
}
