use prodrome_json::{At, Claimed, FromJson, FromMembers, Obj, Refused, View};
use ts_rs::TS;
use viewtree::asks::Handle;
use viewtree::kit::Reading;
use viewtree::wire::{members, tagged};
use viewtree::{Answer, Beside, Text};

use crate::behind::Behind;
use crate::never::Never;
use crate::slot::Slot;

/// What the host tells a page: its context `C`, a held reading, an answer, or a stream's frame.
#[derive(Debug, Clone, TS)]
#[ts(tag = "type", concrete(C = Never, B = Text))]
pub enum Input<C, H, A, S = Never, B = Text> {
    Context(#[ts(type = "Context")] C),
    Held {
        ask: H,
        reading: Reading<Answer<B>>,
        behind: Option<Behind>,
    },
    Answered {
        ask: A,
        answer: Answer<B>,
    },
    Heard {
        ask: S,
        frame: String,
    },
    Opened {
        ask: S,
    },
    /// The stream gave up after its tries, until the network may be back.
    Lost {
        ask: S,
    },
}

impl<C: FromMembers, H: FromJson, A: FromJson, S: FromJson, B: FromJson> FromJson
    for Input<C, H, A, S, B>
{
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let (object, tag) = tagged(at)?;
        match tag {
            "Context" => {
                let claimed = Claimed::Also(&["type"], &Claimed::Empty);
                C::read_in(object, View::Whole(claimed)).map(Input::Context)
            }
            "Held" => {
                let [ask, reading, behind] = members(object, &["ask", "reading", "behind"])?;
                Ok(Input::Held {
                    ask: object.get(ask, "ask")?,
                    reading: object.get(reading, "reading")?,
                    behind: object.get(behind, "behind")?,
                })
            }
            "Answered" => {
                let [ask, answer] = members(object, &["ask", "answer"])?;
                Ok(Input::Answered {
                    ask: object.get(ask, "ask")?,
                    answer: object.get(answer, "answer")?,
                })
            }
            "Heard" => {
                let [ask, frame] = members(object, &["ask", "frame"])?;
                Ok(Input::Heard {
                    ask: object.get(ask, "ask")?,
                    frame: object.get(frame, "frame")?,
                })
            }
            "Opened" => {
                let [ask] = members(object, &["ask"])?;
                Ok(Input::Opened {
                    ask: object.get(ask, "ask")?,
                })
            }
            "Lost" => {
                let [ask] = members(object, &["ask"])?;
                Ok(Input::Lost {
                    ask: object.get(ask, "ask")?,
                })
            }
            other => Err(Obj::unknown_tag(
                "type",
                other,
                &["Context", "Held", "Answered", "Heard", "Opened", "Lost"],
            )),
        }
    }
}

impl<C, B> Input<C, Handle, Handle, Handle, B> {
    /// The input with the asks the host named by handle: none if `ask` knows no ask of the case
    /// that its handle names.
    pub fn resolve<H, A, S>(
        self,
        ask: impl FnOnce(Handle) -> Option<Slot<H, A, S>>,
    ) -> Option<Input<C, H, A, S, B>> {
        Some(match self {
            Input::Context(context) => Input::Context(context),
            Input::Held {
                ask: handle,
                reading,
                behind,
            } => Input::Held {
                ask: ask(handle)?.held()?,
                reading,
                behind,
            },
            Input::Answered {
                ask: handle,
                answer,
            } => Input::Answered {
                ask: ask(handle)?.asked()?,
                answer,
            },
            Input::Heard { ask: handle, frame } => Input::Heard {
                ask: ask(handle)?.streamed()?,
                frame,
            },
            Input::Opened { ask: handle } => Input::Opened {
                ask: ask(handle)?.streamed()?,
            },
            Input::Lost { ask: handle } => Input::Lost {
                ask: ask(handle)?.streamed()?,
            },
        })
    }
}

impl<C, H, A, S> Input<C, H, A, S, Beside> {
    /// The input as a page reads it; it carries no answer's body.
    #[must_use]
    pub fn bare(self) -> Input<C, H, A, S> {
        fn refused(a: Answer<Beside>) -> Answer {
            match a {
                Answer::Done { body } => match body {},
                Answer::Refused { status, words } => Answer::Refused { status, words },
            }
        }
        match self {
            Input::Context(c) => Input::Context(c),
            Input::Held {
                ask,
                reading,
                behind,
            } => Input::Held {
                ask,
                reading: reading.map(refused),
                behind,
            },
            Input::Answered { ask, answer } => Input::Answered {
                ask,
                answer: refused(answer),
            },
            Input::Heard { ask, frame } => Input::Heard { ask, frame },
            Input::Opened { ask } => Input::Opened { ask },
            Input::Lost { ask } => Input::Lost { ask },
        }
    }
}
