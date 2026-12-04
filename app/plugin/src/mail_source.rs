//! A `mailbox` component that passed [`crate::Host::load_mailbox`]: one function, `pull`, over a
//! read-only IMAP session the caller opens for it and `fetch`.

use std::sync::Arc;

use chrono::{Datelike as _, NaiveDate};
use suzatary_health::health::plugin::Said;
use suzatary_mail::mail::imap::Key;
use suzatary_services::plugin::Allowed;
use wasmtime::Store;

use crate::call::mailbox::MailboxPre;
use crate::call::mailbox::exports::suzatary::plugin::pull as wit;
use crate::call::mailbox::suzatary::plugin::imap as imap_wit;
use crate::call::{Call, Landing, Mail};
use crate::host::{Fresh, in_time, lent, stopped};
use crate::imap::Opens;
use crate::land::{Message, Seen};
use crate::{Budget, Effects, Pulled, Run, RunError};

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

pub struct MailSource {
    allowed: Arc<Allowed>,
    pre: MailboxPre<Call>,
    budget: Budget,
}

impl MailSource {
    pub(crate) fn new(allowed: Arc<Allowed>, pre: MailboxPre<Call>, budget: Budget) -> Self {
        Self {
            allowed,
            pre,
            budget,
        }
    }

    /// What the plugin is allowed.
    #[must_use]
    pub fn allowed(&self) -> &Allowed {
        &self.allowed
    }

    /// Pull from `cursor`, with `opens` the one way a session is made. Each call is a fresh store
    /// under the host's [`Budget`]; the messages it answers are held to the provenance law when
    /// they are landed ([`Pulled::admit`]), never before, so nothing here writes a file.
    #[must_use]
    pub fn pull(
        &self,
        effects: &Effects,
        opens: Arc<dyn Opens>,
        ask: &Ask,
        cursor: Option<&[u8]>,
    ) -> Run<Pulled> {
        let mail = Mail::Open(Landing::new(opens));
        let mut call = Fresh::new(self.pre.engine(), &self.allowed, effects, self.budget, mail);
        let answered = self.call(&mut call.store, ask, cursor);
        let (run, mail) = call.end(answered);
        Run {
            result: run.result.map(|answer| answer.heard(mail.into_received())),
            fetches: run.fetches,
            said: run.said,
        }
    }

    fn call(
        &self,
        store: &mut Store<Call>,
        ask: &Ask,
        cursor: Option<&[u8]>,
    ) -> Result<Answer, RunError> {
        let instance = self
            .pre
            .instantiate(&mut *store)
            .map_err(|e| stopped(store, &e, RunError::Instantiate))?;
        let answer = instance
            .suzatary_plugin_pull()
            .call_pull(&mut *store, &asked(ask), cursor, &lent(&self.allowed))
            .map_err(|e| stopped(store, &e, RunError::Trapped))?;
        in_time(store)?;
        answer
            .map(Answer::from)
            .map_err(|said| RunError::Plugin(Said::clip(said)))
    }
}

/// What the plugin returned, before the call's received set is attached.
pub(crate) struct Answer {
    messages: Vec<Message>,
    cursor: Vec<u8>,
    searched: Vec<String>,
}

impl Answer {
    fn heard(self, received: crate::Received) -> Pulled {
        Pulled::new(self.messages, self.cursor, self.searched, received)
    }
}

impl From<wit::Pulled> for Answer {
    fn from(pulled: wit::Pulled) -> Self {
        Self {
            messages: pulled
                .messages
                .into_iter()
                .map(|message| Message {
                    leaf: message.leaf,
                    seen: match message.seen {
                        wit::Seen::Unseen => Seen::Unseen,
                        wit::Seen::Seen => Seen::Seen,
                    },
                    raw: message.raw,
                })
                .collect(),
            cursor: pulled.cursor,
            searched: pulled.searched,
        }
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
