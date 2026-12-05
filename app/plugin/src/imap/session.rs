use std::io::{Read, Write};
use std::time::Duration;

use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::CredentialName;
use suzatary_mail::mail::idle::Wake;
use suzatary_mail::mail::imap::{Criteria, ImapError, Reads, Selected};
use suzatary_triage::mail::junk::Listed;

use super::{Connected, SessionError};
use crate::Received;
use suzatary_services::plugin::Flow;

/// One signed-in account that cannot change its server. The `imap` crate's session is private
/// and no method selects a folder writable or stores, copies, moves, appends or expunges, so
/// those commands cannot be sent through this type. Every command's bytes are printed here.
pub struct Session<S: Read + Write> {
    inner: imap::Session<S>,
    received: Received,
}

/// What a fetch reads, always with `BODY.PEEK`, so it never sets `\Seen`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peek {
    /// `BODY.PEEK[]`: the whole message.
    Message,
    /// `BODY.PEEK[HEADER.FIELDS (…)]`.
    Fields(&'static [Field]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    From,
    Subject,
    Date,
}

/// One message's bytes as the server sent them in a literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peeked {
    pub uid: u32,
    pub bytes: Vec<u8>,
}

/// The XOAUTH2 initial response, unencoded (`Client::authenticate` encodes it). It holds the
/// token for one handshake, because the trait returns owned data; it is never logged.
struct Bearer<'a> {
    user: &'a str,
    token: &'a Secret,
}

impl imap::Authenticator for Bearer<'_> {
    type Response = String;

    fn process(&self, _challenge: &[u8]) -> String {
        format!(
            "user={}\x01auth=Bearer {}\x01\x01",
            self.user,
            self.token.expose()
        )
    }
}

impl<S: Read + Write> Session<S> {
    /// Sign `user` in with the value `resolve` reads under the connection's grant's name: `LOGIN`
    /// for a password, `AUTHENTICATE XOAUTH2` for a device-code token. The value is read before
    /// the greeting, so a grant with no value reads nothing from the server.
    pub fn sign_in<E>(
        connected: Connected<S>,
        user: &str,
        resolve: impl FnOnce(&CredentialName) -> Result<Option<Secret>, E>,
    ) -> Result<Self, SessionError> {
        let Connected { stream, grant } = connected;
        let name = grant.name();
        let value = resolve(name)
            .map_err(|_| SessionError::CredentialUnavailable(name.clone()))?
            .filter(|value| !value.expose().is_empty())
            .ok_or_else(|| SessionError::CredentialUnset(name.clone()))?;
        let mut client = imap::Client::new(stream);
        client
            .read_greeting()
            .map_err(|error| SessionError::Greeting(error.to_string()))?;
        let unauthorised = |(error, _): (imap::Error, _)| SessionError::Unauthorised {
            user: user.to_owned(),
            why: error.to_string(),
        };
        let inner = match grant.flow() {
            Flow::Password => client.login(user, value.expose()).map_err(unauthorised)?,
            Flow::DeviceCode => {
                let bearer = Bearer {
                    user,
                    token: &value,
                };
                client
                    .authenticate("XOAUTH2", &bearer)
                    .map_err(unauthorised)?
            }
            Flow::AuthCode(_) | Flow::JwtBearer(_) => {
                return Err(SessionError::NotASocketFlow(name.clone()));
            }
        };
        Ok(Self {
            inner,
            received: Received::default(),
        })
    }

    /// `LIST "" "*"`.
    pub fn list(&mut self) -> Result<Vec<Listed>, SessionError> {
        let names = self
            .inner
            .list(Some(""), Some("*"))
            .map_err(refused("LIST"))?;
        Ok(names
            .iter()
            .map(|name| Listed {
                name: name.name().to_owned(),
                // `imap` does not re-export `NameAttribute`, so its Debug name stands in, pinned
                // by the scripted server's junk folder.
                junk: name
                    .attributes()
                    .iter()
                    .any(|attribute| format!("{attribute:?}") == "Junk"),
            })
            .collect())
    }

    /// `EXAMINE`, with the folder raw: the crate quotes it.
    pub fn examine(&mut self, folder: &str) -> Result<Selected, SessionError> {
        let mailbox = self
            .inner
            .examine(folder)
            .map_err(refused(&format!("EXAMINE {folder}")))?;
        uidvalidity(folder, &mailbox)
    }

    /// `UID SEARCH`, ascending, since the crate answers a set.
    pub fn search(&mut self, criteria: &Criteria) -> Result<Vec<u32>, SessionError> {
        let mut uids: Vec<u32> = self
            .inner
            .uid_search(criteria.to_string())
            .map_err(refused(&format!("UID SEARCH {criteria}")))?
            .into_iter()
            .collect();
        uids.sort_unstable();
        Ok(uids)
    }

    /// `UID FETCH <uids> (UID BODY.PEEK[…])`. Every literal the answer carries is recorded in
    /// [`Session::received`]. A message answered without its section (expunged since the search,
    /// or an unsolicited flag update) is left out, as is one the call did not ask for.
    pub fn fetch_peek(&mut self, uids: &[u32], peek: Peek) -> Result<Vec<Peeked>, SessionError> {
        let set = uid_set(uids);
        let fetches = self
            .inner
            .uid_fetch(&set, peek.query())
            .map_err(refused(&format!("UID FETCH {set}")))?;
        let mut peeked = Vec::new();
        for fetch in fetches.iter() {
            let bytes = match peek {
                Peek::Message => fetch.body(),
                Peek::Fields(_) => fetch.header(),
            };
            let Some(bytes) = bytes else { continue };
            self.received.literal(bytes);
            if let Some(uid) = fetch.uid.filter(|uid| uids.contains(uid)) {
                peeked.push(Peeked {
                    uid,
                    bytes: bytes.to_vec(),
                });
            }
        }
        Ok(peeked)
    }

    /// The digests of every literal this session has read, for the provenance law.
    #[must_use]
    pub fn received(&self) -> &Received {
        &self.received
    }

    pub fn logout(mut self) -> Result<(), SessionError> {
        self.inner.logout().map_err(refused("LOGOUT"))
    }

    /// `SELECT` and `UID STORE`, for [`super::Marking`] alone.
    pub(super) fn store_seen(
        &mut self,
        folder: &str,
        generation: &str,
        uids: &[u32],
    ) -> Result<(), SessionError> {
        let mailbox = self
            .inner
            .select(folder)
            .map_err(refused(&format!("SELECT {folder}")))?;
        if uidvalidity(folder, &mailbox)?.uidvalidity != generation {
            return Err(SessionError::Generation(folder.to_owned()));
        }
        let set = uid_set(uids);
        self.inner
            .uid_store(&set, "+FLAGS.SILENT (\\Seen)")
            .map_err(refused(&format!("UID STORE {set}")))?;
        Ok(())
    }
}

impl<S: Read + Write + imap::extensions::idle::SetReadTimeout> Session<S> {
    /// `IDLE` until the examined folder gains mail or `renew_after` elapses. The crate's own
    /// keepalive is off, so [`Wake::TimedOut`] returns and the caller decides whether to idle
    /// again (`suzatary_mail::mail::idle::after`). On an error the caller reconnects.
    pub fn idle(&mut self, renew_after: Duration) -> Result<Wake, SessionError> {
        let outcome = self
            .inner
            .idle()
            .timeout(renew_after)
            .keepalive(false)
            .wait_while(|response| {
                !matches!(
                    response,
                    imap::types::UnsolicitedResponse::Exists(_)
                        | imap::types::UnsolicitedResponse::Recent(_)
                )
            })
            .map_err(refused("IDLE"))?;
        Ok(match outcome {
            imap::extensions::idle::WaitOutcome::TimedOut => Wake::TimedOut,
            imap::extensions::idle::WaitOutcome::MailboxChanged => Wake::Changed,
        })
    }
}

impl Peek {
    fn query(self) -> String {
        match self {
            Peek::Message => "(UID BODY.PEEK[])".to_owned(),
            Peek::Fields(fields) => {
                let names: Vec<&str> = fields.iter().map(|field| field.name()).collect();
                format!("(UID BODY.PEEK[HEADER.FIELDS ({})])", names.join(" "))
            }
        }
    }
}

impl Field {
    const fn name(self) -> &'static str {
        match self {
            Field::From => "FROM",
            Field::Subject => "SUBJECT",
            Field::Date => "DATE",
        }
    }
}

fn uid_set(uids: &[u32]) -> String {
    let uids: Vec<String> = uids.iter().map(u32::to_string).collect();
    uids.join(",")
}

fn uidvalidity(folder: &str, mailbox: &imap::types::Mailbox) -> Result<Selected, SessionError> {
    let uidvalidity = mailbox
        .uid_validity
        .ok_or_else(|| SessionError::NoUidValidity(folder.to_owned()))?;
    Ok(Selected {
        uidvalidity: uidvalidity.to_string(),
    })
}

fn refused(what: &str) -> impl FnOnce(imap::Error) -> SessionError {
    let what = what.to_owned();
    move |error| SessionError::Refused {
        what,
        why: error.to_string(),
    }
}

/// The pure pull's port over the host's session.
impl<S: Read + Write> Reads for Session<S> {
    fn list(&mut self) -> Result<Vec<String>, ImapError> {
        Ok(Session::list(self)?
            .into_iter()
            .map(|listed| listed.name)
            .collect())
    }

    fn examine(&mut self, folder: &str) -> Result<Selected, ImapError> {
        Ok(Session::examine(self, folder)?)
    }

    fn search(&mut self, criteria: &Criteria) -> Result<Vec<u32>, ImapError> {
        Ok(Session::search(self, criteria)?)
    }

    fn fetch_peek(&mut self, uid: u32) -> Result<Option<Vec<u8>>, ImapError> {
        Ok(Session::fetch_peek(self, &[uid], Peek::Message)?
            .into_iter()
            .next()
            .map(|peeked| peeked.bytes))
    }
}
