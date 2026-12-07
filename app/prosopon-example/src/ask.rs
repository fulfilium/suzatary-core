/// A question this program asks the host and takes the answer of later.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// The Typst the host holds for the count `count`, as HTML.
    Typeset { count: i64 },
}

viewtree::kinded!(Ask: Typeset);

impl Ask {
    /// The block this ask fills. The key names the count, so an answer that comes late fills
    /// the block of its own count and never overwrites a newer one.
    #[must_use]
    pub fn key(count: i64) -> String {
        format!("count/{count}")
    }
}
