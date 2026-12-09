//! The account model; the roster of addresses is `instance.toml`'s, so no address and no I/O
//! live here.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::mail::account_email::AccountEmail;
use crate::mail::folders::Folders;
use crate::mail::kept::Kept;

/// Proton Mail, over `mbsync` against the local Proton Bridge daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proton {
    /// A group in the mbsync configuration: the inbox channel plus a `Sync Pull` sent channel.
    pub channel: String,
    /// The Bridge SMTP login.
    pub smtp_user: String,
    pub send_addresses: Vec<String>,
    /// Not just `Inbox`, since Proton's rules file mail into custom folders; it must match mbsync's
    /// `Patterns` (test-pinned), or a synced folder silently never reaches the queue.
    pub inbox_folders: Folders,
}

/// An account a `mailbox` plugin reads: the `[[plugins]]` table `plugin` pulls it, and the host
/// lands what it answers in the leaves declared here, refusing a message for any other leaf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByPlugin {
    /// The name of a `[[plugins]]` table of the instance; no two accounts name one.
    pub plugin: String,
    pub inbox_folders: Folders,
    /// Searchable and never queued, such as the sent mail.
    #[serde(default)]
    pub kept_folders: Vec<Kept>,
}

/// Tagged on `sync`, so one strategy's fields are refused under another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "sync", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Sync {
    /// Gmail through lieer, which tags its own mail.
    Gmail,
    /// Signed in from the box's card: mail through lieer, calendars through Google's API.
    Google,
    Proton(Proton),
    Plugin(ByPlugin),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailAccount {
    /// The canonical address — also the notmuch `From` and the triage key.
    pub email: AccountEmail,
    pub subdir: String,
    #[serde(flatten)]
    pub sync: Sync,
}

impl MailAccount {
    /// Wider than [`MailAccount::inbox_query`]: backfilled archives are searchable history, not
    /// triage input.
    #[must_use]
    pub fn query(&self) -> String {
        format!("path:{}/**", self.subdir)
    }

    /// The leaves the syncer may blanket-tag `+inbox`, empty for a strategy
    /// that carries its own tags.
    #[must_use]
    pub fn inbox_folders(&self) -> &[String] {
        match &self.sync {
            Sync::Gmail | Sync::Google => &[],
            Sync::Proton(proton) => proton.inbox_folders.as_slice(),
            Sync::Plugin(plugged) => plugged.inbox_folders.as_slice(),
        }
    }

    /// The leaves the syncer lands mail in and never tags `+inbox`, empty for a strategy that
    /// writes its own files.
    pub fn kept_folders(&self) -> impl Iterator<Item = &String> {
        self.kept().iter().map(Kept::leaf)
    }

    fn kept(&self) -> &[Kept] {
        match &self.sync {
            Sync::Gmail | Sync::Google | Sync::Proton(_) => &[],
            Sync::Plugin(plugged) => &plugged.kept_folders,
        }
    }

    /// Each leaf the syncer lands mail in, with its server folder.
    pub fn served_folders(&self) -> impl Iterator<Item = (&String, &String)> {
        (self.inbox_folders().iter())
            .map(|leaf| (leaf, leaf))
            .chain(self.kept().iter().map(|kept| (kept.leaf(), kept.folder())))
    }

    /// Narrower than [`MailAccount::query`], which would put years of sent mail in the queue.
    #[must_use]
    pub fn inbox_query(&self) -> String {
        match &self.sync {
            Sync::Gmail | Sync::Google => self.query(),
            Sync::Proton(Proton { inbox_folders, .. })
            | Sync::Plugin(ByPlugin { inbox_folders, .. }) => {
                leaves_query(&self.subdir, inbox_folders.as_slice())
            }
        }
    }

    /// Stored per-account state is named by it, so it must not change.
    #[must_use]
    pub fn slug(&self) -> String {
        slug_of(self.email.as_str())
    }

    /// The table of the plugin that reads this account, if one does.
    #[must_use]
    pub fn plugin(&self) -> Option<&ByPlugin> {
        match &self.sync {
            Sync::Plugin(by) => Some(by),
            Sync::Gmail | Sync::Google | Sync::Proton(_) => None,
        }
    }
}

/// The mail under any of `leaves` of the maildir `subdir`. Each leaf's path is quoted, since
/// notmuch reads an unquoted space (`Junk Email`) as the end of the term, which matches nothing.
#[must_use]
pub fn leaves_query<S: AsRef<str>>(subdir: &str, leaves: &[S]) -> String {
    let paths: Vec<String> = leaves
        .iter()
        .map(|leaf| {
            let path = format!("{subdir}/{}/**", leaf.as_ref()).replace('"', "\"\"");
            format!("path:\"{path}\"")
        })
        .collect();
    format!("({})", paths.join(" or "))
}

/// The filesystem-safe token an address's state and maildir folder are filed under
/// (`her@example.test` is `her-at-example-test`).
#[must_use]
pub fn slug_of(email: &str) -> String {
    email.replace('@', "-at-").replace('.', "-")
}

/// The leaf a search of older mail in `folder` lands in, apart from the routine sync's leaves.
#[must_use]
pub fn older_leaf(folder: &str) -> String {
    format!("{OLDER}{}", folder_slug(folder))
}

/// The prefix of every older leaf, which no declared folder of a plugin account may take.
const OLDER: &str = "older-";

/// A filesystem-safe token for a server folder name (`"Sent Items"` becomes
/// `"sent-items"`), used for maildir leaves and state files: runs of
/// non-alphanumerics become one dash, trimmed at both ends.
#[must_use]
pub fn folder_slug(folder: &str) -> String {
    let mut out = String::with_capacity(folder.len());
    let mut pending_dash = false;
    for ch in folder.chars() {
        let lowered = ch.to_ascii_lowercase();
        if lowered.is_ascii_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.push(lowered);
        } else {
            pending_dash = true;
        }
    }
    out
}

/// Which transport may send as an address; Proton's `send_addresses` resolve first, since a
/// Proton identity is also a send address and only the Bridge can send it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sender {
    /// The local Proton Bridge; the `From` may be any address the account holds.
    Proton {
        /// The Bridge login.
        smtp_user: String,
        from: String,
    },
    /// The Gmail API, borrowing lieer's stored grant (`gmail.modify` covers
    /// `messages.send`).
    Gmail {
        /// The maildir folder holding lieer's credential file.
        subdir: String,
        from: String,
    },
    /// The Gmail API, with an access token the box mints from the account's sign-in with
    /// Google, which it keeps itself.
    Google {
        /// The account's address, which is also the `From`.
        from: String,
    },
    /// The `[submission]` of the account's plugin table; the `From` must be the account's own
    /// address.
    Plugin {
        /// The `[[plugins]]` table that reads the account.
        plugin: String,
        from: String,
    },
}

impl Sender {
    #[must_use]
    pub fn from(&self) -> &str {
        match self {
            Sender::Proton { from, .. }
            | Sender::Gmail { from, .. }
            | Sender::Google { from }
            | Sender::Plugin { from, .. } => from,
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RosterError {
    /// Two accounts claim the same canonical address, the key triage runs on.
    #[error("two accounts claim the address {0:?}")]
    DuplicateEmail(String),
    /// Two accounts claim the same maildir folder; provenance is derived from
    /// where a message lives, so it would be a coin flip.
    #[error("two accounts claim the maildir folder {0:?}")]
    DuplicateSubdir(String),
    #[error("the Proton account {0:?} names no send addresses")]
    NoSendAddresses(String),
    #[error("{0:?} is not an email address")]
    Email(String),
    #[error("the account address {given:?} has a capital; write it as {folded:?}")]
    NotFolded {
        /// As written.
        given: String,
        folded: String,
    },
    /// Two accounts name one plugin table, whose cursor would then serve two mailboxes.
    #[error("two accounts are read by the plugin {0:?}")]
    DuplicatePlugin(String),
    #[error("the account {0:?} keeps a blank folder or one of its inbox folders")]
    KeptFolder(String),
    #[error(
        "the account {0:?} declares a folder named older-…, where a search of older mail lands"
    )]
    OlderFolder(String),
    #[error("an account's inbox_folders names no folder")]
    NoFolders,
    #[error("an account's inbox_folders names a blank folder")]
    BlankFolder,
}

/// An account as the journal names it: its place in the roster and how it syncs, never its
/// address, which a log line read every half hour for a year would otherwise repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountName {
    place: usize,
    strategy: &'static str,
}

impl std::fmt::Display for AccountName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "account {} ({})", self.place, self.strategy)
    }
}

/// Checked as a set by [`Roster::new`]: unique identities and folders, and one account for each
/// plugin table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<MailAccount>", into = "Vec<MailAccount>")]
pub struct Roster(Vec<MailAccount>);

impl TryFrom<Vec<MailAccount>> for Roster {
    type Error = RosterError;
    fn try_from(accounts: Vec<MailAccount>) -> Result<Self, RosterError> {
        Self::new(accounts)
    }
}

impl From<Roster> for Vec<MailAccount> {
    fn from(roster: Roster) -> Self {
        roster.0
    }
}

impl Roster {
    pub fn new(accounts: Vec<MailAccount>) -> Result<Self, RosterError> {
        let mut emails: BTreeSet<&str> = BTreeSet::new();
        let mut subdirs: BTreeSet<&str> = BTreeSet::new();
        let mut plugins: BTreeSet<&str> = BTreeSet::new();
        for account in &accounts {
            if !emails.insert(account.email.as_str()) {
                return Err(RosterError::DuplicateEmail(account.email.to_string()));
            }
            if !subdirs.insert(account.subdir.as_str()) {
                return Err(RosterError::DuplicateSubdir(account.subdir.clone()));
            }
            // Exhaustive so a new strategy must decide its invariant here.
            match &account.sync {
                Sync::Proton(proton) if proton.send_addresses.is_empty() => {
                    return Err(RosterError::NoSendAddresses(account.email.to_string()));
                }
                Sync::Plugin(plugged) if !plugins.insert(plugged.plugin.as_str()) => {
                    return Err(RosterError::DuplicatePlugin(plugged.plugin.clone()));
                }
                Sync::Plugin(plugged)
                    if plugged.kept_folders.iter().any(|kept| {
                        kept.folder().trim().is_empty()
                            || kept.leaf().trim().is_empty()
                            || plugged.inbox_folders.as_slice().contains(kept.leaf())
                    }) =>
                {
                    return Err(RosterError::KeptFolder(account.email.to_string()));
                }
                Sync::Plugin(plugged)
                    if (plugged.inbox_folders.as_slice().iter())
                        .chain(plugged.kept_folders.iter().map(Kept::leaf))
                        .any(|folder| folder.starts_with(OLDER)) =>
                {
                    return Err(RosterError::OlderFolder(account.email.to_string()));
                }
                Sync::Gmail | Sync::Google | Sync::Proton(_) | Sync::Plugin(_) => {}
            }
        }
        Ok(Self(accounts))
    }

    /// Every account, in the order the instance file named them.
    #[must_use]
    pub fn accounts(&self) -> &[MailAccount] {
        &self.0
    }

    /// Every account with the name a log line gives it, in the roster's order: an account held
    /// is an account named.
    pub fn names(&self) -> impl Iterator<Item = (AccountName, &MailAccount)> {
        self.0.iter().enumerate().map(|(at, account)| {
            let strategy = match account.sync {
                Sync::Gmail => "gmail",
                Sync::Google => "google",
                Sync::Proton(_) => "proton",
                Sync::Plugin(_) => "plugin",
            };
            (
                AccountName {
                    place: at + 1,
                    strategy,
                },
                account,
            )
        })
    }

    /// The `[[plugins]]` tables that read accounts: mailboxes, which the mail sync runs.
    pub fn plugins(&self) -> impl Iterator<Item = &str> {
        self.0.iter().filter_map(|account| match &account.sync {
            Sync::Plugin(by) => Some(by.plugin.as_str()),
            Sync::Gmail | Sync::Google | Sync::Proton(_) => None,
        })
    }

    /// A filter naming an absent account is a refusal, not an empty page: the two look identical
    /// and mean opposite things.
    #[must_use]
    pub fn named(&self, email: &str) -> Option<&MailAccount> {
        self.0
            .iter()
            .find(|account| account.email.as_str() == email)
    }

    /// Which transport may send as `address`, or `None` when nothing may; the
    /// order is [`Sender`]'s.
    #[must_use]
    pub fn sending(&self, address: &str) -> Option<Sender> {
        for account in &self.0 {
            if let Sync::Proton(proton) = &account.sync
                && proton
                    .send_addresses
                    .iter()
                    .any(|held| held.eq_ignore_ascii_case(address))
            {
                return Some(Sender::Proton {
                    smtp_user: proton.smtp_user.clone(),
                    from: address.to_owned(),
                });
            }
        }
        for account in &self.0 {
            if !account.email.is(address) {
                continue;
            }
            return match &account.sync {
                Sync::Gmail => Some(Sender::Gmail {
                    subdir: account.subdir.clone(),
                    from: account.email.to_string(),
                }),
                Sync::Google => Some(Sender::Google {
                    from: account.email.to_string(),
                }),
                Sync::Plugin(by) => Some(Sender::Plugin {
                    plugin: by.plugin.clone(),
                    from: account.email.to_string(),
                }),
                Sync::Proton(_) => None,
            };
        }
        None
    }

    /// Every address this roster can send from, sorted, so a refusal can name
    /// the paths that exist.
    #[must_use]
    pub fn sendable(&self) -> Vec<String> {
        let mut out: BTreeSet<String> = BTreeSet::new();
        for account in &self.0 {
            match &account.sync {
                Sync::Gmail | Sync::Google | Sync::Plugin(_) => {
                    out.insert(account.email.to_string());
                }
                Sync::Proton(proton) => {
                    out.extend(proton.send_addresses.iter().cloned());
                }
            }
        }
        out.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gmail(email: &str, subdir: &str) -> MailAccount {
        MailAccount {
            email: crate::mail::account_email::AccountEmail::new(email)
                .expect("a lower-case address"),
            subdir: subdir.to_owned(),
            sync: Sync::Gmail,
        }
    }

    fn plugged(email: &str, subdir: &str) -> MailAccount {
        MailAccount {
            email: crate::mail::account_email::AccountEmail::new(email)
                .expect("a lower-case address"),
            subdir: subdir.to_owned(),
            sync: Sync::Plugin(ByPlugin {
                plugin: format!("table-{subdir}"),
                inbox_folders: crate::mail::folders::Folders::inbox(),
                kept_folders: Vec::new(),
            }),
        }
    }

    fn proton(email: &str, subdir: &str) -> MailAccount {
        MailAccount {
            email: crate::mail::account_email::AccountEmail::new(email)
                .expect("a lower-case address"),
            subdir: subdir.to_owned(),
            sync: Sync::Proton(Proton {
                channel: "proton-all".to_owned(),
                smtp_user: "someone@proton.test".to_owned(),
                send_addresses: vec![email.to_owned(), "other@example.test".to_owned()],
                inbox_folders: crate::mail::folders::Folders::new(vec![
                    "Inbox".to_owned(),
                    "Folders/example".to_owned(),
                ])
                .expect("named folders"),
            }),
        }
    }

    /// A log line names an account by its place and strategy, never by its address.
    #[test]
    fn an_account_is_named_by_its_place_never_its_address() {
        let roster = Roster::new(vec![
            gmail("one@example.test", "one"),
            plugged("two@example.test", "two"),
        ])
        .expect("a roster");
        let named: Vec<String> = roster.names().map(|(name, _)| name.to_string()).collect();
        assert_eq!(
            named.len(),
            roster.accounts().len(),
            "every account is named"
        );
        let (name, _) = roster.names().nth(1).expect("the second account");
        assert_eq!(name.to_string(), "account 2 (plugin)");
        assert!(named.iter().all(|n| !n.contains('@')));
    }

    #[test]
    fn slugs_flatten_punctuation_and_carry_no_edge_dashes() {
        assert_eq!(
            plugged("ada@university.example", "study").slug(),
            "ada-at-university-example".to_owned()
        );
        for (folder, slug) in [
            ("Sent Items", "sent-items"),
            ("INBOX", "inbox"),
            ("robotics/worldwide", "robotics-worldwide"),
            (" [Gmail]/Sent Mail ", "gmail-sent-mail"),
            ("---", ""),
        ] {
            assert_eq!(folder_slug(folder), slug, "{folder:?}");
        }
    }

    #[test]
    fn the_send_identity_resolves_proton_before_an_account_match() {
        let roster = Roster::new(vec![
            gmail("her@gmail.test", "her-gmail"),
            plugged("her@study.test", "study"),
            proton("contact@example.test", "contact"),
        ])
        .expect("a roster");

        assert_eq!(
            roster.sending("contact@example.test"),
            Some(Sender::Proton {
                smtp_user: "someone@proton.test".to_owned(),
                from: "contact@example.test".to_owned(),
            })
        );
        // An alias the Proton account holds but that is nobody's identity.
        assert_eq!(
            roster.sending("other@example.test"),
            Some(Sender::Proton {
                smtp_user: "someone@proton.test".to_owned(),
                from: "other@example.test".to_owned(),
            })
        );
        assert_eq!(
            roster.sending("her@study.test"),
            Some(Sender::Plugin {
                plugin: "table-study".to_owned(),
                from: "her@study.test".to_owned(),
            })
        );
        assert_eq!(
            roster.sending("her@gmail.test"),
            Some(Sender::Gmail {
                subdir: "her-gmail".to_owned(),
                from: "her@gmail.test".to_owned(),
            })
        );
    }

    /// A Google account sends on the box's own token, never through lieer's file.
    #[test]
    fn a_google_account_sends_on_the_boxs_own_grant() {
        let roster = Roster::new(vec![MailAccount {
            email: AccountEmail::new("gwen@example.test").expect("a lower-case address"),
            subdir: "gwen".to_owned(),
            sync: Sync::Google,
        }])
        .expect("a roster");
        assert_eq!(
            roster.sending("gwen@example.test"),
            Some(Sender::Google {
                from: "gwen@example.test".to_owned(),
            })
        );
    }

    #[test]
    fn an_unknown_address_has_no_send_path_and_the_roster_says_which_do() {
        let roster = Roster::new(vec![
            gmail("her@gmail.test", "her-gmail"),
            proton("contact@example.test", "contact"),
        ])
        .expect("a roster");
        assert_eq!(roster.sending("stranger@example.test"), None);
        assert_eq!(
            roster.sendable(),
            vec![
                "contact@example.test".to_owned(),
                "her@gmail.test".to_owned(),
                "other@example.test".to_owned(),
            ]
        );
    }
}
