use prosopon::{Never, Nothing, Reply};
use viewtree::host::Hosted;
use viewtree::{Handle, Node, Program};

use crate::model::Model;
use crate::msg::Msg;
use crate::{Ask, Effect, Wire};

type Input = prosopon::Input<Nothing, Never, Ask, Never>;

pub struct Example;

impl Program for Example {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Nothing;
    type Slot = crate::Slot;
    type Sub = prosopon::Sub<Never, Never>;

    fn init(Nothing {}: Nothing) -> (Model, Vec<Effect>) {
        Model::start()
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        model.update(msg)
    }

    fn view(model: &Model) -> Node<Msg> {
        model.view()
    }
}

/// An input says nothing to this program but an answer.
fn heard(input: Input) -> Option<Msg> {
    match input {
        Input::Answered { ask, answer } => Some(Msg::Answered(ask, answer)),
        Input::Context(Nothing {}) => None,
        Input::Held { ask, .. }
        | Input::Heard { ask, .. }
        | Input::Opened { ask }
        | Input::Lost { ask } => match ask {},
    }
}

impl Hosted for Example {
    type Told = prosopon::Effect<Handle, Never, Never>;
    fn told(effect: Effect, ask: impl FnMut(crate::Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = Wire;
    fn input(input: Wire, ask: impl FnOnce(Handle) -> Option<crate::Slot>) -> Option<Msg> {
        input.resolve(ask).and_then(|i| heard(i.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<crate::Slot>,
    ) -> Option<Msg> {
        reply.resolve(ask).and_then(|r| heard(r.with(text)))
    }
}
