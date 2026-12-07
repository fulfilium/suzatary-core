use viewtree::asks::Kinded;

use crate::never::Never;

/// A page's name for a source, and for each ask it makes of the host; the case is the input the
/// ask comes back as. The host names it by a [`Handle`](viewtree::asks::Handle).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot<H, A, S = Never> {
    Held(H),
    Asked(A),
    Streamed(S),
}

impl<H, A, S> Slot<H, A, S> {
    pub(crate) fn held(self) -> Option<H> {
        match self {
            Slot::Held(h) => Some(h),
            Slot::Asked(_) | Slot::Streamed(_) => None,
        }
    }

    pub(crate) fn asked(self) -> Option<A> {
        match self {
            Slot::Asked(a) => Some(a),
            Slot::Held(_) | Slot::Streamed(_) => None,
        }
    }

    pub(crate) fn streamed(self) -> Option<S> {
        match self {
            Slot::Streamed(s) => Some(s),
            Slot::Held(_) | Slot::Asked(_) => None,
        }
    }
}

impl<H: Kinded, A: Kinded, S: Kinded> Kinded for Slot<H, A, S> {
    fn kind(&self) -> &'static str {
        match self {
            Slot::Held(h) => h.kind(),
            Slot::Asked(a) => a.kind(),
            Slot::Streamed(s) => s.kind(),
        }
    }
}
