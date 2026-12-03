//! Whose words a rendered text is a copy of.

use std::collections::BTreeSet;

use crate::secretary::locked_text::KeyName;

/// The keys whose words a rendered text copies. The box names each slot it was read from by the key
/// it was first sealed under, as an erasure and a reseal name it, and keeps a render under each, so
/// a forget of any one forgets it. A device names every key it holds that seals one of those slots,
/// and keeps a render while it still holds one (`HeldLines::sealed`, `HeldLines::keeps`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Copied {
    Slots(Owners),
    /// Words read with no slot to name: a stream still closing them, or a row drawn from entries
    /// alone. No erasure could find a render of them, so it is kept nowhere.
    NoSlot,
}

/// One or more slot names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owners(BTreeSet<KeyName>);

impl Copied {
    #[must_use]
    pub fn of(slots: impl IntoIterator<Item = KeyName>) -> Self {
        let slots: BTreeSet<KeyName> = slots.into_iter().collect();
        if slots.is_empty() {
            Copied::NoSlot
        } else {
            Copied::Slots(Owners(slots))
        }
    }
}

impl Owners {
    pub fn iter(&self) -> impl Iterator<Item = &KeyName> {
        self.0.iter()
    }
}
