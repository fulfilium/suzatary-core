//! Reading the corpus as the app's pages read it: a paged inbox, a paged search, one message, one
//! conversation.

use super::Datetime;
use suzatary_base::reference::{MailHash, ThreadId};
use suzatary_held::mail_error::MailError;

/// A notmuch query; an empty one is a mistake, not a search for everything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query(String);

pub const MAX_QUERY_CHARS: usize = 500;

impl Query {
    pub fn new(text: impl Into<String>) -> Result<Self, MailError> {
        let text = text.into();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(MailError::Query(
                "a query is required: plain words, from:, subject:, date: …".into(),
            ));
        }
        if trimmed.chars().count() > MAX_QUERY_CHARS {
            return Err(MailError::Query(format!(
                "a query is capped at {MAX_QUERY_CHARS} characters, got {}",
                trimmed.chars().count()
            )));
        }
        Ok(Self(trimmed.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a page links, to be labelled by a subject: one message, or a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    Mail(MailHash),
    Thread(ThreadId),
}

/// Reading the corpus, and only reading it; sending is a separate trait nothing the agent holds.
/// Every list takes a cap and a cursor because loading a message hashes every file it matches.
pub trait Mailbox: Sync {
    /// Every account there is; a filter naming one absent from this is a refusal, never an empty
    /// inbox.
    fn accounts(&self) -> Vec<String>;

    /// Every address the owner writes from: each account's, and the ones it may send as.
    fn addresses(&self) -> Vec<String>;

    /// The most recent INBOX mail by date, whatever triage made of it.
    fn inbox(
        &self,
        account: Option<&str>,
        limit: usize,
        before: Option<Datetime>,
    ) -> Result<Vec<crate::mail::MailRow>, MailError>;

    /// Any query, newest first, paged by `before` exactly as the inbox is.
    fn search(
        &self,
        query: &Query,
        account: Option<&str>,
        limit: usize,
        before: Option<Datetime>,
    ) -> Result<Vec<crate::mail::MailRow>, MailError>;

    /// One message by notmuch id or by canonical hash (full or a unique prefix).
    fn message(&self, id: &str) -> Result<crate::mail::MailMessage, MailError>;

    /// One conversation, oldest first, the newest `limit` of it when it is longer.
    fn thread(
        &self,
        thread: &str,
        limit: usize,
    ) -> Result<Vec<crate::mail::MailMessage>, MailError>;

    /// The row each name stands for, in the order asked: a message's own, or a conversation's oldest
    /// message. `None` where the corpus holds none, or a hash prefix names more than one. No body is
    /// rendered. The hashes are read in one pass over the files; each conversation is one query of its
    /// own, which reads every file of that conversation.
    fn rows_named(&self, names: &[Named]) -> Result<Vec<Option<crate::mail::MailRow>>, MailError>;

    /// Every attachment on one message, `id` resolved as [`Mailbox::message`] resolves it.
    fn attachments(&self, id: &str) -> Result<Vec<crate::mail::AttachmentMeta>, MailError>;

    /// One message file, by its notmuch id, recorded for a forward and never its bytes, which
    /// only the owner's tap reads ([`suzatary_held::held_value::Reveal`]); a file over `cap` bytes is
    /// not read.
    fn stored(&self, id: &str, cap: u64) -> Result<crate::mail::Stored, MailError>;

    /// One attachment's bytes; an unlisted `name` is [`MailError::Absent`].
    fn attachment(&self, id: &str, name: &str) -> Result<crate::mail::AttachmentFile, MailError>;

    /// One attachment, read for the model: the file itself, its text, or why it is neither;
    /// an unlisted `name` is [`MailError::Absent`].
    fn read_attachment(
        &self,
        id: &str,
        name: &str,
    ) -> Result<suzatary_held::file_read::FileRead, MailError>;
}
