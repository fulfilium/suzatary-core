//! Searching each account's mail server for mail older than the routine sync's window: the
//! interpreter of `suzatary_triage::mail::older_mail::OlderMail`.
//!
//! - A Proton account is not searched: the Bridge offers no server search.
//! - An account a plugin reads is asked [`Ask::Older`], and its answer lands in the older leaf of
//!   each folder it names ([`suzatary_plugin::land::Older`]).
//!
//! Every leaf lands read and outside the `+inbox` tagging, so nothing pulled enters the triage
//! queue; the pull runs under the sync's hold, and the index runs once, after every account.

use std::path::PathBuf;
use std::sync::Arc;

use suzatary_mail::mail::account::{ByPlugin, MailAccount, Roster, Sync};
use suzatary_triage::mail::older::{
    self, AccountOlder, Found, MAX_MATCHES, Matched, OlderQuery, Outcome, Range, Unsearched,
};
use suzatary_triage::mail::older_mail::OlderMail;
use suzatary_triage::mail::verbs::Summary;

use crate::mailbox::dedup::canonical_hash;
use crate::plugged::Mailboxes;
use suzatary_plugin::Ask;
use suzatary_plugin::land::Mailbox;

pub trait Index: Send + std::marker::Sync {
    /// Index every file written since the last run.
    fn index(&self) -> Result<(), String>;

    /// The rows the index holds for these Message-IDs, newest first; none for none.
    fn rows(&self, ids: &[String]) -> Result<Vec<Summary>, String>;
}

/// The box's notmuch: indexed as a sync indexes it, read as `search` reads it.
pub struct Notmuched {
    syncer: crate::sync::Syncer,
    mail: crate::mailbox::Notmuch,
}

impl Notmuched {
    #[must_use]
    pub fn new(syncer: crate::sync::Syncer, mail: crate::mailbox::Notmuch) -> Self {
        Self { syncer, mail }
    }
}

impl Index for Notmuched {
    fn index(&self) -> Result<(), String> {
        self.syncer.index().map(|_| ())
    }

    fn rows(&self, ids: &[String]) -> Result<Vec<Summary>, String> {
        rows_of(&self.mail, ids)
    }
}

/// `ids`' rows as `search` answers them; none for none, never the whole corpus.
fn rows_of(mail: &crate::mailbox::Notmuch, ids: &[String]) -> Result<Vec<Summary>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    mail.summaries(
        &crate::mailbox::by_id_query(ids.iter().map(String::as_str)),
        None,
    )
    .map_err(|failed| failed.to_string())
}

/// Every account's server, its leaves under `mail_root`, its states under `state_dir`.
pub struct Servers<I> {
    roster: Roster,
    mail_root: PathBuf,
    state_dir: PathBuf,
    index: I,
    mailboxes: Arc<dyn Mailboxes>,
}

impl<I> std::fmt::Debug for Servers<I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Servers")
            .field("mail_root", &self.mail_root)
            .finish_non_exhaustive()
    }
}

/// What one account's pull wrote, before the index is asked for its rows.
struct Landed {
    folders: Vec<String>,
    matched: Matched,
    already: usize,
    ids: Vec<String>,
    unnamed: usize,
    too_large: usize,
    beyond: usize,
    /// The index query of where it landed.
    local: String,
}

impl Landed {
    fn count(&self) -> usize {
        self.ids.len() + self.unnamed
    }
}

fn message_id(raw: &[u8]) -> Option<String> {
    mail_parser::MessageParser::default()
        .parse_headers(raw)
        .as_ref()
        .and_then(mail_parser::Message::message_id)
        .map(str::to_owned)
}

fn failed(why: impl std::fmt::Display) -> Unsearched {
    Unsearched::Failed(why.to_string())
}

impl<I: Index> Servers<I> {
    #[must_use]
    pub fn new(
        roster: Roster,
        (mail_root, state_dir): (impl Into<PathBuf>, impl Into<PathBuf>),
        index: I,
        mailboxes: Arc<dyn Mailboxes>,
    ) -> Self {
        Self {
            roster,
            mail_root: mail_root.into(),
            state_dir: state_dir.into(),
            index,
            mailboxes,
        }
    }

    fn one(&self, email: &str, query: &OlderQuery, range: Range) -> Result<Landed, Unsearched> {
        let account = self
            .roster
            .named(email)
            .ok_or_else(|| failed(format!("{email} is not on this deployment's roster")))?;
        match &account.sync {
            Sync::Plugin(plugged) => self.plugged((account, plugged), query, range),
            Sync::Proton(_) => Err(Unsearched::NoServerSearch(account.email.to_string())),
        }
    }

    /// Ask the account's plugin, and land the newest [`MAX_MATCHES`] of its answer in the older
    /// leaves. The answer says nothing of what the server matched beyond it.
    fn plugged(
        &self,
        (account, plugged): (&MailAccount, &ByPlugin),
        query: &OlderQuery,
        range: Range,
    ) -> Result<Landed, Unsearched> {
        let ask = Ask::Older(older::imap_criteria(query, range)?.keys().to_vec());
        let answer = crate::plugged::ask(self.mailboxes.as_ref(), (account, plugged), &ask, None)
            .map_err(failed)?;
        let matched = Matched::AtLeast(answer.count());
        let (newest, beyond) = answer.newest(MAX_MATCHES);
        let older = Mailbox::of(&self.mail_root, account).older();
        let admitted = newest.admit_older(&older).map_err(failed)?;
        let (mut ids, mut unnamed) = (Vec::new(), 0);
        let wrote = (admitted.batch)
            .write(canonical_hash, |raw| match message_id(raw) {
                Some(id) => ids.push(id),
                None => unnamed += 1,
            })
            .map_err(failed)?;
        Ok(Landed {
            folders: admitted.searched,
            matched,
            already: wrote.held,
            ids,
            unnamed,
            too_large: 0,
            beyond,
            local: older.query(),
        })
    }

    fn answered(&self, landed: Landed, indexed: &Result<(), String>) -> Outcome {
        if let Err(why) = indexed
            && landed.count() > 0
        {
            return Outcome::NotSearched(failed(format!(
                "{} messages were pulled into {} and the index could not take them: {why}",
                landed.count(),
                landed.local
            )));
        }
        match self.index.rows(&landed.ids) {
            Ok(pulled) => Outcome::Searched(Found {
                folders: landed.folders,
                matched: landed.matched,
                already_here: landed.already,
                pulled,
                unnamed: landed.unnamed,
                too_large: landed.too_large,
                beyond_cap: landed.beyond,
                local: landed.local,
            }),
            Err(why) => Outcome::NotSearched(failed(format!(
                "{} messages were pulled into {} and could not be read back: {why}",
                landed.count(),
                landed.local
            ))),
        }
    }
}

impl<I: Index> OlderMail for Servers<I> {
    fn search_older(
        &self,
        accounts: &[String],
        query: &OlderQuery,
        range: Range,
    ) -> Vec<AccountOlder> {
        // The sync's hold, so a removed account's mail deleted meanwhile is not pulled back.
        let held = suzatary_os::durable::hold(&crate::sync::lock(&self.state_dir));
        let landed: Vec<(String, Result<Landed, Unsearched>)> = accounts
            .iter()
            .map(|account| {
                let landed = match &held {
                    Ok(_) => self.one(account, query, range),
                    Err(why) => Err(failed(format!("the sync's hold could not be taken: {why}"))),
                };
                (account.clone(), landed)
            })
            .collect();
        let indexed = if landed
            .iter()
            .any(|(_, landed)| landed.as_ref().is_ok_and(|landed| landed.count() > 0))
        {
            self.index.index()
        } else {
            Ok(())
        };
        drop(held);
        landed
            .into_iter()
            .map(|(account, landed)| AccountOlder {
                account,
                outcome: match landed {
                    Ok(landed) => self.answered(landed, &indexed),
                    Err(why) => Outcome::NotSearched(why),
                },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use chrono::NaiveDate;
    use suzatary_mail::mail::account::Proton;

    use super::*;

    const ADA: &str = "ada@example.test";
    const PROTON: &str = "pat@example.test";

    fn scratch(tag: &str) -> PathBuf {
        let dir = suzatary_testkit::this_test().join(format!("older-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        dir
    }

    use suzatary_mail::mail::account_email::AccountEmail;
    use suzatary_mail::mail::folders::Folders;

    fn roster() -> Roster {
        Roster::new(vec![
            MailAccount {
                email: AccountEmail::new(ADA).expect("a lower-case address"),
                subdir: "ada".to_owned(),
                sync: Sync::Plugin(ByPlugin {
                    plugin: "microsoft".to_owned(),
                    inbox_folders: Folders::inbox(),
                    kept_folders: Vec::new(),
                }),
            },
            MailAccount {
                email: AccountEmail::new(PROTON).expect("a lower-case address"),
                subdir: "pat".to_owned(),
                sync: Sync::Proton(Proton {
                    channel: "pat".to_owned(),
                    smtp_user: PROTON.to_owned(),
                    send_addresses: vec![PROTON.to_owned()],
                    inbox_folders: Folders::inbox(),
                }),
            },
        ])
        .expect("a roster")
    }

    fn day(text: &str) -> NaiveDate {
        suzatary_base::day::parse_day(text).expect("a date")
    }

    fn range() -> Range {
        Range::older(day("2023-01-01"), None, day("2026-10-10")).expect("a range")
    }

    fn query(text: &str) -> OlderQuery {
        text.parse().expect("a query")
    }

    /// The index as a log of its runs, answering a row per Message-ID it is asked for.
    #[derive(Default)]
    struct Logged {
        runs: Mutex<usize>,
    }

    impl Index for Logged {
        fn index(&self) -> Result<(), String> {
            *self.runs.lock().expect("the runs") += 1;
            Ok(())
        }

        fn rows(&self, ids: &[String]) -> Result<Vec<Summary>, String> {
            Ok(ids
                .iter()
                .map(|id| Summary {
                    hash: String::new(),
                    id: id.clone(),
                    sender: String::new(),
                    title: String::new(),
                    timestamp: None,
                    container: String::new(),
                    sources: 1,
                    held: suzatary_held::held_value::Kinds::empty(),
                })
                .collect())
        }
    }

    fn servers<I: Index>(root: &Path, index: I) -> Servers<I> {
        Servers::new(
            roster(),
            (root.join("Mail"), root.join("state")),
            index,
            Arc::new(crate::plugged::NoPlugin),
        )
    }

    /// A non-ASCII term is not put to a plugin's IMAP server, and a Proton account is not
    /// searched; neither asks a server anything.
    #[test]
    fn what_cannot_be_asked_is_not_searched_and_says_why() {
        let root = scratch("unsearched");
        let older = servers(&root, Logged::default());
        let answer = older.search_older(
            &[ADA.to_owned(), PROTON.to_owned()],
            &query("subject:équipe"),
            range(),
        );
        assert!(matches!(
            &answer[0].outcome,
            Outcome::NotSearched(Unsearched::Untranslatable(_))
        ));
        assert!(matches!(
            &answer[1].outcome,
            Outcome::NotSearched(Unsearched::NoServerSearch(_))
        ));
        let said = older::coverage(range(), &answer);
        assert!(said.contains(&format!("{ADA}: not searched")), "{said}");
        assert!(said.contains(&format!("{PROTON}: not searched")), "{said}");
    }
}
