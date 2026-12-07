use viewtree::{Answer, Text};

use crate::ask::Ask;
use crate::row::{RowId, Said};

#[derive(Debug, Clone)]
pub enum Msg {
    Increment,
    Decrement,
    AddRow,
    Row(RowId, Said),
    /// The host's answer to an [`Ask`].
    Answered(Ask, Answer<Text>),
}
