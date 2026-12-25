//! Why a connection's check failed, as a class the box can act on, and the one fix each class
//! has.
//!
//! A class is parsed once, where the failure is observed (a fetch's status, the host's refusal,
//! a sync's sign-in, a model's refused credential), and stored with it; nothing reads a failure's
//! words to learn its class again.

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::health::plugin::Refusal;

/// What a failed check came to, as the box classifies it.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, FromJson, TS,
)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename = "FailureClass")]
pub enum Failure {
    /// The service refused the link it was given: it was rotated or revoked.
    Revoked {
        /// What the service answered.
        status: Revocation,
    },
    /// The account's sign-in is missing or lapsed.
    NeedsLogin,
    /// An administrator of the account's organisation must approve the app: no sign-in of the
    /// owner's and no retry mends it.
    NeedsAdministrator,
    /// A secret it reads is stored nowhere on this box.
    Unresolved,
    /// The model refused its key or token.
    KeyRefused,
    /// The model's account is under a limit, which ends by itself.
    Limited(crate::health::Limited),
    /// The value stored for its link is not one the box sends: not a URL it reads, or one in
    /// the clear. Nothing was sent, so no service answered.
    Unusable,
    /// Its address could not be reached: the request never left, no answer came before the
    /// deadline, or the answer was lost on the way.
    Unreachable,
    /// A device reached the box and says it holds answers it could not finish: no tap of the
    /// owner's mends it, and the bound it may hold them for is the kind's.
    Held {
        /// The worst of what it holds.
        what: Held,
    },
    /// Anything else: an outage, a timeout, an answer the box could not store.
    Unclassified,
}

/// What a device holds, by how soon it is a fault: its report names the worst it holds.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, FromJson, TS,
)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "DeviceHeld")]
pub enum Held {
    /// The core refused to spell an answer: a bug, so a fault at once.
    Spelling,
    /// An answer could not be made into an object.
    Unmade,
    /// An answer made, or signed, and not yet handed over.
    Unsent,
}

impl Held {
    /// How long a device may hold it before it is a fault: the device reached the box to say so,
    /// so a missing signal is not the cause.
    #[must_use]
    pub const fn bound(self) -> chrono::Duration {
        match self {
            Held::Spelling => chrono::Duration::zero(),
            Held::Unmade => chrono::Duration::minutes(10),
            Held::Unsent => chrono::Duration::minutes(30),
        }
    }
}

/// The statuses a service refuses a link with.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, FromJson, TS,
)]
#[serde(rename_all = "snake_case")]
pub enum Revocation {
    /// 401.
    Unauthorized,
    /// 403.
    Forbidden,
    /// 404.
    NotFound,
}

impl Revocation {
    /// The status, as the service sent it.
    #[must_use]
    pub const fn status(self) -> u16 {
        match self {
            Revocation::Unauthorized => 401,
            Revocation::Forbidden => 403,
            Revocation::NotFound => 404,
        }
    }
}

/// What the owner can do about a failure: exactly one per class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remedy {
    /// Store a secret again, from a Secret card.
    Secret,
    /// Sign the account in again, from an Auth card.
    Auth,
    /// Only an administrator of the account's organisation mends it: no tap and no retry does.
    Administrator,
    /// Nothing a tap mends: the next run tries again.
    Retry,
}

impl From<suzatary_mail::mail::fault::Fault> for Failure {
    fn from(fault: suzatary_mail::mail::fault::Fault) -> Self {
        use suzatary_mail::mail::fault::Fault;
        match fault {
            Fault::NeedsLogin => Failure::NeedsLogin,
            Fault::NeedsAdministrator => Failure::NeedsAdministrator,
            Fault::Unresolved => Failure::Unresolved,
            Fault::Unreachable => Failure::Unreachable,
            Fault::Unclassified => Failure::Unclassified,
        }
    }
}

impl From<&Refusal> for suzatary_mail::mail::fault::Fault {
    fn from(refusal: &Refusal) -> Self {
        use suzatary_mail::mail::fault::Fault;
        match refusal {
            Refusal::GrantLacksParts { .. } | Refusal::SignInNeeded(_) => Fault::NeedsLogin,
            Refusal::NeedsAdministrator { .. } => Fault::NeedsAdministrator,
            Refusal::CredentialUnset(_) => Fault::Unresolved,
            Refusal::Unreachable | Refusal::TimedOut | Refusal::Lost => Fault::Unreachable,
            Refusal::BadUrl(_)
            | Refusal::OriginNotAllowed(_)
            | Refusal::CredentialNotDeclared(_)
            | Refusal::CredentialUnavailable(_)
            | Refusal::CredentialNotAUrl(_)
            | Refusal::InTheClear(_)
            | Refusal::Echoed(_)
            | Refusal::PathNotAllowed(_)
            | Refusal::HeaderNotDeclared(_)
            | Refusal::HeaderTwice(_)
            | Refusal::BadHeaderValue(_)
            | Refusal::GrantNotDeclared(_)
            | Refusal::GrantNotForReading(_)
            | Refusal::GrantNotForSending(_)
            | Refusal::GrantNotReaching(_)
            | Refusal::GrantNoBearer(_)
            | Refusal::SignInFailed { .. }
            | Refusal::TooManyRequests
            | Refusal::BodyTooLarge
            | Refusal::TooManyFetches => Fault::Unclassified,
        }
    }
}

impl Failure {
    /// The class of a fetch answered with `status` that was not stored.
    #[must_use]
    pub const fn of_status(status: u16) -> Self {
        match status {
            401 => Failure::Revoked {
                status: Revocation::Unauthorized,
            },
            403 => Failure::Revoked {
                status: Revocation::Forbidden,
            },
            404 => Failure::Revoked {
                status: Revocation::NotFound,
            },
            _ => Failure::Unclassified,
        }
    }

    /// The class of a fetch the host refused to send or to hand back.
    #[must_use]
    pub fn of_refusal(refusal: &Refusal) -> Self {
        match refusal {
            Refusal::CredentialNotAUrl(_) | Refusal::InTheClear(_) => Failure::Unusable,
            other => suzatary_mail::mail::fault::Fault::from(other).into(),
        }
    }

    /// How long a source may fail with this class, no success between, before it needs
    /// attention: [`crate::health::stalled_after`], and a device's own bound for what it holds.
    #[must_use]
    pub fn stalled_after(self) -> chrono::Duration {
        match self {
            Failure::Held { what } => what.bound(),
            Failure::Revoked { .. }
            | Failure::NeedsLogin
            | Failure::NeedsAdministrator
            | Failure::Unresolved
            | Failure::KeyRefused
            | Failure::Limited(_)
            | Failure::Unusable
            | Failure::Unreachable
            | Failure::Unclassified => crate::health::stalled_after(),
        }
    }

    /// Its one fix.
    #[must_use]
    pub const fn remedy(self) -> Remedy {
        match self {
            Failure::Revoked { .. }
            | Failure::Unresolved
            | Failure::KeyRefused
            | Failure::Unusable => Remedy::Secret,
            Failure::NeedsLogin => Remedy::Auth,
            Failure::NeedsAdministrator => Remedy::Administrator,
            Failure::Limited(_)
            | Failure::Held { .. }
            | Failure::Unreachable
            | Failure::Unclassified => Remedy::Retry,
        }
    }

    /// Every class, each revocation once: what a law ranges over.
    pub const ALL: [Failure; 14] = [
        Failure::Revoked {
            status: Revocation::Unauthorized,
        },
        Failure::Revoked {
            status: Revocation::Forbidden,
        },
        Failure::Revoked {
            status: Revocation::NotFound,
        },
        Failure::NeedsLogin,
        Failure::NeedsAdministrator,
        Failure::Unresolved,
        Failure::KeyRefused,
        Failure::Limited(crate::health::Limited {
            limit: crate::health::Limit::Usage,
            until: suzatary_base::stamp::Stamp(chrono::DateTime::UNIX_EPOCH.naive_utc()),
        }),
        Failure::Unusable,
        Failure::Held {
            what: Held::Spelling,
        },
        Failure::Held { what: Held::Unmade },
        Failure::Held { what: Held::Unsent },
        Failure::Unreachable,
        Failure::Unclassified,
    ];
}
