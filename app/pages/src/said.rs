//! A conversation as the library's talk.

use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use components::{Answered, Bubble, By, Content, Message, Tap, talk};
use viewtree::gap::Mark;
use viewtree::optic::Optic;
use viewtree::{Attr, Kids, Listener, Node};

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

/// What a message holds, as the page drew it.
#[derive(Debug, Clone)]
pub(crate) enum Said {
    Whole(Rc<Node<Msg>>),
    /// The answer as it is thought about or written.
    Growing(Rc<Node<Msg>>),
}

/// A node has no hash of its own. This takes in all that it draws: long words as they are, since
/// escaping a long answer at every step costs more than drawing it, and the rest by its print (a lazy
/// part prints as the hash of what it is drawn from).
fn hashed<H: Hasher>(node: &Node<Msg>, h: &mut H) {
    std::mem::discriminant(node).hash(h);
    match node {
        Node::Text((), words) => words.hash(h),
        Node::Element(e) => {
            std::mem::discriminant(&e.tag).hash(h);
            for (name, value) in &e.attrs {
                std::mem::discriminant(name).hash(h);
                if let Attr::Data(data) = name {
                    data.hash(h);
                }
                value.hash(h);
            }
            for listener in &e.on {
                // The words a listener carries are as long as the ones drawn.
                match listener {
                    Listener::Click(Msg::Quote(words)) => ("quote", words).hash(h),
                    Listener::Click(Msg::Copy(words)) => ("copy", words).hash(h),
                    carried => printed(carried, h),
                }
            }
            std::mem::discriminant(&e.kids).hash(h);
            if let Kids::Keyed(keying, run) = &e.kids {
                printed(keying, h);
                run.keys().for_each(|key| key.hash(h));
            }
            for kid in e.kids.nodes() {
                hashed(kid, h);
            }
            // So that a node's last child and its next sibling do not read alike.
            h.write_u8(0xff);
        }
        Node::Foreign((), part) => {
            part.kind.hash(h);
            part.key.hash(h);
            part.props.hash(h);
        }
        Node::Block(..) | Node::Lazy(_) => printed(node, h),
    }
}

struct Printed<'a, H>(&'a mut H);

impl<H: Hasher> std::fmt::Write for Printed<'_, H> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write(s.as_bytes());
        Ok(())
    }
}

fn printed<H: Hasher>(of: &impl std::fmt::Debug, h: &mut H) {
    // Writing into a hasher does not fail.
    let _ = write!(Printed(h), "{of:?}");
}

impl Hash for Said {
    fn hash<H: Hasher>(&self, h: &mut H) {
        std::mem::discriminant(self).hash(h);
        let (Said::Whole(node) | Said::Growing(node)) = self;
        hashed(node, h);
    }
}

impl Content for Said {
    type Act = Msg;
    fn drawn(&self) -> Bubble<Msg> {
        match self {
            Said::Whole(node) => Bubble::Drawn(Node::clone(node)),
            Said::Growing(node) => Bubble::Growing(Node::clone(node)),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Item {
    pub(crate) key: Key,
    pub(crate) message: Message<Said>,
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
