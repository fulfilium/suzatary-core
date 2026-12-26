//! What a conversation asked for by its name is, when the device may not hold it yet: held,
//! refused by the box, or not heard of. The worker reads the two facts and says them; the rule
//! is here.

use serde::Serialize;
use ts_rs::TS;
use wasm_bindgen::prelude::*;

/// What the device knows of one conversation. A held one is never read as refused.
enum Look {
    Held,
    Refused(String),
    Elsewhere,
}

impl Look {
    fn of(holds: bool, refused: Option<String>) -> Look {
        match (holds, refused) {
            (true, _) => Look::Held,
            (false, Some(why)) => Look::Refused(why),
            (false, None) => Look::Elsewhere,
        }
    }
}

/// Why a conversation is not read: the box refused its topic in `why`; a whole pull found the box
/// holds none of it; or no whole pull has ended yet, so the box may.
#[derive(Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Withheld {
    Absent,
    Unheard,
    Refused { why: String },
}

/// What the worker does next: read the conversation, ask the box for its lines and look again, or
/// answer that it is not read.
#[derive(Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Step {
    Read,
    Pull,
    Say { said: Withheld },
}

impl Look {
    /// Read where held, answered where refused, and `elsewhere` where the device knows nothing.
    fn step(self, elsewhere: Step) -> Step {
        match self {
            Look::Held => Step::Read,
            Look::Refused(why) => Step::Say {
                said: Withheld::Refused { why },
            },
            Look::Elsewhere => elsewhere,
        }
    }
}

/// The step after a first look: a conversation not held and not refused is asked of the box.
#[wasm_bindgen]
pub fn seek_first(holds: bool, refused: Option<String>) -> Result<String, JsError> {
    crate::json(&Look::of(holds, refused).step(Step::Pull))
}

/// The step after the pull, `whole` when it ended whole: only a whole pull says the box holds
/// none, so a pull that failed leaves the conversation unheard of.
#[wasm_bindgen]
pub fn seek_pulled(holds: bool, refused: Option<String>, whole: bool) -> Result<String, JsError> {
    let said = if whole {
        Withheld::Absent
    } else {
        Withheld::Unheard
    };
    crate::json(&Look::of(holds, refused).step(Step::Say { said }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worker's rule before this one, as it read the two facts and the pull's end.
    fn old(holds: bool, refused: Option<&str>, whole: bool) -> (&'static str, Option<String>) {
        if holds {
            return ("Read", None);
        }
        if let Some(why) = refused {
            return ("Refused", Some(why.to_owned()));
        }
        (if whole { "Absent" } else { "Unheard" }, None)
    }

    fn said(step: &Step) -> (&'static str, Option<String>) {
        match step {
            Step::Read => ("Read", None),
            Step::Pull => unreachable!("a pull ended"),
            Step::Say {
                said: Withheld::Absent,
            } => ("Absent", None),
            Step::Say {
                said: Withheld::Unheard,
            } => ("Unheard", None),
            Step::Say {
                said: Withheld::Refused { why },
            } => ("Refused", Some(why.clone())),
        }
    }

    /// Every case of the two facts and the pull: the first look asks the box only of a
    /// conversation neither held nor refused, and the look after the pull is the old rule's.
    #[test]
    fn agrees_with_the_rule_it_replaced() {
        for holds in [false, true] {
            for refused in [None, Some("no".to_owned())] {
                for whole in [false, true] {
                    let first = Look::of(holds, refused.clone()).step(Step::Pull);
                    let asks = !holds && refused.is_none();
                    assert_eq!(matches!(first, Step::Pull), asks);
                    let said_after = if whole {
                        Withheld::Absent
                    } else {
                        Withheld::Unheard
                    };
                    let after =
                        Look::of(holds, refused.clone()).step(Step::Say { said: said_after });
                    assert_eq!(said(&after), old(holds, refused.as_deref(), whole));
                }
            }
        }
    }
}
