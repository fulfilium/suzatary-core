use std::io::{Read, Write};
use std::time::Duration;

use suzatary_health::health::plugin::Refusal;
use suzatary_mail::mail::idle::Wake;
use suzatary_mail::mail::imap::{Criteria, Selected};
use suzatary_services::plugin::{self, Admitted, Grant};
use suzatary_triage::mail::junk::Listed;

use super::{Peek, Peeked, Session, SessionError};
use crate::{Credential, Received};

/// A [`Session`] without its stream, which a plugin's call holds in its resource table.
pub trait Reading: Send {
    fn list(&mut self) -> Result<Vec<Listed>, SessionError>;
    fn examine(&mut self, folder: &str) -> Result<Selected, SessionError>;
    fn search(&mut self, criteria: &Criteria) -> Result<Vec<u32>, SessionError>;
    /// Whole messages, with `BODY.PEEK`.
    fn fetch_peek(&mut self, uids: &[u32]) -> Result<Vec<Peeked>, SessionError>;
    fn idle(&mut self, renew_after: Duration) -> Result<Wake, SessionError>;
    /// Every literal this session has read.
    fn received(&self) -> &Received;
}

impl<T: Reading + ?Sized> Reading for Box<T> {
    fn list(&mut self) -> Result<Vec<Listed>, SessionError> {
        (**self).list()
    }

    fn examine(&mut self, folder: &str) -> Result<Selected, SessionError> {
        (**self).examine(folder)
    }

    fn search(&mut self, criteria: &Criteria) -> Result<Vec<u32>, SessionError> {
        (**self).search(criteria)
    }

    fn fetch_peek(&mut self, uids: &[u32]) -> Result<Vec<Peeked>, SessionError> {
        (**self).fetch_peek(uids)
    }

    fn idle(&mut self, renew_after: Duration) -> Result<Wake, SessionError> {
        (**self).idle(renew_after)
    }

    fn received(&self) -> &Received {
        (**self).received()
    }
}

/// A session that records what it reads, for the provenance law.
pub trait Heard {
    /// Every literal this session has read.
    fn received(&self) -> &Received;
}

impl<S: Read + Write> Heard for Session<S> {
    fn received(&self) -> &Received {
        Session::received(self)
    }
}

/// How a mailbox plugin's `open` gets a session: the deployment's table of accounts, which knows
/// each server's reach, its trust and the user to sign in as. The grant it is given decides
/// whether a read is admitted there, and [`super::Endpoint::connect`] asks it before anything
/// connects. `credential` is the host's reading of the admitted grant ([`crate::credential`]),
/// for [`Session::sign_in`].
pub trait Opens: Send + Sync {
    fn open(
        &self,
        grant: &Grant,
        credential: &dyn Fn(&Admitted<plugin::Reads>) -> Result<Credential, Refusal>,
    ) -> Result<Box<dyn Reading>, SessionError>;
}

impl<S: Read + Write + imap::extensions::idle::SetReadTimeout + Send + 'static> Reading
    for Session<S>
{
    fn list(&mut self) -> Result<Vec<Listed>, SessionError> {
        Session::list(self)
    }

    fn examine(&mut self, folder: &str) -> Result<Selected, SessionError> {
        Session::examine(self, folder)
    }

    fn search(&mut self, criteria: &Criteria) -> Result<Vec<u32>, SessionError> {
        Session::search(self, criteria)
    }

    fn fetch_peek(&mut self, uids: &[u32]) -> Result<Vec<Peeked>, SessionError> {
        Session::fetch_peek(self, uids, Peek::Message)
    }

    fn idle(&mut self, renew_after: Duration) -> Result<Wake, SessionError> {
        Session::idle(self, renew_after)
    }

    fn received(&self) -> &Received {
        Session::received(self)
    }
}
