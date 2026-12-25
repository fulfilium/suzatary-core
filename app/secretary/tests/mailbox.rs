//! A mailbox of one account, which holds what a test says the owner sent.

use suzatary_base::capability::{Datetime, Nothing};
use suzatary_held::mail_error::MailError;
use suzatary_mail::mail::mailbox::{Mailbox, Named, Query};
use suzatary_mail::mail::{AttachmentFile, AttachmentMeta, Disposed, MailMessage, MailRow};

/// The one account.
pub const ACCOUNT: &str = "a@b.test";

/// What a search of the mail finds.
pub enum Sent {
    /// The owner wrote to these addresses, and nothing else is held.
    To(&'static [&'static str]),
    /// The mail index does not answer.
    Unreadable,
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
        before: Option<Datetime>,
    ) -> Result<Vec<MailRow>, MailError> {
        Nothing.inbox(account, limit, before)
    }
    fn search(
        &self,
        query: &Query,
        _account: Option<&str>,
        _limit: usize,
        _before: Option<Datetime>,
    ) -> Result<Vec<MailRow>, MailError> {
        let Self::To(written) = self else {
            return Err(MailError::Unreachable("the index is locked".to_owned()));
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
        Nothing.message(id)
    }
    fn thread(&self, thread: &str, limit: usize) -> Result<Vec<MailMessage>, MailError> {
        Nothing.thread(thread, limit)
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
