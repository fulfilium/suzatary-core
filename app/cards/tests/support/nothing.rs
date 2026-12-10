//! The inert pushes and sign-in consents: test support, never production.

use crate::notify::{Delivered, Notify, NotifyError, Push};
use suzatary_base::capability::Nothing;
use suzatary_inbox::secretary::responded;

impl Notify for Nothing {
    fn push(&self, _message: &Push) -> Result<Delivered, NotifyError> {
        Err(NotifyError::Unreachable("nothing is pushed".into()))
    }
}

impl crate::secretary::consent::Consents for Nothing {
    fn begin_grant(
        &self,
        _: &suzatary_inbox::secretary::inbox::ProposalId,
        _: &str,
        _: &suzatary_mail::mail::address::EmailAddress,
        _: &prodrome_data::event::Actor,
        _: suzatary_base::capability::Datetime,
    ) -> responded::Performed {
        responded::Performed::Tried(responded::Tried::NotSent {
            reason: "nothing opens a sign-in here".to_owned(),
        })
    }
}
