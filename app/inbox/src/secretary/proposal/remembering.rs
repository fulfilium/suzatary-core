use prodrome_data::literal::codec::Literal;
use suzatary_memory::secretary::memory::{Kind, Replaces};
use suzatary_memory::secretary::salted_text::TextName;

/// A fact to remember from a round that had read something not the owner's own, since a
/// memory written because an email said so is the attack; it names the words and never holds
/// them, so dismissing the card or forgetting the fact deletes them while this record stays.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub struct Remembering {
    /// The words, by the name the memory's text store keeps them under.
    pub text: TextName,
    pub kind: Kind,
    #[literal(sum)]
    pub replaces: Replaces,
}
