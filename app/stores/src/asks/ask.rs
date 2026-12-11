//! What a tab asks of the box: an effect on a store the box alone holds.

use super::SecretHandle;
use prodrome_data::event::Hash;
use prodrome_data::literal::codec::Literal;
use suzatary_base::reference::TodoRef;
use suzatary_memory::secretary::memory::FactId;
use suzatary_signatures::devices::{Platform, PushToken};
use suzatary_triage::mail::watch::WatchId;

/// The effects a tab may ask of the box. A kind is added by a constructor of its own, never by a
/// field on one stored.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub enum Ask {
    /// Forget a fact the secretary remembered, and delete its words.
    #[literal(rename = "AskedForget")]
    Forget { fact: FactId },
    /// Retract a summary and every one above it, so they are asked again.
    #[literal(rename = "AskedRetract")]
    Retract { node: Hash },
    /// Close a watch on expected mail.
    #[literal(rename = "AskedCancelWatch")]
    CancelWatch { watch: WatchId },
    /// Keep a push token for the asking actor, as the signing key of the ask registers it. A
    /// token is one register: asking again for one held changes nothing.
    #[literal(rename = "AskedRegister")]
    Register {
        platform: Platform,
        token: PushToken,
    },
    /// File the card whose tap fires a coding session for a todo. The card carries the ask's
    /// name, so asking once files one card.
    #[literal(rename = "AskedBuild")]
    Build { todo: TodoRef },
    /// File the card asking for a new value of a stored secret.
    #[literal(rename = "AskedReplace")]
    Replace { handle: SecretHandle },
}
