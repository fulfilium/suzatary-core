//! A `mailbox` component that passed [`crate::Host::load_mailbox`]: one function, `pull`, over a
//! read-only IMAP session the caller opens for it and `fetch`.

use std::sync::Arc;

use chrono::{Datelike as _, NaiveDate};
use suzatary_health::health::plugin::Said;
use suzatary_mail::mail::imap::Key;
use suzatary_services::plugin::Allowed;
use wasmtime::Store;

use crate::call::{Call, Landing, Mail, mailbox_v0_5, mailbox_v0_6, mailbox_v0_7, mailbox_v0_8};
use crate::contract::Contract;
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
    pre: Pre,
    budget: Budget,
}

/// The component prepared at the contract version it was built against.
pub(crate) enum Pre {
    V0_5(mailbox_v0_5::MailboxPre<Call>),
    V0_6(mailbox_v0_6::MailboxPre<Call>),
    V0_7(mailbox_v0_7::MailboxPre<Call>),
    V0_8(mailbox_v0_8::MailboxPre<Call>),
}

impl MailSource {
    pub(crate) fn new(allowed: Arc<Allowed>, pre: Pre, budget: Budget) -> Self {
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

    /// The version of the contract it is linked at.
    #[must_use]
    pub fn contract(&self) -> &'static str {
        match self.pre {
            Pre::V0_5(_) => Contract::V0_5,
            Pre::V0_6(_) => Contract::V0_6,
            Pre::V0_7(_) => Contract::V0_7,
            Pre::V0_8(_) => Contract::V0_8,
        }
        .version()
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
        let engine = match &self.pre {
            Pre::V0_5(pre) => pre.engine(),
            Pre::V0_6(pre) => pre.engine(),
            Pre::V0_7(pre) => pre.engine(),
            Pre::V0_8(pre) => pre.engine(),
        };
        let mut call = Fresh::new(engine, &self.allowed, effects, self.budget, mail);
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
        let lent = lent(&self.allowed);
        match &self.pre {
            Pre::V0_5(pre) => at_v0_5::pull(pre, store, ask, cursor, &lent),
            Pre::V0_6(pre) => at_v0_6::pull(pre, store, ask, cursor, &lent),
            Pre::V0_7(pre) => at_v0_7::pull(pre, store, ask, cursor, &lent),
            Pre::V0_8(pre) => at_v0_8::pull(pre, store, ask, cursor, &lent),
        }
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

/// The glue of one contract version's `pull`, written once and expanded for each: the generated
/// types differ by version.
macro_rules! wire {
    ($bindings:ident) => {
        use $bindings::exports::suzatary::plugin::pull as wit;
        use $bindings::suzatary::plugin::imap as imap_wit;

        pub(super) fn pull(
            pre: &$bindings::MailboxPre<Call>,
            store: &mut Store<Call>,
            ask: &Ask,
            cursor: Option<&[u8]>,
            lent: &[String],
        ) -> Result<Answer, RunError> {
            let instance = pre
                .instantiate(&mut *store)
                .map_err(|e| stopped(store, &e, RunError::Instantiate))?;
            let answer = instance
                .suzatary_plugin_pull()
                .call_pull(&mut *store, &asked(ask), cursor, lent)
                .map_err(|e| stopped(store, &e, RunError::Trapped))?;
            in_time(store)?;
            answer
                .map(|pulled| Answer {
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
                })
                .map_err(|said| RunError::Plugin(Said::clip(said)))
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
    };
}

mod at_v0_5 {
    use super::*;

    wire!(mailbox_v0_5);
}

mod at_v0_6 {
    use super::*;

    wire!(mailbox_v0_6);
}

mod at_v0_7 {
    use super::*;

    wire!(mailbox_v0_7);
}

mod at_v0_8 {
    use super::*;

    wire!(mailbox_v0_8);
}
