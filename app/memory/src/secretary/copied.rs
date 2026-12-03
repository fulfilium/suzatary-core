//! Whose words a rendered text is a copy of.

use std::collections::BTreeSet;

use crate::secretary::locked_text::KeyName;

/// The slots a rendered text was read from, each named by the key it was first sealed under, as an
/// erasure names it. A render is kept under each of them, so an erasure of any one forgets it.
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
