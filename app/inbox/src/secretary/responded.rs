//! The responses a proposal's state register records; the constructors below are a stored format.

use prodrome_data::literal::{Datetime, Value};

use crate::secretary::phase::Phase;
use prodrome_data::literal::codec::{Constructor, Literal as _, record};

/// A try that did not settle the proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tried {
    /// Nothing was sent.
    NotSent { reason: String },
    /// The box lacks a grant the act needs.
    Lacks(suzatary_mail::mail::lacking::Lacking),
    /// A tap again would meet the same refusal, so none is offered.
    Refused { reason: String },
    /// Part of the act left the box; a tap again finishes it without repeating that part.
    Unfinished {
        reason: String,
        /// An https page the box builds, never a model's.
        link: String,
    },
    /// A device-code flow was issued and ends by itself.
    Running { began: String, expires_at: String },
}

impl Tried {
    /// Why nothing settled, in the card's words; `None` while a flow runs.
    #[must_use]
    pub fn said(&self) -> Option<String> {
        match self {
            Tried::NotSent { reason }
            | Tried::Refused { reason }
            | Tried::Unfinished { reason, .. } => Some(reason.clone()),
            Tried::Lacks(lacking) => Some(lacking.sentence()),
            Tried::Running { .. } => None,
        }
    }

    /// A flow past its code's expiry; an unparsable expiry is never past, so the box refuses
    /// "already running" rather than admit a claim it cannot check.
    #[must_use]
    pub fn stale(&self, now: Datetime) -> bool {
        match self {
            Tried::Running { expires_at, .. } => prodrome_data::instant::parse_iso(expires_at)
                .is_ok_and(|at| prodrome_data::instant::instant_of(now) > at),
            Tried::NotSent { .. }
            | Tried::Lacks(_)
            | Tried::Refused { .. }
            | Tried::Unfinished { .. } => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    Sent {
        /// The envelope's addresses.
        recipients: Vec<String>,
        /// The `Message-Id` this box minted.
        message_id: String,
    },
    /// The changeset's acts are on the chain.
    Applied {
        /// In the order the acts were made.
        objects: Vec<String>,
        chain: String,
    },
    /// The box's act ran to completion.
    Acted { what: String },
    /// It may have happened, so it is never performed again.
    MayHaveGone { reason: String },
    /// The executor found the effect already in the sink's input, and performed nothing.
    Found {
        /// The reference that found it: a `mail:<hash>` for a message in Sent.
        reference: String,
    },
}

/// Why a card was taken back before anyone answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Withdrawal {
    /// A later card replaces it; that card's line names which (`revises`).
    Superseded,
    NoLongerNeeded {
        /// In the withdrawer's words.
        why: String,
    },
    /// The box saw it done another way.
    DoneElsewhere { what: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Performed {
    Tried(Tried),
    Done(Done),
    /// The transport lost the answer of a send, so it may have gone. Nothing is recorded: the
    /// executor reads the account's Sent before it performs the card again.
    Unknown {
        reason: String,
    },
}

impl From<Tried> for Performed {
    fn from(tried: Tried) -> Self {
        Performed::Tried(tried)
    }
}

impl From<Done> for Performed {
    fn from(done: Done) -> Self {
        Performed::Done(done)
    }
}

impl Performed {
    /// A failed send, by what its transport knew.
    #[must_use]
    pub fn of_send(failed: &suzatary_mail::mail::send::SendError) -> Self {
        if let suzatary_mail::mail::send::SendError::Ungranted(lacking) = failed {
            return Tried::Lacks(lacking.clone()).into();
        }
        let reason = failed.to_string();
        match failed.delivery() {
            suzatary_mail::mail::send::Delivery::NotSent => Tried::NotSent { reason }.into(),
            suzatary_mail::mail::send::Delivery::Unknown => Performed::Unknown { reason },
        }
    }
}

pub trait CheckFields {
    /// Its signature and values, in print order.
    fn body(&self) -> (Constructor, Vec<Value>);
}

/// A check as written holds nothing.
impl CheckFields for () {
    fn body(&self) -> (Constructor, Vec<Value>) {
        (CHECKED, Vec::new())
    }
}

/// Stored after an event's head.
pub(crate) const NOT_SENT: Constructor = ("NotSent", &["attempt", "reason"]);
pub(crate) const LACKS: Constructor = ("Lacks", &["attempt", "lacking"]);
pub(crate) const REFUSED: Constructor = ("Refused", &["attempt", "reason"]);
pub(crate) const UNFINISHED: Constructor = ("Unfinished", &["attempt", "reason", "link"]);
/// Stored for [`Tried::Running`].
pub(crate) const STARTED: Constructor = ("Started", &["attempt", "began", "expires_at"]);
pub const SENT: Constructor = ("Sent", &["recipients", "message_id"]);
pub(crate) const APPLIED: Constructor = ("Applied", &["objects", "chain"]);
pub(crate) const ACTED: Constructor = ("Acted", &["what"]);
pub(crate) const MAY_HAVE_GONE: Constructor = ("MayHaveGone", &["reason"]);
pub(crate) const FOUND: Constructor = ("Found", &["reference"]);
/// Stored, as written.
pub(crate) const CHECKED: Constructor = ("Checked", &[]);
pub(crate) const DISMISSED: Constructor = ("Dismissed", &["reason"]);
pub(crate) const SUPERSEDED: Constructor = ("Superseded", &[]);
pub(crate) const NO_LONGER_NEEDED: Constructor = ("NoLongerNeeded", &["why"]);
pub(crate) const DONE_ELSEWHERE: Constructor = ("DoneElsewhere", &["what"]);

/// One response; a check holds `C`, the send it checks once a reading finds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Responded<C = ()> {
    Tried {
        /// One for the first try.
        attempt: u32,
        tried: Tried,
    },
    Done(Done),
    /// The owner checked a send that may have gone.
    Checked(C),
    Dismissed {
        /// The owner's words, verbatim.
        reason: String,
    },
    Withdrawn(Withdrawal),
}

impl Responded {
    /// The response `performed` is recorded as; none for an outcome that is not yet known.
    #[must_use]
    pub fn performed(performed: Performed, attempt: u32) -> Option<Self> {
        match performed {
            Performed::Tried(tried) => Some(Responded::Tried { attempt, tried }),
            Performed::Done(done) => Some(Responded::Done(done)),
            Performed::Unknown { .. } => None,
        }
    }
}

impl<C> Responded<C> {
    #[must_use]
    pub fn phase(&self) -> Phase {
        match self {
            Responded::Tried { attempt, tried } => Phase::Trying {
                attempt: *attempt,
                running: matches!(tried, Tried::Running { .. }),
            },
            Responded::Done(Done::Sent { .. } | Done::Found { .. }) => Phase::Sent,
            Responded::Done(Done::Applied { .. }) => Phase::Applied,
            Responded::Done(Done::Acted { .. }) => Phase::Acted,
            Responded::Done(Done::MayHaveGone { .. }) => Phase::MayHaveGone,
            Responded::Checked(_) => Phase::Checked,
            Responded::Dismissed { .. } => Phase::Dismissed,
            Responded::Withdrawn(_) => Phase::Withdrawn,
        }
    }

    #[must_use]
    pub fn lacking(&self) -> Option<&suzatary_mail::mail::lacking::Lacking> {
        match self {
            Responded::Tried {
                tried: Tried::Lacks(lacking),
                ..
            } => Some(lacking),
            Responded::Tried {
                tried:
                    Tried::NotSent { .. }
                    | Tried::Running { .. }
                    | Tried::Refused { .. }
                    | Tried::Unfinished { .. },
                ..
            }
            | Responded::Done(_)
            | Responded::Checked(_)
            | Responded::Dismissed { .. }
            | Responded::Withdrawn(_) => None,
        }
    }

    #[must_use]
    pub fn unfinished(&self) -> Option<&str> {
        match self {
            Responded::Tried {
                tried: Tried::Unfinished { link, .. },
                ..
            } => Some(link),
            Responded::Tried {
                tried:
                    Tried::NotSent { .. }
                    | Tried::Lacks(_)
                    | Tried::Running { .. }
                    | Tried::Refused { .. },
                ..
            }
            | Responded::Done(_)
            | Responded::Checked(_)
            | Responded::Dismissed { .. }
            | Responded::Withdrawn(_) => None,
        }
    }

    /// A try that sent nothing, which a tap performs again.
    #[must_use]
    pub fn performs(&self) -> bool {
        matches!(
            self,
            Responded::Tried {
                tried: Tried::NotSent { .. }
                    | Tried::Lacks(_)
                    | Tried::Refused { .. }
                    | Tried::Unfinished { .. },
                ..
            }
        )
    }
}

impl<C: CheckFields> Responded<C> {
    /// Its signature and values, in print order.
    #[must_use]
    pub fn body(&self) -> (Constructor, Vec<Value>) {
        match self {
            Responded::Tried {
                attempt,
                tried: Tried::NotSent { reason },
            } => (NOT_SENT, vec![attempt.to_value(), reason.to_value()]),
            Responded::Tried {
                attempt,
                tried: Tried::Lacks(lacking),
            } => (LACKS, vec![attempt.to_value(), lacking.to_value()]),
            Responded::Tried {
                attempt,
                tried: Tried::Refused { reason },
            } => (REFUSED, vec![attempt.to_value(), reason.to_value()]),
            Responded::Tried {
                attempt,
                tried: Tried::Unfinished { reason, link },
            } => (
                UNFINISHED,
                vec![attempt.to_value(), reason.to_value(), link.to_value()],
            ),
            Responded::Tried {
                attempt,
                tried: Tried::Running { began, expires_at },
            } => (
                STARTED,
                vec![attempt.to_value(), began.to_value(), expires_at.to_value()],
            ),
            Responded::Done(Done::Sent {
                recipients,
                message_id,
            }) => (SENT, vec![recipients.to_value(), message_id.to_value()]),
            Responded::Done(Done::Applied { objects, chain }) => {
                (APPLIED, vec![objects.to_value(), chain.to_value()])
            }
            Responded::Done(Done::Acted { what }) => (ACTED, vec![what.to_value()]),
            Responded::Done(Done::MayHaveGone { reason }) => {
                (MAY_HAVE_GONE, vec![reason.to_value()])
            }
            Responded::Done(Done::Found { reference }) => (FOUND, vec![reference.to_value()]),
            Responded::Dismissed { reason } => (DISMISSED, vec![reason.to_value()]),
            Responded::Withdrawn(Withdrawal::Superseded) => (SUPERSEDED, Vec::new()),
            Responded::Withdrawn(Withdrawal::NoLongerNeeded { why }) => {
                (NO_LONGER_NEEDED, vec![why.to_value()])
            }
            Responded::Withdrawn(Withdrawal::DoneElsewhere { what }) => {
                (DONE_ELSEWHERE, vec![what.to_value()])
            }
            Responded::Checked(check) => check.body(),
        }
    }
}

impl<C: CheckFields> std::fmt::Display for Responded<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (signature, values) = self.body();
        f.write_str(&prodrome_data::literal::print_literal(&record(
            signature, values,
        )))
    }
}
