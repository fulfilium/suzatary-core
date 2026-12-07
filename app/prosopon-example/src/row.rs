use viewtree::kit::button;
use viewtree::{Attr, Node, view};

/// A row's name, given once when it is added and never reused, so a row keeps its place in the
/// painted tree, its field's caret and its focus whatever order the rows are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowId(pub(crate) u32);

impl RowId {
    #[must_use]
    pub fn key(self) -> String {
        format!("row-{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: RowId,
    pub words: String,
}

/// What a row says; the list adds which row said it (`Node::map`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Typed(String),
    Up,
    Down,
}

impl Row {
    /// `first` and `last` stand for the row's place in the list, which only the list knows.
    #[must_use]
    pub fn view(&self, first: bool, last: bool) -> Node<Said> {
        view! { Li "row" [
            view! { Input {
                Attr::Type => "text",
                Attr::AriaLabel => "Words of this row",
                Attr::Value => &self.words,
                Attr::Data("field") => self.id.key(),
            } @input(Said::Typed) },
            button("up", "Up", Said::Up, first),
            button("down", "Down", Said::Down, last),
        ] }
    }
}
