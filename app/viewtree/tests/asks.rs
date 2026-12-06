//! The laws of the asks a host holds for a program (`viewtree::asks`), over a program that asks
//! once, listens to sources and echoes the ask each answer reaches, and a host kept as data:
//!
//! 1. Every handle the host hands back reaches the ask the program wrote with it.
//! 2. An ask answered once is let go with its answer; a source's ask stays while its source runs
//!    and goes with its stop; an ask the host lets go is answered by none.
//! 3. A handle that stands for nothing steps nothing.
//! 4. The host holds exactly the asks that are live, so its table does not grow with the steps.

use std::collections::BTreeMap;

use prodrome_json::FromJson;
use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use viewtree::host::{Host, Hosted};
use viewtree::node::text;
use viewtree::{Handle, Kinded, Node, Program, Subs};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Wait(u8);

impl Kinded for Wait {
    fn kind(&self) -> &'static str {
        "Wait"
    }
}

enum Effect {
    Ask(u8),
    Echo(u8),
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
enum Told {
    Ask(Handle),
    Echo(u8),
}

#[derive(Debug, Clone, FromJson)]
#[serde(tag = "type")]
enum Wired {
    Ask { n: u8 },
    Listen { n: u8 },
    Unlisten { n: u8 },
    Answer { ask: Handle },
}

#[derive(Clone)]
enum Msg {
    Ask(u8),
    Listen(u8),
    Unlisten(u8),
    Got(Wait),
}

struct Asking;

impl Program for Asking {
    type Model = std::collections::BTreeSet<u8>;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = ();
    type Slot = Wait;
    type Sub = u8;

    fn init((): ()) -> (Self::Model, Vec<Effect>) {
        (Self::Model::new(), Vec::new())
    }

    fn update(model: &mut Self::Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Ask(n) => vec![Effect::Ask(n)],
            Msg::Listen(n) => {
                model.insert(n);
                Vec::new()
            }
            Msg::Unlisten(n) => {
                model.remove(&n);
                Vec::new()
            }
            Msg::Got(Wait(n)) => vec![Effect::Echo(n)],
        }
    }

    fn view(model: &Self::Model) -> Node<Msg> {
        text(format!("{}", model.len()))
    }

    fn subscriptions(model: &Self::Model) -> Subs<Wait, u8> {
        model.iter().map(|n| (Wait(*n), *n)).collect()
    }
}

impl Hosted for Asking {
    type Told = Told;
    fn told(effect: Effect, mut ask: impl FnMut(Wait) -> Handle) -> Told {
        match effect {
            Effect::Ask(n) => Told::Ask(ask(Wait(n))),
            Effect::Echo(n) => Told::Echo(n),
        }
    }
    type Input = Wired;
    fn input(input: Wired, ask: impl FnOnce(Handle) -> Option<Wait>) -> Option<Msg> {
        match input {
            Wired::Ask { n } => Some(Msg::Ask(n)),
            Wired::Listen { n } => Some(Msg::Listen(n)),
            Wired::Unlisten { n } => Some(Msg::Unlisten(n)),
            Wired::Answer { ask: handle } => ask(handle).map(Msg::Got),
        }
    }
    type Reply = Wired;
    fn reply(reply: Wired, _: Vec<u8>, ask: impl FnOnce(Handle) -> Option<Wait>) -> Option<Msg> {
        Self::input(reply, ask)
    }
}

#[derive(Debug, Clone)]
enum Op {
    Ask(u8),
    Listen(u8),
    Unlisten(u8),
    Answer(usize),
    LetGo(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0u8..4).prop_map(Op::Ask),
        (0u8..4).prop_map(Op::Listen),
        (0u8..4).prop_map(Op::Unlisten),
        any::<usize>().prop_map(Op::Answer),
        any::<usize>().prop_map(Op::LetGo),
    ]
}

/// What the host prints of a source's change.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "type")]
enum Patched {
    Start { slot: Handle, source: u8 },
    Stop { slot: Handle },
}

/// A host and what it should hold, by handle: the ask each handle stands for and whether a source
/// keeps it.
struct World {
    host: Host<Asking>,
    live: BTreeMap<Handle, (u8, bool)>,
    seen: Vec<Handle>,
    listening: BTreeMap<u8, Handle>,
}

impl World {
    fn new() -> Self {
        let (host, _) = Host::<Asking>::start("null").expect("flags");
        Self {
            host,
            live: BTreeMap::new(),
            seen: Vec::new(),
            listening: BTreeMap::new(),
        }
    }

    fn send(&mut self, input: &Value) -> Option<Vec<u8>> {
        self.host
            .input(&input.to_string())
            .expect("an input it reads")
    }

    /// The effects since the last look, as the host printed them.
    fn effects(&mut self) -> Vec<Told> {
        serde_json::from_str(&self.host.effects().expect("effects print")).expect("an array")
    }

    fn patches(&mut self) -> Vec<Patched> {
        serde_json::from_str(&self.host.subs().expect("subs print")).expect("an array")
    }

    fn given(&mut self, handle: Handle, ask: u8, subscribed: bool) {
        assert!(
            !self.seen.contains(&handle),
            "a handle is never given twice"
        );
        self.seen.push(handle);
        self.live.insert(handle, (ask, subscribed));
    }

    fn pick(&self, at: usize) -> Option<Handle> {
        (!self.seen.is_empty()).then(|| self.seen[at % self.seen.len()])
    }

    fn ask(&mut self, n: u8) {
        self.send(&json!({"type": "Ask", "n": n}))
            .expect("an input without an ask");
        let [Told::Ask(handle)] = self.effects()[..] else {
            panic!("one ask makes one handle")
        };
        self.given(handle, n, false);
    }

    fn listen(&mut self, n: u8) {
        self.send(&json!({"type": "Listen", "n": n}))
            .expect("an input without an ask");
        let started = self.patches();
        if let Some(handle) = self.listening.get(&n) {
            assert_eq!(started, Vec::new(), "an equal source starts nothing");
            assert_eq!(self.live[handle].0, n);
        } else {
            let [Patched::Start { slot, source }] = started[..] else {
                panic!("a new source starts once: {started:?}")
            };
            assert_eq!(source, n);
            self.given(slot, n, true);
            self.listening.insert(n, slot);
        }
    }

    fn unlisten(&mut self, n: u8) {
        self.send(&json!({"type": "Unlisten", "n": n}))
            .expect("an input without an ask");
        let stopped = self.patches();
        if let Some(handle) = self.listening.remove(&n) {
            assert_eq!(stopped, vec![Patched::Stop { slot: handle }]);
            self.live.remove(&handle);
        } else {
            assert_eq!(stopped, Vec::new());
        }
    }

    fn answer(&mut self, at: usize) {
        let Some(handle) = self.pick(at) else { return };
        let reached = self.send(&json!({"type": "Answer", "ask": handle}));
        let echoes = self.effects();
        if let Some((n, subscribed)) = self.live.get(&handle).copied() {
            assert!(reached.is_some(), "a live handle reaches its ask");
            assert_eq!(
                echoes,
                vec![Told::Echo(n)],
                "the handle reaches the ask the program wrote"
            );
            if !subscribed {
                self.live.remove(&handle);
            }
        } else {
            assert!(
                reached.is_none(),
                "a handle that stands for nothing steps nothing"
            );
            assert_eq!(echoes, Vec::new());
        }
    }

    fn let_go(&mut self, at: usize) {
        let Some(handle) = self.pick(at) else { return };
        self.host.let_go(handle);
        if self
            .live
            .get(&handle)
            .is_some_and(|(_, subscribed)| !subscribed)
        {
            self.live.remove(&handle);
        }
    }

    fn holds_what_is_live(&self) {
        assert_eq!(
            self.host.held(),
            self.live.len(),
            "the host holds the live asks and no more"
        );
        for handle in self.live.keys() {
            assert_eq!(self.host.asked(*handle), Some("Wait"));
        }
    }
}

fn run(ops: &[Op]) {
    let mut world = World::new();
    for op in ops {
        match op {
            Op::Ask(n) => world.ask(*n),
            Op::Listen(n) => world.listen(*n),
            Op::Unlisten(n) => world.unlisten(*n),
            Op::Answer(at) => world.answer(*at),
            Op::LetGo(at) => world.let_go(*at),
        }
        world.holds_what_is_live();
    }
}

proptest! {
    #[test]
    fn a_handle_reaches_the_ask_the_program_wrote(ops in proptest::collection::vec(op(), 0..60)) {
        run(&ops);
    }
}
