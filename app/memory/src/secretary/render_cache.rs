//! What the box keeps of the HTML a conversation's words were rendered to, as an erasure reaches
//! it: a cache of a pure function, whose every kept value is recorded as a copy of the slots it was
//! read from ([`Copied`](crate::secretary::copied::Copied)).

use crate::secretary::locked_text::KeyName;

/// The render cache, emptied of a slot's copies before the key that opens the slot goes.
pub trait RenderCache: Sync {
    /// Forget every render recorded as a copy of slot `slot`'s words, in memory and on disk, the
    /// removal synced, whatever version of the renderer or the rules made it; forgetting a slot
    /// with none succeeds.
    ///
    /// # Errors
    /// Why a copy on disk may still be there: the key that opens the words is then kept.
    fn forget(&self, slot: &KeyName) -> Result<(), String>;
}
