//! A server's INBOX and the maildir it is pulled into, both in memory: the reference
//! implementation mail-in's suite is read against.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use super::fault::Fault;
use super::imap::{
    Criteria, INBOX, ImapError, Maildir, MarksSeen, Owed, Pull, Reads, Selected, SyncState, pull,
    settle,
};
use super::puller::{Puller, Unpulled};

/// One account's server and maildir; clones share the maildir, so a mailroom whose server
/// changed pulls into the same files.
#[derive(Debug, Clone, Default)]
pub struct Mailroom {
    server: Server,
    maildir: Rc<Held>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Server {
    /// It holds these messages in its INBOX, oldest first.
    Holding(Vec<Vec<u8>>),
    Unreachable,
}

impl Default for Server {
    fn default() -> Self {
        Server::Holding(Vec::new())
    }
}

/// The maildir's files by name, a read flag in the name as on disk, and the sync state its
/// pulls keep.
#[derive(Debug, Default)]
struct Held {
    files: RefCell<BTreeMap<String, Vec<u8>>>,
    state: RefCell<SyncState>,
}

impl Mailroom {
    /// The same maildir, its server now `server`.
    #[must_use]
    pub fn serving(&self, server: Server) -> Self {
        Self {
            server,
            maildir: Rc::clone(&self.maildir),
        }
    }

    /// Every message in the maildir, by file name.
    #[must_use]
    pub fn landed(&self) -> Vec<Vec<u8>> {
        self.maildir.files.borrow().values().cloned().collect()
    }
}

impl Puller for Mailroom {
    fn pull(&self, since: chrono::NaiveDate) -> Result<String, Unpulled> {
        let messages = match &self.server {
            Server::Holding(messages) => messages,
            Server::Unreachable => {
                return Err(Unpulled {
                    class: Fault::Unreachable,
                    said: "the server cannot be reached".to_owned(),
                });
            }
        };
        let state = self.maildir.state.borrow().clone();
        let mut inbox = Inbox(messages);
        let pulled = pull(
            &mut inbox,
            self.maildir.as_ref(),
            state,
            &Pull::Window {
                folder: INBOX.to_owned(),
                since,
            },
        )?;
        *self.maildir.state.borrow_mut() = settle(&mut inbox, &pulled.owed, pulled.state)?;
        Ok(format!("{} new", pulled.fetched))
    }
}

/// The server's INBOX as a session: UID `n` is the `n`th message, in one generation.
struct Inbox<'a>(&'a [Vec<u8>]);

impl Inbox<'_> {
    fn numbered(&self) -> impl Iterator<Item = (u32, &Vec<u8>)> {
        (1..).zip(self.0)
    }
}

impl Reads for Inbox<'_> {
    fn list(&mut self) -> Result<Vec<String>, ImapError> {
        Ok(vec![INBOX.to_owned()])
    }

    fn examine(&mut self, _folder: &str) -> Result<Selected, ImapError> {
        Ok(Selected {
            uidvalidity: "1".to_owned(),
        })
    }

    fn search(&mut self, _criteria: &Criteria) -> Result<Vec<u32>, ImapError> {
        Ok(self.numbered().map(|(uid, _)| uid).collect())
    }

    fn fetch_peek(&mut self, uid: u32) -> Result<Option<Vec<u8>>, ImapError> {
        Ok(self
            .numbered()
            .find(|(at, _)| *at == uid)
            .map(|(_, message)| message.clone()))
    }
}

impl MarksSeen for Inbox<'_> {
    fn mark_seen(&mut self, _owed: &Owed) -> Result<(), ImapError> {
        Ok(())
    }
}

impl Maildir for Held {
    fn write(&self, name: &str, _unread: bool, raw: &[u8]) -> Result<(), ImapError> {
        self.files
            .borrow_mut()
            .insert(name.to_owned(), raw.to_vec());
        Ok(())
    }

    fn file_names(&self) -> Result<Vec<String>, ImapError> {
        Ok(self.files.borrow().keys().cloned().collect())
    }
}
