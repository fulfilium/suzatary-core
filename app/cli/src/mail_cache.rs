//! Deletes the mail this box kept for a removed account, on the card's wider yes, under the
//! sync's hold.

use std::path::PathBuf;

use suzatary_io_access::run::{Cmd, succeed};
use suzatary_mail::mail::account::MailAccount;
use suzatary_mail::mail::cache::Forgot;
use suzatary_os::present::Present as _;

/// How long telling the index may take before the delete answers that it will at the next sync.
const REINDEX: std::time::Duration = std::time::Duration::from_mins(2);

/// Each account's mail under the mail root, one folder per account, and the index over it.
pub struct MailCache {
    root: PathBuf,
    notmuch: PathBuf,
    config: Option<PathBuf>,
    /// The sync's hold, taken for the delete and the index, so a sync begun before the tap
    /// cannot pull the account's mail back after it.
    lock: PathBuf,
}

impl MailCache {
    /// `config` `None` reads the notmuch config its environment names.
    #[must_use]
    pub fn new(root: PathBuf, notmuch: PathBuf, config: Option<PathBuf>, lock: PathBuf) -> Self {
        Self {
            root,
            notmuch,
            config,
            lock,
        }
    }

    #[must_use]
    pub fn of(instance: &crate::instance::Instance) -> Self {
        Self::new(
            instance.mail.root.clone(),
            instance.mail.notmuch.clone(),
            instance.mail.notmuch_config.clone(),
            suzatary_io_mail::sync::lock(&instance.paths.imap_state),
        )
    }

    /// No hook runs, since a hook may sync.
    fn reindex(&self) -> Result<(), String> {
        let command = suzatary_io_mail::mailbox::indexed_by(
            Cmd::new(&self.notmuch)
                .args(["new", "--no-hooks"])
                .timeout(REINDEX),
            self.config.as_deref(),
        );
        succeed(&command)
            .map(drop)
            .map_err(|failed| failed.to_string())
    }
}

impl MailCache {
    fn mail(&self, account: &MailAccount) -> Forgot {
        // Only a plain folder name is joined, so a delete never reaches outside the mail root.
        let Some(folder) = suzatary_mail::mail::cache::folder(account) else {
            return Forgot::Failed {
                why: format!(
                    "{:?} is not a folder its mail could be kept in",
                    account.subdir
                ),
            };
        };
        match std::fs::remove_dir_all(self.root.join(folder)).present() {
            Ok(None) => Forgot::NotKept,
            Err(failed) => Forgot::Failed {
                why: failed.to_string(),
            },
            // Before the tap answers: a message the index names but the maildir lacks makes
            // `notmuch show` fail for every mail reading.
            Ok(Some(())) => match self.reindex() {
                Ok(()) => Forgot::Deleted {
                    folder: folder.to_owned(),
                },
                Err(why) => Forgot::DeletedIndexStale {
                    folder: folder.to_owned(),
                    why,
                },
            },
        }
    }
}

impl suzatary_mail::mail::cache::Forget for MailCache {
    fn forget(&self, account: &MailAccount) -> Forgot {
        match suzatary_os::durable::hold(&self.lock) {
            Ok(_held) => self.mail(account),
            Err(held) => Forgot::Failed {
                why: format!("the sync's hold: {held}"),
            },
        }
    }
}

/// A server that keeps no mail, as a test's is.
pub struct Unkept;

impl suzatary_mail::mail::cache::Forget for Unkept {
    fn forget(&self, _: &MailAccount) -> Forgot {
        Forgot::Failed {
            why: "this server keeps no mail".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use suzatary_mail::mail::cache::Forget as _;
    use suzatary_testkit::world::mail::plugged;

    use super::*;

    #[test]
    fn forgetting_deletes_one_account_s_folder_and_nothing_else() {
        let root = suzatary_testkit::scratch("mail-cache");
        for folder in [
            "ada-at-example-test",
            "bo-at-example-test",
            "cy-at-example-test",
        ] {
            std::fs::create_dir_all(root.path().join(folder).join("cur")).expect("a maildir");
        }
        let lock = root.path().join("state").join("sync.lock");
        let cache = MailCache::new(root.path().to_path_buf(), "true".into(), None, lock.clone());
        let gone = |cache: &MailCache, subdir: &str| {
            let account = plugged("ada@example.test", subdir);
            cache.forget(&account)
        };
        assert_eq!(
            gone(&cache, "ada-at-example-test"),
            Forgot::Deleted {
                folder: "ada-at-example-test".to_owned()
            }
        );
        assert!(!root.path().join("ada-at-example-test").exists());
        assert!(root.path().join("bo-at-example-test").exists());
        assert!(matches!(gone(&cache, ".."), Forgot::Failed { .. }));
        assert!(root.path().join("bo-at-example-test").exists());
        assert_eq!(gone(&cache, "ada-at-example-test"), Forgot::NotKept);
        let stale = MailCache::new(root.path().to_path_buf(), "false".into(), None, lock);
        assert!(matches!(
            gone(&stale, "cy-at-example-test"),
            Forgot::DeletedIndexStale { .. }
        ));
        assert!(!root.path().join("cy-at-example-test").exists());
    }
}
