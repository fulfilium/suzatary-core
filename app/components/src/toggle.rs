use viewtree::Attr::{AriaPressed, Class, Href, Role, Type};
use viewtree::node::el;
use viewtree::{Node, Tag};

use crate::component::Component;
use crate::label::Label;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    Off,
    On,
}

impl From<bool> for Switch {
    fn from(on: bool) -> Self {
        if on { Switch::On } else { Switch::Off }
    }
}

impl Switch {
    #[must_use]
    pub fn flip(self) -> Self {
        match self {
            Switch::Off => Switch::On,
            Switch::On => Switch::Off,
        }
    }

    fn pressed(self) -> &'static str {
        match self {
            Switch::Off => "false",
            Switch::On => "true",
        }
    }
}

/// The one thing a toggle's button says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press;

/// What a press decides: the state the page should take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Became(pub Switch);

/// Switch one thing on or off, as a button. The page holds the state; the part holds nothing.
#[derive(Debug, Clone)]
pub struct Toggle {
    label: Label,
    state: Switch,
}

impl Toggle {
    #[must_use]
    pub fn new(label: impl Into<Label>, state: Switch) -> Self {
        Self {
            label: label.into(),
            state,
        }
    }
}

impl Component for Toggle {
    type Lent<'a> = &'a Toggle;
    type State = ();
    type Ev = Press;
    type Out = Became;

    fn step((): &mut (), lent: &Toggle, Press: Press) -> Vec<Became> {
        vec![Became(lent.state.flip())]
    }

    fn view((): &(), lent: &Toggle) -> Node<Press> {
        el(Tag::Button)
            .set(Class, "tap toggle")
            .set(Type, "button")
            .set(AriaPressed, lent.state.pressed())
            .click(Press)
            .child(lent.label.nodes())
            .node()
    }
}

/// Switch one thing on or off, as a place in the address: the link goes to the other state.
#[derive(Debug, Clone)]
pub struct PlacedToggle {
    label: Label,
    state: Switch,
    to: String,
}

impl PlacedToggle {
    #[must_use]
    pub fn new(label: impl Into<Label>, state: Switch, to: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            state,
            to: to.into(),
        }
    }

    #[must_use]
    pub fn view<M>(&self) -> Node<M> {
        el(Tag::A)
            .set(Class, "tap toggle")
            .set(Href, self.to.as_str())
            .set(Role, "button")
            .set(AriaPressed, self.state.pressed())
            .child(self.label.nodes())
            .node()
    }
}
