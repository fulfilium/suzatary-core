//! The text a person or a model writes a todo's moves in, parsed once into the edit types.
//!
//! A term is `+<situation>` to move a situation and `-<situation>` to drop the move. Terms are
//! comma-separated: `+s,+t,-u`.

use prodrome_data::event::TodoId;

use super::{Due, MoveEdit};

/// The comma-separated terms of `--moves`, or of a card's `moves`.
pub fn edits(text: &str) -> Result<Vec<MoveEdit>, String> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    text.split(',').map(move_edit).collect()
}

/// One term.
pub fn move_edit(text: &str) -> Result<MoveEdit, String> {
    let fail = |why: String| format!("{text:?}: {why}");
    if let Some(situation) = text.strip_prefix('-') {
        return Ok(MoveEdit::Drop(situation_id(situation).map_err(fail)?));
    }
    let Some(situation) = text.strip_prefix('+') else {
        return Err(fail(
            "start it with + to move a situation or - to drop a move".to_owned(),
        ));
    };
    Ok(MoveEdit::Set(situation_id(situation).map_err(fail)?))
}

/// `--due`: a day, or `none`.
pub fn due(text: &str) -> Result<Due, String> {
    if text == "none" {
        return Ok(Due::Never);
    }
    suzatary_base::day::parse_day(text)
        .map(Due::Day)
        .map_err(|failed| format!("{text:?}: {failed}, or none"))
}

fn situation_id(text: &str) -> Result<TodoId, String> {
    TodoId::new(text).map_err(|e| e.to_string())
}
