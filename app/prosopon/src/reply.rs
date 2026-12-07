use prodrome_json::{At, FromJson, Obj, Refused};
use ts_rs::TS;
use viewtree::asks::Handle;
use viewtree::kit::Reading;
use viewtree::wire::{members, tagged};
use viewtree::{Answer, Text};

use crate::behind::Behind;
use crate::input::Input;
use crate::slot::Slot;

/// An input whose answer the host hands over beside it as JSON text (`Hosted::reply`): a held
/// reading's, or a one-time ask's.
#[derive(Debug, Clone, TS)]
#[ts(tag = "type")]
pub enum Reply<H, A> {
    Held { ask: H, behind: Option<Behind> },
    Answered { ask: A },
}

impl<H: FromJson, A: FromJson> FromJson for Reply<H, A> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let (object, tag) = tagged(at)?;
        match tag {
            "Held" => {
                let [ask, behind] = members(object, &["ask", "behind"])?;
                Ok(Reply::Held {
                    ask: object.get(ask, "ask")?,
                    behind: object.get(behind, "behind")?,
                })
            }
            "Answered" => {
                let [ask] = members(object, &["ask"])?;
                Ok(Reply::Answered {
                    ask: object.get(ask, "ask")?,
                })
            }
            other => Err(Obj::unknown_tag("type", other, &["Held", "Answered"])),
        }
    }
}

impl Reply<Handle, Handle> {
    /// The reply with the ask the host named by handle, as [`Input::resolve`].
    pub fn resolve<H, A, S>(
        self,
        ask: impl FnOnce(Handle) -> Option<Slot<H, A, S>>,
    ) -> Option<Reply<H, A>> {
        Some(match self {
            Reply::Held {
                ask: handle,
                behind,
            } => Reply::Held {
                ask: ask(handle)?.held()?,
                behind,
            },
            Reply::Answered { ask: handle } => Reply::Answered {
                ask: ask(handle)?.asked()?,
            },
        })
    }
}

impl<H, A> Reply<H, A> {
    /// The input it is, with `text` as its answer's body.
    #[must_use]
    pub fn with<C, S>(self, text: Vec<u8>) -> Input<C, H, A, S> {
        let answer = Answer::Done {
            body: Text::of(text),
        };
        match self {
            Reply::Held { ask, behind } => Input::Held {
                ask,
                reading: Reading::Val { v: answer },
                behind,
            },
            Reply::Answered { ask } => Input::Answered { ask, answer },
        }
    }
}
