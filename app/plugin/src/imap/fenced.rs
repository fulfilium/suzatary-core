use std::collections::BTreeSet;
use std::time::Duration;

use suzatary_health::health::plugin::Refusal;
use suzatary_mail::mail::idle::Wake;
use suzatary_mail::mail::imap::{Criteria, Selected};
use suzatary_services::plugin::{self, Admitted, Grant};
use suzatary_triage::mail::junk::Listed;

use super::{Opens, Peeked, Reading, SessionError};
use crate::{Ask, Credential, Received};

/// The folders a call may list and examine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fence {
    /// A pull of the account's mail sees the folders it declares, and no other.
    Declared(BTreeSet<String>),
    /// The junk sweep reads the server's junk folder, which an account need not declare.
    Junk,
}

impl Fence {
    /// The fence of a call that answers `ask` for an account declaring `declared`.
    pub fn of<'a>(ask: &Ask, declared: impl IntoIterator<Item = &'a String>) -> Self {
        match ask {
            Ask::Routine(_) | Ask::Older(_) => {
                Self::Declared(declared.into_iter().cloned().collect())
            }
            Ask::Junk => Self::Junk,
        }
    }

    fn admits(&self, listed: &Listed) -> bool {
        match self {
            Self::Declared(names) => names.contains(&listed.name),
            Self::Junk => listed.junk,
        }
    }
}

/// `T` as a plugin may reach it: a session lists and examines only what its [`Fence`] admits, and
/// a source of sessions opens only fenced ones.
pub struct Fenced<T> {
    inner: T,
    fence: Fence,
}

impl<T> Fenced<T> {
    pub fn new(inner: T, fence: Fence) -> Self {
        Self { inner, fence }
    }
}

impl<T: Opens> Opens for Fenced<T> {
    fn open(
        &self,
        grant: &Grant,
        credential: &dyn Fn(&Admitted<plugin::Reads>) -> Result<Credential, Refusal>,
    ) -> Result<Box<dyn Reading>, SessionError> {
        let session = self.inner.open(grant, credential)?;
        Ok(Box::new(Fenced::new(session, self.fence.clone())))
    }
}

impl<T: Reading> Reading for Fenced<T> {
    fn list(&mut self) -> Result<Vec<Listed>, SessionError> {
        let listed = self.inner.list()?;
        Ok(listed
            .into_iter()
            .filter(|listed| self.fence.admits(listed))
            .collect())
    }

    fn examine(&mut self, folder: &str) -> Result<Selected, SessionError> {
        if !self.list()?.iter().any(|listed| listed.name == folder) {
            return Err(SessionError::Refused {
                what: format!("EXAMINE {folder}"),
                why: "the account does not declare this folder".to_owned(),
            });
        }
        self.inner.examine(folder)
    }

    fn search(&mut self, criteria: &Criteria) -> Result<Vec<u32>, SessionError> {
        self.inner.search(criteria)
    }

    fn fetch_peek(&mut self, uids: &[u32]) -> Result<Vec<Peeked>, SessionError> {
        self.inner.fetch_peek(uids)
    }

    fn idle(&mut self, renew_after: Duration) -> Result<Wake, SessionError> {
        self.inner.idle(renew_after)
    }

    fn received(&self) -> &Received {
        self.inner.received()
    }
}
