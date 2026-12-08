//! What a tab asks of the box: an effect on a store the box alone holds.

use super::SecretHandle;
use prodrome_data::event::Hash;
use prodrome_data::literal::codec::{Constructor, Fields, Literal as _};
use prodrome_data::literal::{ProdromeError, Value};
use suzatary_base::reference::TodoRef;
use suzatary_memory::secretary::memory::FactId;
use suzatary_signatures::devices::{Platform, PushToken};
use suzatary_triage::mail::watch::WatchId;

/// Stored after an event's head.
const FORGET: Constructor = ("AskedForget", &["fact"]);
const RETRACT: Constructor = ("AskedRetract", &["node"]);
const CANCEL_WATCH: Constructor = ("AskedCancelWatch", &["watch"]);
const REGISTER: Constructor = ("AskedRegister", &["platform", "token"]);
const BUILD: Constructor = ("AskedBuild", &["todo"]);
const REPLACE: Constructor = ("AskedReplace", &["handle"]);

/// The effects a tab may ask of the box. A kind is added by a constructor of its own, never by a
/// field on one stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// Forget a fact the secretary remembered, and delete its words.
    Forget { fact: FactId },
    /// Retract a summary and every one above it, so they are asked again.
    Retract { node: Hash },
    /// Close a watch on expected mail.
    CancelWatch { watch: WatchId },
    /// Keep a push token for the asking actor, as the signing key of the ask registers it. A
    /// token is one register: asking again for one held changes nothing.
    Register {
        platform: Platform,
        token: PushToken,
    },
    /// File the card whose tap fires a coding session for a todo. The card carries the ask's
    /// name, so asking once files one card.
    Build { todo: TodoRef },
    /// File the card asking for a new value of a stored secret.
    Replace { handle: SecretHandle },
}

impl Ask {
    pub(super) fn body(&self) -> (Constructor, Vec<Value>) {
        match self {
            Ask::Forget { fact } => (FORGET, vec![fact.to_value()]),
            Ask::Retract { node } => (RETRACT, vec![node.to_value()]),
            Ask::CancelWatch { watch } => (CANCEL_WATCH, vec![watch.to_value()]),
            Ask::Register { platform, token } => {
                (REGISTER, vec![platform.to_value(), token.to_value()])
            }
            Ask::Build { todo } => (BUILD, vec![todo.to_value()]),
            Ask::Replace { handle } => (REPLACE, vec![handle.to_value()]),
        }
    }

    /// The ask one of the `Asked` constructors says, or `None` for another constructor.
    pub(super) fn of_fields(fields: Fields<'_>) -> Option<Result<Self, ProdromeError>> {
        Some(match fields.name() {
            "AskedForget" => fields.get("fact").map(|fact| Ask::Forget { fact }),
            "AskedRetract" => fields.get("node").map(|node| Ask::Retract { node }),
            "AskedCancelWatch" => fields.get("watch").map(|watch| Ask::CancelWatch { watch }),
            "AskedRegister" => fields.get("platform").and_then(|platform| {
                fields
                    .get("token")
                    .map(|token| Ask::Register { platform, token })
            }),
            "AskedBuild" => fields.get("todo").map(|todo| Ask::Build { todo }),
            "AskedReplace" => fields.get("handle").map(|handle| Ask::Replace { handle }),
            _ => return None,
        })
    }
}
