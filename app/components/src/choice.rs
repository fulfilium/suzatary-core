use viewtree::Attr::{AriaCurrent, AriaLabel, AriaSelected, Class, Href, Role, Type};
use viewtree::node::el;
use viewtree::{Node, Tag, view};

use crate::component::Component;
use crate::label::Label;

/// What is chosen. A `Required` choice has its value among the options, so a pick of it changes
/// nothing; a value that no option holds lights none. An `Optional` one can be empty, and a pick of
/// the chosen one empties it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen<T> {
    Required(T),
    Optional(Option<T>),
}

impl<T: PartialEq> Chosen<T> {
    fn lights(&self, value: &T) -> bool {
        match self {
            Chosen::Required(c) | Chosen::Optional(Some(c)) => c == value,
            Chosen::Optional(None) => false,
        }
    }

    /// What a pick of `value` decides: `None` when it changes nothing.
    fn decides(&self, value: T) -> Option<Out<T>> {
        match self {
            Chosen::Required(c) if *c == value => None,
            Chosen::Optional(Some(c)) if *c == value => Some(Out::Cleared),
            Chosen::Required(_) | Chosen::Optional(_) => Some(Out::Chose(value)),
        }
    }
}

/// The option a person pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick<T>(pub T);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out<T> {
    Chose(T),
    Cleared,
}

/// Pick one of a few, each option a button. The page holds what is chosen; the part holds nothing.
/// The chosen option of a `Required` choice has no handler, since a pick of it changes nothing.
#[derive(Debug, Clone)]
pub struct Choice<T> {
    said: String,
    chosen: Chosen<T>,
    options: Vec<(T, Label)>,
}

impl<T> Choice<T> {
    /// `said` names the group to a screen reader.
    #[must_use]
    pub fn new(
        said: impl Into<String>,
        chosen: Chosen<T>,
        options: impl IntoIterator<Item = (T, Label)>,
    ) -> Self {
        Self {
            said: said.into(),
            chosen,
            options: options.into_iter().collect(),
        }
    }
}

impl<T: Clone + PartialEq> Component for Choice<T> {
    type Lent<'a>
        = &'a Choice<T>
    where
        Self: 'a;
    type State = ();
    type Ev = Pick<T>;
    type Out = Out<T>;

    fn step((): &mut (), lent: &Choice<T>, Pick(value): Pick<T>) -> Vec<Out<T>> {
        lent.chosen.decides(value).into_iter().collect()
    }

    fn view((): &(), lent: &Choice<T>) -> Node<Pick<T>> {
        let options: Vec<Node<Pick<T>>> = lent
            .options
            .iter()
            .map(|(value, label)| {
                let on = lent.chosen.lights(value);
                let option = el(Tag::Button)
                    .set(Class, "tap")
                    .set(Type, "button")
                    .set(Role, "option")
                    .set(AriaSelected, if on { "true" } else { "false" });
                let option = match lent.chosen.decides(value.clone()) {
                    Some(_) => option.click(Pick(value.clone())),
                    None => option,
                };
                option.child(label.nodes()).node()
            })
            .collect();
        view! { Div "choice" {Role => "listbox", AriaLabel => lent.said.as_str()} [options] }
    }
}

/// Pick one of a few, each option a place in the address: a link someone can send, kept as it is.
#[derive(Debug, Clone)]
pub struct PlacedChoice<T> {
    said: String,
    chosen: Chosen<T>,
    options: Vec<(T, Label, String)>,
}

impl<T> PlacedChoice<T> {
    #[must_use]
    pub fn new(
        said: impl Into<String>,
        chosen: Chosen<T>,
        options: impl IntoIterator<Item = (T, Label, String)>,
    ) -> Self {
        Self {
            said: said.into(),
            chosen,
            options: options.into_iter().collect(),
        }
    }
}

impl<T: PartialEq> PlacedChoice<T> {
    #[must_use]
    pub fn view<M>(&self) -> Node<M> {
        let options: Vec<Node<M>> = self
            .options
            .iter()
            .map(|(value, label, at)| {
                let on = self.chosen.lights(value);
                view! { A "tap" {Href => at.as_str(), AriaCurrent => on.then_some("true")} [label.nodes()] }
            })
            .collect();
        view! { Div "choice" {Role => "group", AriaLabel => self.said.as_str()} [options] }
    }
}
