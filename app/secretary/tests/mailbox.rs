//! A mailbox of one account, which holds what a test says it does.

use suzatary_base::capability::Nothing;
use suzatary_held::mail_error::MailError;
use suzatary_mail::mail::mailbox::{Mailbox, Named, Query};
use suzatary_mail::mail::{AttachmentFile, AttachmentMeta, Disposed, MailMessage, MailRow};

/// The one account.
pub const ACCOUNT: &str = "a@b.test";

/// What the mail holds.
pub enum Sent {
    /// The owner wrote to these addresses, and nothing else is held.
    To(&'static [&'static str]),
    /// These messages, each read by its hash or by its thread.
    Holding(Vec<MailMessage>),
    /// The mail index does not answer.
    Unreadable,
}

fn locked() -> MailError {
    MailError::Unreachable("the index is locked".to_owned())
}

impl Mailbox for Sent {
    fn addresses(&self) -> Vec<String> {
        self.accounts()
    }
    fn accounts(&self) -> Vec<String> {
        vec![ACCOUNT.to_owned()]
    }
    fn inbox(
        &self,
        account: Option<&str>,
        limit: usize,
        before: Option<suzatary_mail::mail::Cursor>,
    ) -> Result<Vec<MailRow>, MailError> {
        Nothing.inbox(account, limit, before)
    }
    fn search(
        &self,
        query: &Query,
        _account: Option<&str>,
        _limit: usize,
        _before: Option<suzatary_mail::mail::Cursor>,
    ) -> Result<Vec<MailRow>, MailError> {
        let written = match self {
            Self::To(written) => written,
            Self::Holding(_) => return Ok(Vec::new()),
            Self::Unreadable => return Err(locked()),
        };
        Ok(written
            .iter()
            .filter(|to| query.as_str().contains(&format!("to:\"{to}\"")))
            .map(|to| MailRow {
                hash: "0".repeat(64),
                id: format!("sent-to-{to}"),
                sender: ACCOUNT.to_owned(),
                subject: "Hello".to_owned(),
                date: None,
                container: "Sent".to_owned(),
                account: ACCOUNT.to_owned(),
                disposition: Disposed::Undecided,
                held: suzatary_held::held_value::Kinds::default(),
            })
            .collect())
    }
    fn message(&self, id: &str) -> Result<MailMessage, MailError> {
        match self {
            Self::To(_) => Nothing.message(id),
            Self::Holding(held) => held
                .iter()
                .find(|message| message.row.hash.starts_with(id))
                .cloned()
                .ok_or_else(|| MailError::Absent {
                    kind: "message",
                    name: id.to_owned(),
                }),
            Self::Unreadable => Err(locked()),
        }
    }
    fn thread(&self, thread: &str, limit: usize) -> Result<Vec<MailMessage>, MailError> {
        match self {
            Self::To(_) => Nothing.thread(thread, limit),
            Self::Holding(held) => Ok(held
                .iter()
                .filter(|message| message.thread == thread)
                .cloned()
                .collect()),
            Self::Unreadable => Err(locked()),
        }
    }
    fn rows_named(&self, names: &[Named]) -> Result<Vec<Option<MailRow>>, MailError> {
        Nothing.rows_named(names)
    }
    fn attachments(&self, id: &str) -> Result<Vec<AttachmentMeta>, MailError> {
        Nothing.attachments(id)
    }
    fn stored(&self, id: &str, cap: u64) -> Result<suzatary_mail::mail::Stored, MailError> {
        Nothing.stored(id, cap)
    }
    fn attachment(&self, id: &str, name: &str) -> Result<AttachmentFile, MailError> {
        Nothing.attachment(id, name)
    }
    fn read_attachment(
        &self,
        id: &str,
        name: &str,
    ) -> Result<suzatary_held::file_read::FileRead, MailError> {
        Nothing.read_attachment(id, name)
    }
}
