//! The responses a proposal's state register records; the constructors below are a stored format.

use std::convert::Infallible;

use prodrome_data::literal::codec::{
    Constructor, Fields, Literal, Sum, headed_constructors, record,
};
use prodrome_data::literal::{Call, Datetime, ProdromeError, Value};

use crate::secretary::inbox::ProposalId;
use crate::secretary::phase::Phase;

/// A try that did not settle the proposal.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub enum Tried {
    /// Nothing was sent.
    NotSent { reason: String },
    /// The box lacks a grant the act needs.
    Lacks {
        lacking: suzatary_mail::mail::lacking::Lacking,
    },
    /// A tap again would meet the same refusal, so none is offered.
    Refused { reason: String },
    /// Part of the act left the box; a tap again finishes it without repeating that part.
    Unfinished {
        reason: String,
        /// An https page the box builds, never a model's.
        link: String,
    },
    /// A device-code flow was issued and ends by itself.
    #[literal(rename = "Started")]
    Running { began: String, expires_at: String },
    /// The box failed by a mistake of ours, so nobody is asked anything.
    Fault {
        /// In the words of the code, for who repairs it: no page prints it.
        reason: String,
        /// The build that failed; another build may not.
        version: String,
        /// The todo of the upkeep chain that holds the failure; `""` where none was written.
        noted: String,
    },
    /// The secretary could not write a refused change again, and the owner answers.
    Told {
        /// What did not happen and why, in the secretary's words.
        why: String,
        /// What the owner can do.
        instead: String,
    },
}

/// What a person reads of a fault of ours. It says that the fault is noted only of one that is.
#[must_use]
pub fn our_mistake(noted: &str) -> String {
    let happened = "This didn't work because of a mistake in the app.";
    if noted.is_empty() {
        happened.to_owned()
    } else {
        format!("{happened} It is noted, and you don't have to do anything.")
    }
}

impl Tried {
    /// Why nothing settled, in the card's words; `None` while a flow runs.
    #[must_use]
    pub fn said(&self) -> Option<String> {
        match self {
            Tried::NotSent { reason }
            | Tried::Refused { reason }
            | Tried::Unfinished { reason, .. } => Some(reason.clone()),
            Tried::Lacks { lacking } => Some(lacking.sentence()),
            Tried::Fault { noted, .. } => Some(our_mistake(noted)),
            Tried::Told { why, instead } => Some(format!("{why} {instead}")),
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
            | Tried::Lacks { .. }
            | Tried::Refused { .. }
            | Tried::Unfinished { .. }
            | Tried::Fault { .. }
            | Tried::Told { .. } => false,
        }
    }

    /// A tap that met `refused`: the box's no to what the card holds is met again by a second
    /// tap, so it is [`Tried::Refused`]; a failure of the box's own may pass, so it is
    /// [`Tried::NotSent`].
    #[must_use]
    pub fn of(refused: &suzatary_base::refusal::Refusal) -> Self {
        use suzatary_base::refusal::Status;
        let reason = refused.message().to_owned();
        match refused.status() {
            Status::BadRequest
            | Status::Forbidden
            | Status::NotFound
            | Status::Conflict
            | Status::UnprocessableEntity
            | Status::TooLarge
            | Status::Wipe => Tried::Refused { reason },
            Status::TooManyRequests
            | Status::UpgradeRequired
            | Status::OtherBuild
            | Status::Internal => Tried::NotSent { reason },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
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
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub enum Withdrawal {
    /// A later card replaces it; that card's line names which (`revises`).
    Superseded,
    NoLongerNeeded {
        /// In the withdrawer's words.
        why: String,
    },
    /// Seen done another way: in the box's records, or in a later mail the sweep's round read.
    DoneElsewhere { what: String },
    /// A card filed later asks the same, so that card is the question.
    Replaced {
        by: suzatary_base::reference::ProposalRef,
    },
    /// The box refused it, and the card `by` is the same request written again.
    WrittenAgain { by: ProposalId },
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
            return Tried::Lacks {
                lacking: lacking.clone(),
            }
            .into();
        }
        let reason = failed.to_string();
        match failed.delivery() {
            suzatary_mail::mail::send::Delivery::NotSent => Tried::NotSent { reason }.into(),
            suzatary_mail::mail::send::Delivery::Unknown => Performed::Unknown { reason },
        }
    }
}

/// What a reading finds and a store does not hold, as the reading prints it.
pub trait ReadFields {
    /// Its signature and values, in print order.
    fn body(&self) -> (Constructor, Vec<Value>);
}

/// A check as written holds nothing.
impl ReadFields for () {
    fn body(&self) -> (Constructor, Vec<Value>) {
        (CHECKED, Vec::new())
    }
}

/// A stored response is never a look's end: a reading says it, by the act that was asked.
impl ReadFields for Infallible {
    fn body(&self) -> (Constructor, Vec<Value>) {
        match *self {}
    }
}

const CHECKED: Constructor = ("Checked", &[]);
const DISMISSED: Constructor = ("Dismissed", &["reason"]);

/// What a try stores: the number of the try, then the fields of its kind.
const TRIES: &[Constructor] = headed_constructors!(head: ["attempt"], sums: [Tried::CONSTRUCTORS]);

/// One response; a check holds `C`, the send it checks once a reading finds it, and a look that
/// ended holds `L`, what its card says, which only a reading makes.
///
/// By hand: the derive refuses a variant that holds a type that names a parameter, and `Checked(C)`
/// is one. Its stored form is that of `Responded<()>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Responded<C = (), L = Infallible> {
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
    /// A look that ended, with its page or without.
    Looked(L),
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

impl<C, L> Responded<C, L> {
    #[must_use]
    pub fn phase(&self) -> Phase {
        match self {
            Responded::Tried { attempt, tried } => Phase::Trying {
                attempt: *attempt,
                running: matches!(tried, Tried::Running { .. }),
            },
            Responded::Done(Done::Sent { .. } | Done::Found { .. }) => Phase::Sent,
            Responded::Done(Done::Applied { .. }) => Phase::Applied,
            Responded::Done(Done::Acted { .. }) | Responded::Looked(_) => Phase::Acted,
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
                tried: Tried::Lacks { lacking },
                ..
            } => Some(lacking),
            Responded::Tried {
                tried:
                    Tried::NotSent { .. }
                    | Tried::Running { .. }
                    | Tried::Refused { .. }
                    | Tried::Unfinished { .. }
                    | Tried::Fault { .. }
                    | Tried::Told { .. },
                ..
            }
            | Responded::Done(_)
            | Responded::Looked(_)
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
                    | Tried::Lacks { .. }
                    | Tried::Running { .. }
                    | Tried::Refused { .. }
                    | Tried::Fault { .. }
                    | Tried::Told { .. },
                ..
            }
            | Responded::Done(_)
            | Responded::Looked(_)
            | Responded::Checked(_)
            | Responded::Dismissed { .. }
            | Responded::Withdrawn(_) => None,
        }
    }

    /// A try that settled nothing, so the card can still be performed or closed.
    #[must_use]
    pub fn performs(&self) -> bool {
        matches!(
            self,
            Responded::Tried {
                tried: Tried::NotSent { .. }
                    | Tried::Lacks { .. }
                    | Tried::Refused { .. }
                    | Tried::Unfinished { .. }
                    | Tried::Fault { .. }
                    | Tried::Told { .. },
                ..
            }
        )
    }
}

impl<C: ReadFields, L: ReadFields> Responded<C, L> {
    /// Its signature and values, in print order.
    #[must_use]
    pub fn body(&self) -> (Constructor, Vec<Value>) {
        match self {
            Responded::Tried { attempt, tried } => {
                let (_, values) = tried.arm();
                (
                    TRIES[tried.position()],
                    std::iter::once(attempt.to_value()).chain(values).collect(),
                )
            }
            Responded::Done(done) => done.arm(),
            Responded::Dismissed { reason } => (DISMISSED, vec![reason.to_value()]),
            Responded::Withdrawn(withdrawal) => withdrawal.arm(),
            Responded::Checked(check) => check.body(),
            Responded::Looked(look) => look.body(),
        }
    }
}

impl<C: ReadFields, L: ReadFields> std::fmt::Display for Responded<C, L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (signature, values) = self.body();
        f.write_str(&prodrome_data::literal::print_literal(&record(
            signature, values,
        )))
    }
}

impl Literal for Responded {
    const CONSTRUCTORS: &'static [Constructor] = headed_constructors!(
        head: [],
        sums: [TRIES, Done::CONSTRUCTORS, &[CHECKED, DISMISSED], Withdrawal::CONSTRUCTORS],
    );

    fn to_value(&self) -> Value {
        let (constructor, values) = self.arm();
        record(constructor, values)
    }

    fn from_value(value: Value) -> Result<Self, ProdromeError> {
        Self::from_arm(&mut prodrome_data::literal::codec::call(value)?)
    }
}

impl Sum for Responded {
    fn arm(&self) -> (Constructor, Vec<Value>) {
        self.body()
    }

    fn position(&self) -> usize {
        let dones = TRIES.len() + Done::CONSTRUCTORS.len();
        match self {
            Responded::Tried { tried, .. } => tried.position(),
            Responded::Done(done) => TRIES.len() + done.position(),
            Responded::Checked(()) => dones,
            Responded::Looked(never) => match *never {},
            Responded::Dismissed { .. } => dones + 1,
            Responded::Withdrawn(withdrawal) => dones + 2 + withdrawal.position(),
        }
    }

    fn from_arm(call: &mut Call) -> Result<Self, ProdromeError> {
        let called = call.name.clone();
        let named = |table: &[Constructor]| table.iter().any(|(name, _)| *name == called);
        if named(Done::CONSTRUCTORS) {
            return Done::from_arm(call).map(Responded::Done);
        }
        if named(Withdrawal::CONSTRUCTORS) {
            return Withdrawal::from_arm(call).map(Responded::Withdrawn);
        }
        let value = Value::Call(Call::new(
            call.name.clone(),
            std::mem::take(&mut call.fields),
        ));
        let mut fields = Fields::among(value, "Responded", Self::CONSTRUCTORS)?;
        match fields.name() {
            "Checked" => Ok(Responded::Checked(())),
            "Dismissed" => Ok(Responded::Dismissed {
                reason: fields.get("reason")?,
            }),
            _ => {
                let attempt = Some(fields.get::<u32>("attempt")?)
                    .filter(|n| *n >= 1)
                    .ok_or_else(|| {
                        ProdromeError::invalid(format!(
                            "{}.attempt must be 1 or more",
                            fields.name()
                        ))
                    })?;
                Ok(Responded::Tried {
                    attempt,
                    tried: Tried::from_arm(fields.call())?,
                })
            }
        }
    }
}
