// The app's one stack of sheets: the order they stand in, which of them has the keys, and where focus goes back to.

use clocked::Runner;
use components::gesture::Events;
use components::layers::{Event, Key, Layer, LayerId, Layers, Opener, Told};
use components::sheet::{Ev, Seat};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use viewtree::machine::Stepper;

/// The sheets of the app. A layer that is not one of these cannot be pushed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) enum Sheeted {
    /// The add sheet of the Todos page.
    Add,
    /// The palette and the shortcuts.
    Find,
    /// The secretary's topic sheet.
    Topic,
    /// The tab bar's More sheet.
    More,
}

const ALL: [Sheeted; 4] = [Sheeted::Add, Sheeted::Find, Sheeted::Topic, Sheeted::More];

impl Sheeted {
    pub(crate) const fn id(self) -> LayerId {
        LayerId(match self {
            Sheeted::Add => "add",
            Sheeted::Find => "find",
            Sheeted::Topic => "topic",
            Sheeted::More => "more",
        })
    }

    fn named(id: LayerId) -> Option<Sheeted> {
        ALL.into_iter().find(|s| s.id() == id)
    }
}

/// Where focus was before a sheet opened, and goes back to when it goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Opening {
    /// The page itself.
    Page,
    /// The field marked `data-field` with this name.
    Field { name: String },
}

impl From<Opening> for Opener {
    fn from(o: Opening) -> Opener {
        match o {
            Opening::Page => Opener::Page,
            Opening::Field { name } => Opener::Field(name),
        }
    }
}

impl From<Opener> for Opening {
    fn from(o: Opener) -> Opening {
        match o {
            Opener::Page => Opening::Page,
            Opener::Field(name) => Opening::Field { name },
        }
    }
}

/// What the browser tells the stack.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "StackEvent")]
pub(crate) enum Heard {
    /// A sheet came up, over the focus `opener` had. One already up stays where it is.
    Opened { sheet: Sheeted, opener: Opening },
    /// A sheet went, by whatever way: the head's focus goes back, and another sheet's goes nowhere.
    Closed { sheet: Sheeted },
    /// A key the head hears.
    Key { key: Key },
    /// A tap on the scrim: the head is asked what Escape asks it.
    Scrim,
}

/// What the browser does next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "StackTold")]
pub(crate) enum Next {
    Nothing,
    /// The sheet is asked to shut itself.
    Dismiss {
        sheet: Sheeted,
    },
    /// A sheet that was the head has gone: focus goes back to its opener.
    Focus {
        opener: Opening,
    },
}

/// What the browser draws: the sheets from the head down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "StackReading")]
pub(crate) struct Reading {
    pub(crate) sheets: Vec<Sheeted>,
}

pub(crate) struct Stack {
    layers: Layers<Seat, (), 4>,
    run: Runner<Events>,
}

impl Default for Stack {
    fn default() -> Stack {
        Stack {
            layers: Layers::new(Seat::default, |(), _| Some(())),
            run: Runner::new(Events),
        }
    }
}

impl Stack {
    fn tell(&mut self, event: Event) -> Next {
        match self.run.step(&mut self.layers, (&(), event)) {
            Told::Layer(id, Some(Ev::Dismiss)) => {
                Sheeted::named(id).map_or(Next::Nothing, |sheet| Next::Dismiss { sheet })
            }
            Told::Focus(opener) => Next::Focus {
                opener: opener.into(),
            },
            Told::Nothing | Told::Layer(..) | Told::Full(_) => Next::Nothing,
        }
    }
}

impl Stepper for Stack {
    type Event = Heard;
    type Step = Next;
    type Reading = Reading;

    fn step(&mut self, heard: Heard) -> Next {
        match heard {
            Heard::Opened { sheet, opener } => {
                self.tell(Event::Push(sheet.id(), Layer::Modal(opener.into())))
            }
            Heard::Closed { sheet } => self.tell(Event::Remove(sheet.id())),
            Heard::Key { key } => self.tell(Event::Key(key)),
            Heard::Scrim => self.tell(Event::Key(Key::Escape)),
        }
    }

    fn reading(&self) -> Reading {
        Reading {
            sheets: self
                .layers
                .order()
                .into_iter()
                .filter_map(Sheeted::named)
                .collect(),
        }
    }
}
