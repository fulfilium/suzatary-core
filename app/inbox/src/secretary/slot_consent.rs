use prodrome_data::literal::codec::Literal;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::slot::Slot;

/// One account's device-code consent for one slot's grant of its plugin table, whose card shows a
/// code. It prints as its slot's constructor.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub struct SlotConsent {
    #[literal(sum)]
    pub slot: Slot,
    /// The account to authorise.
    pub account: EmailAddress,
}
