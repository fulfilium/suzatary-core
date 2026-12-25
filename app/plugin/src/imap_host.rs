//! The `imap` import of the `mailbox` world: the host side of a read-only session.

use std::time::{Duration, Instant};

use chrono::NaiveDate;
use suzatary_mail::mail::idle::Wake;
use suzatary_mail::mail::imap::{Criteria, Key, Quoted};
use wasmtime::component::Resource;

use crate::call::mailbox::suzatary::plugin::imap as wit;
use crate::call::{Call, Mail, Reader};
use crate::imap::SessionError;

impl wit::Host for Call {
    fn open(&mut self, grant: String) -> Result<Resource<wit::Session>, String> {
        let Mail::Open(landing) = &mut self.mail else {
            return Err("this call holds no mailbox".to_owned());
        };
        let declared = self
            .allowed
            .grants()
            .find(|declared| declared.name().as_str() == grant)
            .ok_or_else(|| format!("no grant {grant} is declared"))?;
        let left = self.signing.left().map_err(|refused| refused.to_string())?;
        let effects = &self.effects;
        let opened = landing.opens.open(declared, &|admitted| {
            crate::credential(admitted, effects, left)
        });
        landing.refused = if let Err(SessionError::Credential(refusal)) = &opened {
            Some(refusal.clone())
        } else {
            None
        };
        let session = opened.map_err(|error| error.to_string())?;
        let placed = self
            .table
            .push(Reader(session))
            .map_err(|error| error.to_string())?;
        Ok(Resource::<wit::Session>::new_own(placed.rep()))
    }
}

impl wit::HostSession for Call {
    fn list_folders(
        &mut self,
        session: Resource<wit::Session>,
    ) -> Result<Vec<wit::Folder>, String> {
        let listed = self
            .reader(session.rep())?
            .0
            .list()
            .map_err(|error| error.to_string())?;
        Ok(listed
            .into_iter()
            .map(|listed| wit::Folder {
                name: listed.name,
                junk: listed.junk,
            })
            .collect())
    }

    fn examine(
        &mut self,
        session: Resource<wit::Session>,
        folder: String,
    ) -> Result<wit::Selected, String> {
        let selected = self
            .reader(session.rep())?
            .0
            .examine(&folder)
            .map_err(|error| error.to_string())?;
        Ok(wit::Selected {
            uidvalidity: selected.uidvalidity,
        })
    }

    fn search(
        &mut self,
        session: Resource<wit::Session>,
        criteria: Vec<wit::Key>,
    ) -> Result<Vec<u32>, String> {
        let criteria = Criteria::of(
            criteria
                .into_iter()
                .map(key)
                .collect::<Result<Vec<_>, _>>()?,
        );
        self.reader(session.rep())?
            .0
            .search(&criteria)
            .map_err(|error| error.to_string())
    }

    fn fetch_peek(
        &mut self,
        session: Resource<wit::Session>,
        uids: Vec<u32>,
    ) -> Result<Vec<wit::Fetched>, String> {
        let reader = self
            .table
            .get_mut(&Resource::<Reader>::new_borrow(session.rep()))
            .map_err(|error| error.to_string())?;
        let peeked = reader
            .0
            .fetch_peek(&uids)
            .map_err(|error| error.to_string())?;
        if let Mail::Open(landing) = &mut self.mail {
            landing.received.extend(reader.0.received());
        }
        Ok(peeked
            .into_iter()
            .map(|peeked| wit::Fetched {
                uid: peeked.uid,
                bytes: peeked.bytes,
            })
            .collect())
    }

    fn idle(
        &mut self,
        session: Resource<wit::Session>,
        renew_after: u32,
    ) -> Result<wit::Wake, String> {
        let left = self
            .signing
            .deadline()
            .saturating_duration_since(Instant::now());
        let renew = Duration::from_secs(u64::from(renew_after)).min(left);
        let woke = self
            .reader(session.rep())?
            .0
            .idle(renew)
            .map_err(|error| error.to_string())?;
        Ok(match woke {
            Wake::Changed => wit::Wake::Changed,
            Wake::TimedOut => wit::Wake::TimedOut,
        })
    }

    fn drop(&mut self, session: Resource<wit::Session>) -> wasmtime::Result<()> {
        self.table
            .delete(Resource::<Reader>::new_own(session.rep()))?;
        Ok(())
    }
}

/// One search key, its text refused where an IMAP quoted string cannot carry it.
fn key(key: wit::Key) -> Result<Key, String> {
    let quoted = |text: String| {
        Quoted::new(&text).ok_or_else(|| {
            "a search text may hold only printable ASCII, no quote and no backslash".to_owned()
        })
    };
    let day = |date: wit::Date| {
        NaiveDate::from_ymd_opt(date.year, date.month, date.day)
            .ok_or_else(|| format!("{}-{}-{} is no date", date.year, date.month, date.day))
    };
    Ok(match key {
        wit::Key::Since(date) => Key::Since(day(date)?),
        wit::Key::Before(date) => Key::Before(day(date)?),
        wit::Key::Sender(text) => Key::From(quoted(text)?),
        wit::Key::Recipient(text) => Key::To(quoted(text)?),
        wit::Key::Subject(text) => Key::Subject(quoted(text)?),
        wit::Key::Body(text) => Key::Body(quoted(text)?),
    })
}
