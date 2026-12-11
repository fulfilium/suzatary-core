use viewtree::Attr::AriaLabel;
use viewtree::{Node, view};

/// What an option says: words, and perhaps a count that a screen reader names in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    words: String,
    count: Option<Count>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count {
    pub shown: String,
    pub said: String,
}

impl Label {
    #[must_use]
    pub fn counted(words: impl Into<String>, count: Count) -> Self {
        Self {
            words: words.into(),
            count: Some(count),
        }
    }

    pub(crate) fn nodes<M>(&self) -> Vec<Node<M>> {
        let mut nodes = vec![viewtree::node::text(self.words.as_str())];
        if let Some(c) = &self.count {
            nodes.push(view! { Span "count" {AriaLabel => c.said.as_str()} [c.shown.as_str()] });
        }
        nodes
    }
}

impl<S: Into<String>> From<S> for Label {
    fn from(words: S) -> Self {
        Self {
            words: words.into(),
            count: None,
        }
    }
}
