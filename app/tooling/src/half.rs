//! One half of the merge gate.

/// One half of the merge gate: `Tree` is `merge-gate.sh --no-live`, `Live` is `--only-live`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Half {
    Tree,
    Live,
}

impl Half {
    /// Both halves, in the order a gate runs them.
    pub const BOTH: [Half; 2] = [Half::Tree, Half::Live];

    /// Its name as a step's row prints it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Half::Tree => "tree",
            Half::Live => "live",
        }
    }
}
