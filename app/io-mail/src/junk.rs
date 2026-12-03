//! A Microsoft account's Junk folder, read-only: the interpreter of
//! `suzatary_triage::mail::junk_folder::Junk`, over the host's read-only IMAP session.
//!
//! The token is minted silently or the read is [`JunkFailure::NeedsLogin`].

use std::path::PathBuf;

use chrono::NaiveDate;
use mail_parser::{HeaderName, Message, MessageParser, PartType};
use suzatary_base::spelling::clip;
use suzatary_mail::mail::MAX_BODY_CHARS;
use suzatary_mail::mail::account::{MailAccount, Roster};
use suzatary_mail::mail::imap::{Criteria, ImapError, Key};
use suzatary_plugin::imap::{Field, Peek, Session};
use suzatary_triage::mail::junk::{ChurnList, JunkHeader, JunkMessage, Uid, junk_folder};
use suzatary_triage::mail::junk_folder::{Junk, JunkFailure};

use crate::dial::Dial;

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

/// Every Microsoft account's Junk, through one [`Dial`].
#[derive(Debug, Clone)]
pub struct OutlookJunk<D> {
    accounts: Vec<MailAccount>,
    churn: ChurnList,
    seed_path: Option<PathBuf>,
    dial: D,
}

impl<D: Dial> OutlookJunk<D> {
    #[must_use]
    pub fn new(roster: &Roster, churn: ChurnList, seed_path: Option<PathBuf>, dial: D) -> Self {
        Self {
            accounts: roster
                .accounts()
                .iter()
                .filter(|account| account.microsoft().is_some())
                .cloned()
                .collect(),
            churn,
            seed_path,
            dial,
        }
    }

    fn account(&self, email: &str) -> Result<&MailAccount, JunkFailure> {
        self.accounts
            .iter()
            .find(|account| account.email.as_str() == email)
            .ok_or_else(|| JunkFailure::Unknown(email.to_owned()))
    }

    fn reading<T>(
        &self,
        email: &str,
        read: impl FnOnce(&mut Examined<D::Stream>) -> Result<T, JunkFailure>,
    ) -> Result<T, JunkFailure> {
        let account = self.account(email)?;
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

impl<D: Dial + Sync> Junk for OutlookJunk<D> {
    fn junk_accounts(&self) -> Vec<String> {
        self.accounts
            .iter()
            .map(|account| account.email.to_string())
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

    fn junk_headers(
        &self,
        account: &str,
        since: NaiveDate,
    ) -> Result<Vec<JunkHeader>, JunkFailure> {
        self.reading(account, |examined| examined.headers(since))
    }

    fn junk_message(&self, account: &str, uid: Uid) -> Result<JunkMessage, JunkFailure> {
        self.reading(account, |examined| examined.message(uid))
    }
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
            headers.extend(peeked.iter().map(|one| header_of(Uid(one.uid), &one.bytes)));
        }
        Ok(headers)
    }

    fn message(&mut self, uid: Uid) -> Result<JunkMessage, JunkFailure> {
        let peeked = self
            .session
            .fetch_peek(&[uid.0], Peek::Message)
            .map_err(|failed| unreachable(&self.account, &failed))?;
        let raw = peeked.first().ok_or_else(|| JunkFailure::Missing {
            account: self.account.email.to_string(),
            uid: uid.0,
        })?;
        Ok(message_of(self.account.email.as_str(), uid, &raw.bytes))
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

fn header_of(uid: Uid, bytes: &[u8]) -> JunkHeader {
    let parsed = MessageParser::default().parse(bytes);
    header_from(uid, parsed.as_ref())
}

fn header_from(uid: Uid, parsed: Option<&Message<'_>>) -> JunkHeader {
    let first = parsed.and_then(Message::from).and_then(|from| from.first());
    JunkHeader::new(
        uid,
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
fn message_of(account: &str, uid: Uid, raw: &[u8]) -> JunkMessage {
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
        header: header_from(uid, parsed.as_ref()),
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
        let junk = OutlookJunk::new(&roster(), churn, None, fake);
        let headers = junk
            .junk_headers(CAST.owner.email, since())
            .expect("headers");
        assert_eq!(headers.len(), 3);
        let shown = junk
            .junk_message(CAST.owner.email, Uid(9))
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
        let junk = OutlookJunk::new(
            &roster(),
            ChurnList::default(),
            None,
            Granted::new(TokenStore::new(&dir)),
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
