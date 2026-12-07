use prodrome_json::FromJson;
use viewtree::Answer;
use viewtree::kit::Reading;

pub const UNREAD: &str = "the box answered in a shape this page does not read";

/// # Errors
/// The box refused it, or answered in another shape.
pub fn answered<T: FromJson>(a: Answer) -> Result<T, String> {
    match a {
        Answer::Done { body } => {
            prodrome_json::from_slice(body.bytes()).map_err(|e| format!("{UNREAD} ({e})"))
        }
        Answer::Refused { words, .. } => Err(words),
    }
}

/// A refusal, or an answer of another shape, is an error in its words.
#[must_use]
pub fn read<T: FromJson>(r: Reading<Answer>) -> Reading<T> {
    match r {
        Reading::Loading => Reading::Loading,
        Reading::Error { e } => Reading::Error { e },
        Reading::Val { v } => match answered(v) {
            Ok(v) => Reading::Val { v },
            Err(e) => Reading::Error { e },
        },
    }
}
