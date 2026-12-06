use crate::land::{Batch, Mailbox, Message, Older, Refused};
use crate::{Forged, Received};

/// What a `mailbox` call answered, held with what the host received in that call. Its messages
/// reach a file through [`Pulled::admit`] and nowhere else.
#[derive(Debug, Clone)]
pub struct Pulled {
    messages: Vec<Message>,
    cursor: Vec<u8>,
    searched: Vec<String>,
    received: Received,
}

/// A pull whose every message the law admitted and whose leaves its account declares.
#[derive(Debug)]
pub struct Admitted<'m> {
    /// What the lander writes.
    pub batch: Batch<'m>,
    /// The cursor the next call starts from: kept only when every message is landed.
    pub cursor: Vec<u8>,
    /// Each folder and window the call covered, for the report.
    pub searched: Vec<String>,
}

impl Pulled {
    pub(crate) fn new(
        messages: Vec<Message>,
        cursor: Vec<u8>,
        searched: Vec<String>,
        received: Received,
    ) -> Self {
        Self {
            messages,
            cursor,
            searched,
            received,
        }
    }

    /// How many messages the plugin returned.
    #[must_use]
    pub fn count(&self) -> usize {
        self.messages.len()
    }

    /// Hold every message to the law for `mailbox`'s account. A message of bytes the host did not
    /// receive in the call, or of a leaf the account does not declare, refuses the whole pull, and
    /// the cursor is not released.
    pub fn admit(self, mailbox: &Mailbox) -> Result<Admitted<'_>, Refused> {
        Ok(Admitted {
            batch: mailbox.batch(&self.received, self.messages)?,
            cursor: self.cursor,
            searched: self.searched,
        })
    }

    /// [`Pulled::admit`] for an answer to [`crate::Ask::Older`], which lands in `older`.
    pub fn admit_older(self, older: &Older) -> Result<Admitted<'_>, Refused> {
        Ok(Admitted {
            batch: older.batch(&self.received, self.messages)?,
            cursor: self.cursor,
            searched: self.searched,
        })
    }

    /// The last `cap` messages of the answer, and how many came before them.
    #[must_use]
    pub fn newest(mut self, cap: usize) -> (Self, usize) {
        let before = self.messages.len().saturating_sub(cap);
        self.messages.drain(..before);
        (self, before)
    }

    /// The bytes of every message, for an answer that is read and never landed, such as one to
    /// [`crate::Ask::Junk`]. A message the host did not receive in the call refuses them all.
    pub fn read(self) -> Result<Vec<Vec<u8>>, Forged> {
        self.received.admit(
            &(self.messages.iter())
                .map(|message| &message.raw)
                .collect::<Vec<_>>(),
        )?;
        Ok(self
            .messages
            .into_iter()
            .map(|message| message.raw)
            .collect())
    }
}

/// Two pulls are equal when they answer the same messages, cursor and folders; what the host
/// received to check them is the call's own record, and not part of the answer.
impl PartialEq for Pulled {
    fn eq(&self, other: &Self) -> bool {
        (&self.messages, &self.cursor, &self.searched)
            == (&other.messages, &other.cursor, &other.searched)
    }
}

impl Eq for Pulled {}

impl crate::trial::Answer for Pulled {
    fn count(&self) -> usize {
        self.messages.len()
    }

    fn cursor(&self) -> &[u8] {
        &self.cursor
    }

    fn novel(&self, earlier: &[&Self]) -> Option<usize> {
        self.messages
            .iter()
            .position(|message| earlier.iter().all(|run| !run.messages.contains(message)))
            .map(|place| place + 1)
    }
}
