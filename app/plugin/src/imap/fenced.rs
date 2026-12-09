use std::time::Duration;

use suzatary_health::health::plugin::Refusal;
use suzatary_mail::mail::account::MailAccount;
use suzatary_mail::mail::idle::Wake;
use suzatary_mail::mail::imap::{Criteria, INBOX, Selected};
use suzatary_services::plugin::{self, Admitted, Grant};
use suzatary_triage::mail::junk::Listed;

use super::{Opens, Peeked, Reading, SessionError};
use crate::{Ask, Credential, Received};

/// The server folder a declared leaf is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Server {
    /// The server's inbox, which it names `INBOX` in any case (RFC 3501 §5.1).
    Inbox,
    Folder(String),
}

impl Server {
    fn named(folder: &str) -> Self {
        if folder.eq_ignore_ascii_case(INBOX) {
            Self::Inbox
        } else {
            Self::Folder(folder.to_owned())
        }
    }

    fn lists(&self, name: &str) -> bool {
        match self {
            Self::Inbox => name.eq_ignore_ascii_case(INBOX),
            Self::Folder(folder) => folder == name,
        }
    }
}

/// Each declared leaf with the server folder it is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaves(Vec<(String, Server)>);

impl Leaves {
    #[must_use]
    pub fn new<'a>(served: impl IntoIterator<Item = (&'a String, &'a String)>) -> Self {
        Self(
            served
                .into_iter()
                .map(|(leaf, folder)| (leaf.clone(), Server::named(folder)))
                .collect(),
        )
    }
}

/// The folders a call may list and examine, and the names the plugin sees them by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fence {
    /// A pull of the account's mail sees the folders it declares, each under its leaf name, and
    /// no other.
    Declared(Leaves),
    /// The junk sweep reads the server's junk folder, which an account need not declare.
    Junk,
}

impl Fence {
    /// The fence of a call that answers `ask` for `account`.
    #[must_use]
    pub fn of(ask: &Ask, account: &MailAccount) -> Self {
        match ask {
            Ask::Routine(_) | Ask::Older(_) => {
                Self::Declared(Leaves::new(account.served_folders()))
            }
            Ask::Junk => Self::Junk,
        }
    }

    /// `listed` as the plugin sees it, with the server's name for it, when the fence admits it.
    fn admits(&self, listed: Listed) -> Option<(Listed, String)> {
        match self {
            Self::Declared(Leaves(declared)) => {
                let (leaf, _) = declared
                    .iter()
                    .find(|(_, server)| server.lists(&listed.name))?;
                Some((
                    Listed {
                        name: leaf.clone(),
                        junk: listed.junk,
                    },
                    listed.name,
                ))
            }
            Self::Junk => listed.junk.then(|| (listed.clone(), listed.name)),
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
        Ok((listed.into_iter())
            .filter_map(|listed| self.fence.admits(listed))
            .map(|(seen, _)| seen)
            .collect())
    }

    fn examine(&mut self, folder: &str) -> Result<Selected, SessionError> {
        let listed = self.inner.list()?;
        let Some((_, server)) = (listed.into_iter())
            .filter_map(|listed| self.fence.admits(listed))
            .find(|(seen, _)| seen.name == folder)
        else {
            return Err(SessionError::Refused {
                what: format!("EXAMINE {folder}"),
                why: "the account does not declare this folder".to_owned(),
            });
        };
        self.inner.examine(&server)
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
