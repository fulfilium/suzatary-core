//! An address nothing is routed at.

use serde::Deserialize;
use ts_rs::TS;
use viewtree::kit::para;
use viewtree::{Node, Program};

use crate::chrome::{self, Chrome, Masthead, Shape, Status, Width, link};
use crate::places::Place;
use crate::reading::Opened;
use crate::runtime::{self, Effect, Input, Listening, Never, Slot};

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(rename = "UnknownAt")]
pub struct At {
    /// The address as it was written, without `#`.
    pub hash: String,
}

pub(crate) type Hold = Never;
pub(crate) type Ask = Never;

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input<Never, Never>>),
}

#[derive(Debug)]
pub enum Unknown {}

impl Program for Unknown {
    type Model = String;
    type Msg = Msg;
    type Effect = Effect<Never>;
    type Flags = Opened<At>;
    type Slot = Slot<Never, Never>;
    type Sub = runtime::Sub;

    fn init(o: Opened<At>) -> (String, Vec<Self::Effect>) {
        (o.at.hash, Vec::new())
    }

    fn subscriptions(_: &String) -> Listening<Never, Never> {
        Listening::default()
    }

    fn update(_: &mut String, msg: Msg) -> Vec<Self::Effect> {
        match msg {
            Msg::Host(input) => match *input {
                Input::Context(_) => {}
                Input::Held { ask, .. }
                | Input::Answered { ask, .. }
                | Input::Heard { ask, .. }
                | Input::Opened { ask }
                | Input::Lost { ask } => match ask {},
            },
        }
        Vec::new()
    }

    fn view(hash: &String) -> Node<Msg> {
        let c = Chrome {
            class: "unknownpage",
            width: Width::Column,
            title: "No such page".to_owned(),
            masthead: Masthead::Page,
            back: None,
            legend: Some(format!("Nothing is routed at #{hash}.")),
            now: Vec::new(),
            shape: Shape::Lines,
        };
        let back = para("", vec![link("", Place::Todos, "Back to the todos")]);
        chrome::page(c, Status::Quiet, vec![back])
    }
}
