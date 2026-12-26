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

    /// A held conversation is read, whatever the box refused; a refused one is answered with its
    /// reason and never asked for.
    #[test]
    fn what_the_device_knows_is_not_asked_of_the_box() {
        let no = || Some("no".to_owned());
        for refused in [None, no()] {
            assert!(matches!(
                Look::of(true, refused).step(Step::Pull),
                Step::Read
            ));
        }
        assert!(matches!(
            Look::of(false, no()).step(Step::Pull),
            Step::Say { said: Withheld::Refused { why } } if why == "no"
        ));
        assert!(matches!(Look::of(false, None).step(Step::Pull), Step::Pull));
    }
}
