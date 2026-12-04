use std::io::{Read, Write};

use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::CredentialName;
use suzatary_mail::mail::imap::{Criteria, ImapError, MarksSeen, Owed, Reads, Selected};

use super::{Connected, Session, SessionError};

/// A session that may also push `\Seen`: the routine pull's one write, for mail read on this box.
/// Only built-in code holds one. It is made by its own sign-in, which like a session's takes a
/// connection a grant admitted a read on, and nothing turns a [`Session`] into a `Marking`, so a
/// holder of a session cannot gain the write.
pub struct Marking<S: Read + Write>(Session<S>);

impl<S: Read + Write> Marking<S> {
    pub fn sign_in<E>(
        connected: Connected<S>,
        user: &str,
        resolve: impl FnOnce(&CredentialName) -> Result<Option<Secret>, E>,
    ) -> Result<Self, SessionError> {
        Session::sign_in(connected, user, resolve).map(Self)
    }

    pub fn logout(self) -> Result<(), SessionError> {
        self.0.logout()
    }
}

impl<S: Read + Write> super::Heard for Marking<S> {
    fn received(&self) -> &crate::Received {
        self.0.received()
    }
}

impl<S: Read + Write> MarksSeen for Marking<S> {
    fn mark_seen(&mut self, owed: &Owed) -> Result<(), ImapError> {
        let uids: Vec<u32> = owed.uids.iter().copied().collect();
        Ok(self.0.store_seen(&owed.folder, &owed.generation, &uids)?)
    }
}

impl<S: Read + Write> Reads for Marking<S> {
    fn list(&mut self) -> Result<Vec<String>, ImapError> {
        Reads::list(&mut self.0)
    }

    fn examine(&mut self, folder: &str) -> Result<Selected, ImapError> {
        Reads::examine(&mut self.0, folder)
    }

    fn search(&mut self, criteria: &Criteria) -> Result<Vec<u32>, ImapError> {
        Reads::search(&mut self.0, criteria)
    }

    fn fetch_peek(&mut self, uid: u32) -> Result<Option<Vec<u8>>, ImapError> {
        Reads::fetch_peek(&mut self.0, uid)
    }
}
