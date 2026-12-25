//! A `mailbox` component that passed [`crate::Host::load_mailbox`]: one function, `pull`, over a
//! read-only IMAP session the caller opens for it and `fetch`.

use std::sync::Arc;

use chrono::{Datelike as _, NaiveDate};
use suzatary_mail::mail::imap::Key;
use suzatary_services::plugin::Allowed;

use crate::call::{Call, Landing, Mail, mailbox};
use crate::imap::Opens;
use crate::land::{Message, Seen};
use crate::loaded::{Loaded, lent};
use crate::{Effects, Pulled, Run, RunError};
use mailbox::exports::suzatary::plugin::pull as wit;
use mailbox::suzatary::plugin::imap as imap_wit;

/// What a call of a mailbox is asked to pull.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// Every folder the account declares, from this day.
    Routine(NaiveDate),
    /// A search of older mail.
    Older(Vec<Key>),
    /// The junk folder.
    Junk,
}

pub struct MailSource(Loaded<mailbox::MailboxPre<Call>>);

impl MailSource {
    pub(crate) fn new(loaded: Loaded<mailbox::MailboxPre<Call>>) -> Self {
        Self(loaded)
    }

    /// What the plugin is allowed.
    #[must_use]
    pub fn allowed(&self) -> &Allowed {
        self.0.allowed()
    }

    /// Pull from `cursor`, with `opens` the one way a session is made. Each call is a fresh store
    /// under the host's [`Budget`](crate::Budget); the messages it answers are held to the
    /// provenance law when they are landed ([`Pulled::admit`]), never before, so nothing here
    /// writes a file.
    #[must_use]
    pub fn pull(
        &self,
        effects: &Effects,
        opens: Arc<dyn Opens>,
        ask: &Ask,
        cursor: Option<&[u8]>,
    ) -> Run<Pulled> {
        let (run, mail) = self.0.call(
            effects,
            Mail::Open(Landing::new(opens)),
            |pre, store| pre.instantiate(store),
            |instance, store| {
                instance.suzatary_plugin_pull().call_pull(
                    store,
                    &asked(ask),
                    cursor,
                    &lent(self.allowed()),
                )
            },
        );
        let (received, refused) = mail.into_landed();
        let mut run = run.map(|pulled| {
            let messages = pulled.messages.into_iter().map(message).collect();
            Pulled::new(messages, pulled.cursor, pulled.searched, received)
        });
        // Whatever the guest answered, nothing was read for an account the host did not sign in.
        if let Some(refusal) = refused {
            run.result = Err(RunError::SignIn(refusal));
        }
        run
    }
}

fn message(message: wit::Message) -> Message {
    Message {
        leaf: message.leaf,
        seen: match message.seen {
            wit::Seen::Unseen => Seen::Unseen,
            wit::Seen::Seen => Seen::Seen,
        },
        raw: message.raw,
    }
}

fn asked(ask: &Ask) -> wit::Ask {
    match ask {
        Ask::Routine(since) => wit::Ask::Routine(date(*since)),
        Ask::Older(keys) => wit::Ask::Older(keys.iter().map(key).collect()),
        Ask::Junk => wit::Ask::Junk,
    }
}

fn date(day: NaiveDate) -> imap_wit::Date {
    imap_wit::Date {
        year: day.year(),
        month: day.month(),
        day: day.day(),
    }
}

fn key(key: &Key) -> imap_wit::Key {
    match key {
        Key::Since(day) => imap_wit::Key::Since(date(*day)),
        Key::Before(day) => imap_wit::Key::Before(date(*day)),
        Key::From(text) => imap_wit::Key::Sender(text.as_str().to_owned()),
        Key::To(text) => imap_wit::Key::Recipient(text.as_str().to_owned()),
        Key::Subject(text) => imap_wit::Key::Subject(text.as_str().to_owned()),
        Key::Body(text) => imap_wit::Key::Body(text.as_str().to_owned()),
    }
}
