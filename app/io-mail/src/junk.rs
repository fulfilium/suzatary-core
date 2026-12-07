//! An account's Junk folder, read-only: the interpreter of
//! `suzatary_triage::mail::junk_folder::Junk`.
//!
//! An account a plugin reads is asked [`Ask::Junk`]. Its answer is held to the provenance law
//! and never landed, and a message's handle is the digest of its bytes ([`JunkId`]).

use std::path::PathBuf;
use std::sync::Arc;

use chrono::NaiveDate;
use mail_parser::{HeaderName, Message, MessageParser, PartType};
use sha2::{Digest as _, Sha256};
use suzatary_base::spelling::clip;
use suzatary_mail::mail::MAX_BODY_CHARS;
use suzatary_mail::mail::account::{ByPlugin, MailAccount, Roster};
use suzatary_plugin::Ask;
use suzatary_triage::mail::junk::{ChurnList, JunkHeader, JunkId, JunkMessage};
use suzatary_triage::mail::junk_folder::{Junk, JunkFailure};

use crate::plugged::Mailboxes;

/// The seed file as the derivation wrote it: one normalised domain per line.
fn read_seed(path: &std::path::Path) -> std::io::Result<Vec<String>> {
    let text = std::fs::read_to_string(path)?;
    Ok(text
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Every Junk the box reads: each plugin account's, through its table.
pub struct JunkFolders {
    accounts: Vec<(MailAccount, ByPlugin)>,
    churn: ChurnList,
    seed_path: Option<PathBuf>,
    mailboxes: Arc<dyn Mailboxes>,
}

impl JunkFolders {
    #[must_use]
    pub fn new(
        roster: &Roster,
        (churn, seed_path): (ChurnList, Option<PathBuf>),
        mailboxes: Arc<dyn Mailboxes>,
    ) -> Self {
        Self {
            accounts: (roster.accounts().iter())
                .filter_map(|account| Some((account.clone(), account.plugin()?.clone())))
                .collect(),
            churn,
            seed_path,
            mailboxes,
        }
    }

    fn account(&self, email: &str) -> Result<&(MailAccount, ByPlugin), JunkFailure> {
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
}

impl Junk for JunkFolders {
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

    /// A plugin account's answer carries no arrival, so a message counts by the day its `Date`
    /// writes, in its own zone, as IMAP's `SENTSINCE` reads it; one with no readable `Date`
    /// counts.
    fn junk_headers(&self, email: &str, since: NaiveDate) -> Result<Vec<JunkHeader>, JunkFailure> {
        let (account, plugged) = self.account(email)?;
        Ok((self.asked(account, plugged)?.iter())
            .filter_map(|raw| {
                let parsed = MessageParser::default().parse_headers(raw);
                let sent = parsed.as_ref().and_then(Message::date);
                let day = sent.and_then(|date| {
                    let (month, day) = (u32::from(date.month), u32::from(date.day));
                    NaiveDate::from_ymd_opt(i32::from(date.year), month, day)
                });
                (day.is_none_or(|day| day >= since))
                    .then(|| header_from(digest(raw), parsed.as_ref()))
            })
            .collect())
    }

    fn junk_message(&self, email: &str, id: JunkId) -> Result<JunkMessage, JunkFailure> {
        let missing = || JunkFailure::Missing {
            account: email.to_owned(),
            id,
        };
        let (account, plugged) = self.account(email)?;
        (self.asked(account, plugged)?.into_iter())
            .find(|raw| digest(raw) == id)
            .map(|raw| message_of(email, id, &raw))
            .ok_or_else(missing)
    }
}

/// A plugin account's handle of a message: the first 64 bits of the sha256 of its bytes.
fn digest(raw: &[u8]) -> JunkId {
    let digest: [u8; 32] = Sha256::digest(raw).into();
    let mut first = [0; 8];
    first.copy_from_slice(&digest[..8]);
    JunkId(u64::from_be_bytes(first))
}

fn unreachable(account: &MailAccount, failed: &impl std::fmt::Display) -> JunkFailure {
    JunkFailure::Unreachable {
        account: account.email.to_string(),
        why: failed.to_string(),
    }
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
