//! An account's Junk folder, read-only: the interpreter of
//! `suzatary_triage::mail::junk_folder::Junk`.
//!
//! - A Microsoft account is read over the host's read-only IMAP session, its token minted
//!   silently or the read is [`JunkFailure::NeedsLogin`]. A message's handle is its UID.
//! - An account a plugin reads is asked [`Ask::Junk`]. Its answer is held to the provenance law
//!   and never landed, and a message's handle is the digest of its bytes ([`JunkId::Digest`]).

use std::path::PathBuf;
use std::sync::Arc;

use chrono::NaiveDate;
use mail_parser::{HeaderName, Message, MessageParser, PartType};
use sha2::{Digest as _, Sha256};
use suzatary_base::spelling::clip;
use suzatary_mail::mail::MAX_BODY_CHARS;
use suzatary_mail::mail::account::{ByPlugin, MailAccount, Roster, Sync};
use suzatary_mail::mail::imap::{Criteria, ImapError, Key};
use suzatary_plugin::Ask;
use suzatary_plugin::imap::{Field, Peek, Session};
use suzatary_triage::mail::junk::{ChurnList, JunkHeader, JunkId, JunkMessage, junk_folder};
use suzatary_triage::mail::junk_folder::{Junk, JunkFailure};

use crate::dial::Dial;
use crate::plugged::Mailboxes;

/// UIDs per header `FETCH`.
const FETCH_CHUNK: usize = 200;

const HEADERS: Peek = Peek::Fields(&[Field::From, Field::Subject, Field::Date]);

/// The seed file as the derivation wrote it: one normalised domain per line.
fn read_seed(path: &std::path::Path) -> std::io::Result<Vec<String>> {
    let text = std::fs::read_to_string(path)?;
    Ok(text
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Every Junk the box reads: a Microsoft account's through one [`Dial`], and a plugin account's
/// through its table.
pub struct JunkFolders<D> {
    accounts: Vec<(MailAccount, Reader)>,
    churn: ChurnList,
    seed_path: Option<PathBuf>,
    dial: D,
    mailboxes: Arc<dyn Mailboxes>,
}

/// How one account's Junk is read.
enum Reader {
    Dialled,
    Plugged(ByPlugin),
}

impl<D: Dial> JunkFolders<D> {
    #[must_use]
    pub fn new(
        roster: &Roster,
        (churn, seed_path): (ChurnList, Option<PathBuf>),
        dial: D,
        mailboxes: Arc<dyn Mailboxes>,
    ) -> Self {
        Self {
            accounts: (roster.accounts().iter())
                .filter_map(|account| {
                    let reader = match &account.sync {
                        Sync::MsImap(_) => Reader::Dialled,
                        Sync::Plugin(plugged) => Reader::Plugged(plugged.clone()),
                        Sync::Gmail | Sync::Google | Sync::Proton(_) => return None,
                    };
                    Some((account.clone(), reader))
                })
                .collect(),
            churn,
            seed_path,
            dial,
            mailboxes,
        }
    }

    fn account(&self, email: &str) -> Result<&(MailAccount, Reader), JunkFailure> {
        self.accounts
            .iter()
            .find(|(account, _)| account.email.as_str() == email)
            .ok_or_else(|| JunkFailure::Unknown(email.to_owned()))
    }

    /// Every message of a plugin account's answer to [`Ask::Junk`], in its order.
    fn asked(
        &self,
        account: &MailAccount,
        plugged: &ByPlugin,
    ) -> Result<Vec<Vec<u8>>, JunkFailure> {
        let asked = crate::plugged::ask(&*self.mailboxes, (account, plugged), &Ask::Junk, None);
        asked
            .and_then(|pulled| pulled.read().map_err(|forged| forged.to_string()))
            .map_err(|failed| unreachable(account, &failed))
    }

    fn reading<T>(
        &self,
        account: &MailAccount,
        read: impl FnOnce(&mut Examined<D::Stream>) -> Result<T, JunkFailure>,
    ) -> Result<T, JunkFailure> {
        let dialled = self.dial.dial(account).map_err(|failed| match failed {
            ImapError::NeedsLogin(needs) => JunkFailure::NeedsLogin(needs),
            other => unreachable(account, &other),
        })?;
        let session = dialled
            .session()
            .map_err(|failed| unreachable(account, &failed))?;
        let mut examined = Examined::open(session, account)?;
        let answer = read(&mut examined);
        examined.logout();
        answer
    }
}

impl<D: Dial + std::marker::Sync> Junk for JunkFolders<D> {
    fn junk_accounts(&self) -> Vec<String> {
        self.accounts
            .iter()
            .map(|(account, _)| account.email.to_string())
            .collect()
    }

    fn churn(&self) -> ChurnList {
        // Read on every digest so a rebuilt seed needs no restart.
        let Some(path) = &self.seed_path else {
            return self.churn.clone();
        };
        match read_seed(path) {
            Ok(lines) => self
                .churn
                .clone()
                .with_seed(lines.iter().map(String::as_str))
                .expect("suzatary-junk-seed normalises every line to a domain"),
            Err(_) => self.churn.clone(),
        }
    }

    /// A plugin account's answer carries no arrival, so a message counts by its `Date`, and one
    /// with no readable `Date` counts.
    fn junk_headers(&self, email: &str, since: NaiveDate) -> Result<Vec<JunkHeader>, JunkFailure> {
        match self.account(email)? {
            (account, Reader::Dialled) => self.reading(account, |examined| examined.headers(since)),
            (account, Reader::Plugged(plugged)) => Ok((self.asked(account, plugged)?.iter())
                .filter_map(|raw| {
                    let parsed = MessageParser::default().parse_headers(raw);
                    let sent = parsed.as_ref().and_then(Message::date);
                    let day = sent
                        .and_then(|date| chrono::DateTime::from_timestamp(date.to_timestamp(), 0));
                    (day.is_none_or(|day| day.date_naive() >= since))
                        .then(|| header_from(digest(raw), parsed.as_ref()))
                })
                .collect()),
        }
    }

    fn junk_message(&self, email: &str, id: JunkId) -> Result<JunkMessage, JunkFailure> {
        let missing = || JunkFailure::Missing {
            account: email.to_owned(),
            id,
        };
        match (self.account(email)?, id) {
            ((account, Reader::Dialled), JunkId::Uid(uid)) => {
                self.reading(account, |examined| examined.message(uid))
            }
            ((account, Reader::Plugged(plugged)), JunkId::Digest(_)) => {
                (self.asked(account, plugged)?.into_iter())
                    .find(|raw| digest(raw) == id)
                    .map(|raw| message_of(email, id, &raw))
                    .ok_or_else(missing)
            }
            ((_, Reader::Dialled), JunkId::Digest(_))
            | ((_, Reader::Plugged(_)), JunkId::Uid(_)) => Err(missing()),
        }
    }
}

/// A plugin account's handle of a message: the first 64 bits of the sha256 of its bytes.
fn digest(raw: &[u8]) -> JunkId {
    let digest: [u8; 32] = Sha256::digest(raw).into();
    let mut first = [0; 8];
    first.copy_from_slice(&digest[..8]);
    JunkId::Digest(u64::from_be_bytes(first))
}

/// A session whose Junk folder is examined; these methods are all that reach it.
struct Examined<S: std::io::Read + std::io::Write> {
    session: Session<S>,
    account: MailAccount,
}

impl<S: std::io::Read + std::io::Write> Examined<S> {
    fn open(mut session: Session<S>, account: &MailAccount) -> Result<Self, JunkFailure> {
        let listed = session
            .list()
            .map_err(|failed| unreachable(account, &failed))?;
        let folder = junk_folder(&listed)
            .ok_or_else(|| JunkFailure::NoJunkFolder(account.email.to_string()))?
            .to_owned();
        session
            .examine(&folder)
            .map_err(|failed| unreachable(account, &failed))?;
        Ok(Self {
            session,
            account: account.clone(),
        })
    }

    fn headers(&mut self, since: NaiveDate) -> Result<Vec<JunkHeader>, JunkFailure> {
        let uids = self
            .session
            .search(&Criteria::of(vec![Key::Since(since)]))
            .map_err(|failed| unreachable(&self.account, &failed))?;
        let mut headers = Vec::with_capacity(uids.len());
        for chunk in uids.chunks(FETCH_CHUNK) {
            let peeked = self
                .session
                .fetch_peek(chunk, HEADERS)
                .map_err(|failed| unreachable(&self.account, &failed))?;
            headers.extend(
                peeked
                    .iter()
                    .map(|one| (one.uid, header_of(one.uid, &one.bytes))),
            );
        }
        // A server may answer a FETCH in any order, and a UID's order is the folder's.
        headers.sort_by_key(|(uid, _)| *uid);
        Ok(headers.into_iter().map(|(_, header)| header).collect())
    }

    fn message(&mut self, uid: u32) -> Result<JunkMessage, JunkFailure> {
        let id = JunkId::Uid(uid);
        let peeked = self
            .session
            .fetch_peek(&[uid], Peek::Message)
            .map_err(|failed| unreachable(&self.account, &failed))?;
        let raw = peeked.first().ok_or_else(|| JunkFailure::Missing {
            account: self.account.email.to_string(),
            id,
        })?;
        Ok(message_of(self.account.email.as_str(), id, &raw.bytes))
    }

    /// A close the server fumbles changes nothing already read.
    fn logout(self) {
        let _ = self.session.logout();
    }
}

fn unreachable(account: &MailAccount, failed: &impl std::fmt::Display) -> JunkFailure {
    JunkFailure::Unreachable {
        account: account.email.to_string(),
        why: failed.to_string(),
    }
}

fn header_of(uid: u32, bytes: &[u8]) -> JunkHeader {
    let parsed = MessageParser::default().parse(bytes);
    header_from(JunkId::Uid(uid), parsed.as_ref())
}

fn header_from(id: JunkId, parsed: Option<&Message<'_>>) -> JunkHeader {
    let first = parsed.and_then(Message::from).and_then(|from| from.first());
    JunkHeader::new(
        id,
        first.and_then(|addr| addr.name()),
        first.and_then(|addr| addr.address()),
        parsed.and_then(Message::subject).unwrap_or_default(),
        parsed
            .and_then(|message| message.header_raw(HeaderName::Date))
            .unwrap_or_default(),
    )
}

/// A whole message as a [`JunkMessage`], its plain body or its HTML as text, cut at
/// [`MAX_BODY_CHARS`].
fn message_of(account: &str, id: JunkId, raw: &[u8]) -> JunkMessage {
    let parsed = MessageParser::default().parse(raw);
    let parts = |ids: &[u32], plain: bool| -> String {
        let message = parsed.as_ref();
        ids.iter()
            .filter_map(|id| message.and_then(|m| m.part(*id)))
            .filter_map(|part| match (&part.body, plain) {
                (PartType::Text(text), true) | (PartType::Html(text), false) => Some(text.as_ref()),
                _ => None,
            })
            .collect()
    };
    let plain = parsed
        .as_ref()
        .map(|message| parts(&message.text_body, true))
        .unwrap_or_default();
    let text = if plain.trim().is_empty() {
        let html = parsed
            .as_ref()
            .map(|message| parts(&message.html_body, false))
            .unwrap_or_default();
        crate::mailbox::text::html_to_text(&html)
    } else {
        plain.trim().to_owned()
    };
    let (body, truncated) = clip(&text, MAX_BODY_CHARS);
    JunkMessage {
        account: account.to_owned(),
        header: header_from(id, parsed.as_ref()),
        body,
        truncated,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::dial::{Dialled, Granted};
    use crate::oauth::TokenStore;
    use suzatary_base::capability::{ImapToken, Secret};
    use suzatary_connect::cast::CAST;
    use suzatary_mail::mail::account::{Authority, MsImap, Sync};
    use suzatary_plugin::imap::scripted::{Log, Mailbox, Scripted};

    fn held(name: &str, address: &str, subject: &str, body: &str) -> Vec<u8> {
        format!(
            "From: {name} <{address}>\r\nSubject: {subject}\r\nDate: Fri, 25 Sep 2026 10:00:00 +0000\r\n\r\n{body}\r\n"
        )
        .into_bytes()
    }

    /// Dials a fresh scripted server holding `folders` each time.
    struct Fake {
        log: Log,
        folders: Vec<Mailbox>,
    }

    impl Dial for Fake {
        type Stream = Scripted;

        fn dial(&self, account: &MailAccount) -> Result<Dialled<Scripted>, ImapError> {
            let server = Scripted::new(self.log.clone(), self.folders.clone());
            let token = ImapToken::from_refresh(Secret::new("not-a-token"));
            let (endpoint, grant) = crate::dial::outlook()?;
            Ok(Dialled::new(
                server.connected(&endpoint, &grant)?,
                &account.email,
                token,
            ))
        }
    }

    fn roster() -> Roster {
        Roster::new(vec![
            MailAccount {
                email: suzatary_mail::mail::account_email::AccountEmail::new(CAST.owner.email)
                    .expect("a lower-case address"),
                subdir: "owner".to_owned(),
                sync: Sync::MsImap(MsImap {
                    authority: Authority::Consumers,
                    inbox_folders: suzatary_mail::mail::folders::Folders::inbox(),
                    sent_folder: "Sent".to_owned(),
                }),
            },
            MailAccount {
                email: suzatary_mail::mail::account_email::AccountEmail::new(CAST.accountant.email)
                    .expect("a lower-case address"),
                subdir: "gmail".to_owned(),
                sync: Sync::Gmail,
            },
        ])
        .expect("a roster")
    }

    fn scene() -> BTreeMap<u32, Vec<u8>> {
        BTreeMap::from([
            (
                4,
                held("Deals", "deals@offers.example.net", "70% off", "buy"),
            ),
            (
                9,
                held(
                    CAST.friend.name,
                    CAST.friend.email,
                    "RSVP for the wedding",
                    "Will you come?",
                ),
            ),
            (
                12,
                held("Deals", "deals@offers.example.net", "80% off", "buy"),
            ),
        ])
    }

    fn since() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 8, 28).expect("a date")
    }

    /// The folder marked `\Junk` is the one read, though another is named `Junk`.
    #[test]
    fn a_digest_and_a_show_read_the_junk_folder_the_server_marks() {
        let log = Log::default();
        let fake = Fake {
            log: log.clone(),
            folders: vec![
                Mailbox::numbered("Inbox", []),
                Mailbox::numbered("Junk", []),
                Mailbox::holding("Junk Email", scene()).marked("\\HasNoChildren \\Junk"),
            ],
        };
        let churn = ChurnList::new(
            ["offers.example.net"],
            suzatary_triage::mail::junk::KeepList::default(),
        )
        .expect("a list");
        let junk = JunkFolders::new(
            &roster(),
            (churn, None),
            fake,
            Arc::new(crate::plugged::NoPlugin),
        );
        let headers = junk
            .junk_headers(CAST.owner.email, since())
            .expect("headers");
        assert_eq!(headers.len(), 3);
        let shown = junk
            .junk_message(CAST.owner.email, JunkId::Uid(9))
            .expect("a message");
        assert_eq!(shown.body, "Will you come?");

        let sent = log.lock().expect("the log lock").clone();
        assert_eq!(
            sent.iter()
                .filter(|command| command.as_str() == "EXAMINE \"Junk Email\"")
                .count(),
            2,
            "{sent:?}"
        );
        assert!(sent.contains(&"UID SEARCH SINCE 28-Aug-2026".to_owned()));
        assert!(sent.contains(&"UID FETCH 9 (UID BODY.PEEK[])".to_owned()));
    }

    #[test]
    fn a_missing_grant_is_needs_login_and_nothing_is_dialled() {
        let dir = suzatary_testkit::this_test().join("junk-no-grant");
        let junk = JunkFolders::new(
            &roster(),
            (ChurnList::default(), None),
            Granted::new(TokenStore::new(&dir)),
            Arc::new(crate::plugged::NoPlugin),
        );
        let failed = junk
            .junk_headers(CAST.owner.email, since())
            .expect_err("no grant");
        let JunkFailure::NeedsLogin(needs) = &failed else {
            panic!("not a login to ask for: {failed:?}");
        };
        assert!(
            needs
                .to_string()
                .contains(&format!("suzatary auth {} --scope imap", CAST.owner.email)),
            "{needs}"
        );
        assert!(!dir.exists(), "reading a grant wrote something");
    }
}
