use std::path::{Path, PathBuf};

use suzatary_mail::mail::imap::{ImapError, Maildir};
use suzatary_os::present::Present as _;

/// One maildir leaf, `~/Mail/<subdir>/<leaf>`, in the layout `notmuch new` walks.
pub struct Folder {
    path: PathBuf,
}

impl Folder {
    /// Bind to a directory without touching it; [`Folder::ensure`] makes it.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Create `new/`, `cur/` and `tmp/` under this leaf, idempotently.
    pub fn ensure(&self) -> Result<(), ImapError> {
        for leaf in ["new", "cur", "tmp"] {
            std::fs::create_dir_all(self.path.join(leaf)).map_err(|error| ImapError::Maildir {
                what: "written",
                why: format!("creating {}/{leaf}: {error}", self.path.display()),
            })?;
        }
        Ok(())
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Every file under `new/` and `cur/`, in any order; none for a leaf not yet made.
    pub fn files(&self) -> Result<Vec<PathBuf>, ImapError> {
        let mut files = Vec::new();
        for leaf in ["new", "cur"] {
            let dir = self.path.join(leaf);
            let Some(entries) =
                std::fs::read_dir(&dir)
                    .present()
                    .map_err(|error| ImapError::Maildir {
                        what: "read",
                        why: format!("listing {}: {error}", dir.display()),
                    })?
            else {
                continue;
            };
            for entry in entries {
                let entry = entry.map_err(|error| ImapError::Maildir {
                    what: "read",
                    why: format!("reading an entry under {}: {error}", dir.display()),
                })?;
                files.push(entry.path());
            }
        }
        Ok(files)
    }
}

impl Maildir for Folder {
    fn write(&self, name: &str, unread: bool, raw: &[u8]) -> Result<(), ImapError> {
        let leaf = if unread { "new" } else { "cur" };
        let landed = self.path.join(leaf).join(name);
        // Synced before the caller records the UID as fetched: a power cut never loses a
        // message the state says it holds.
        suzatary_os::durable::deliver(
            &landed,
            &self.path.join("tmp"),
            raw,
            suzatary_os::durable::Mode::Private,
        )
        .map_err(|error| ImapError::Maildir {
            what: "written",
            why: format!("delivering {}: {error}", landed.display()),
        })
    }

    fn file_names(&self) -> Result<Vec<String>, ImapError> {
        Ok(self
            .files()?
            .iter()
            .filter_map(|path| path.file_name())
            // Lossy rather than skipped: a non-UTF-8 name is another syncer's file, still real
            // mail.
            .map(|name| name.to_string_lossy().into_owned())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use suzatary_base::capability::{ImapToken, Secret};
    use suzatary_mail::mail::account_email::AccountEmail;
    use suzatary_mail::mail::imap::{INBOX, Pull, SyncState, maildir_name, pull};
    use suzatary_plugin::imap::scripted::{Log, Mailbox, Scripted};

    use crate::dial::{Dialled, outlook};

    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        suzatary_testkit::this_test().join(format!("folder-{tag}"))
    }

    /// A refetch never gives notmuch two copies of one message.
    #[test]
    fn writing_the_same_name_twice_leaves_one_file() {
        let root = scratch("write-idempotent");
        let folder = Folder::new(&root);
        folder.ensure().expect("ensure");

        folder
            .write("same.ms", true, b"first")
            .expect("first write");
        folder
            .write("same.ms", true, b"second")
            .expect("second write");

        let new_entries: Vec<_> = std::fs::read_dir(root.join("new"))
            .expect("reads new/")
            .collect();
        assert_eq!(new_entries.len(), 1, "exactly one file, not two");
        assert_eq!(
            std::fs::read(root.join("new").join("same.ms")).expect("reads it back"),
            b"second",
            "the rewrite's bytes win"
        );
    }

    #[test]
    fn pull_writes_exactly_what_maildir_name_says_it_should() {
        let root = scratch("pull-payoff");
        let folder = Folder::new(&root);
        folder.ensure().expect("ensure");

        let held = [b"one".to_vec(), b"two".to_vec(), b"three".to_vec()];
        let server = Scripted::new(Log::default(), vec![Mailbox::numbered(INBOX, held.clone())]);
        let (endpoint, grant) = outlook().expect("the box's grant");
        let ada = AccountEmail::new("ada@example.test").expect("an address");
        let connected = server.connected(&endpoint, &grant).expect("a read grant");
        let token = ImapToken::from_refresh(Secret::new("t"));
        let mut session = Dialled::new(connected, &ada, token)
            .session()
            .expect("a sign-in");

        let done = pull(
            &mut session,
            &folder,
            SyncState::default(),
            &Pull::Window {
                folder: INBOX.to_owned(),
                since: chrono::NaiveDate::from_ymd_opt(2026, 9, 1).expect("a date"),
            },
        )
        .expect("a pull");
        assert_eq!(done.fetched, 3);

        let mut expected: Vec<String> = (1..)
            .zip(&held)
            .map(|(uid, raw)| maildir_name(raw, uid, true))
            .collect();
        expected.sort();

        let mut landed = folder.file_names().expect("lists what pull wrote");
        landed.sort();

        assert_eq!(landed, expected);
    }

    #[test]
    fn ensure_creates_the_three_subdirectories_and_is_idempotent() {
        let root = scratch("ensure");
        let folder = Folder::new(&root);
        folder.ensure().expect("creates the three directories");
        for leaf in ["new", "cur", "tmp"] {
            assert!(root.join(leaf).is_dir(), "{leaf}/ should exist");
        }
        folder.ensure().expect("ensure is idempotent");
    }

    #[test]
    fn an_unread_write_lands_in_new_and_a_read_write_lands_in_cur() {
        let root = scratch("write-split");
        let folder = Folder::new(&root);
        folder.ensure().expect("ensure");

        folder
            .write("unread.ms", true, b"hello unread")
            .expect("writes unread");
        folder
            .write("read.ms:2,S", false, b"hello read")
            .expect("writes read");

        assert_eq!(
            std::fs::read(root.join("new").join("unread.ms")).expect("reads new/"),
            b"hello unread"
        );
        assert_eq!(
            std::fs::read(root.join("cur").join("read.ms:2,S")).expect("reads cur/"),
            b"hello read"
        );
        assert!(!root.join("cur").join("unread.ms").exists());
        assert!(!root.join("new").join("read.ms:2,S").exists());
    }

    #[test]
    fn file_names_sees_both_directories_and_is_empty_for_a_folder_that_does_not_exist() {
        let root = scratch("file-names");
        let folder = Folder::new(&root);

        assert_eq!(
            folder.file_names().expect("an empty list, not an error"),
            Vec::<String>::new()
        );

        folder.ensure().expect("ensure");
        folder.write("in-new.ms", true, b"a").expect("writes new/");
        folder
            .write("in-cur.ms:2,S", false, b"b")
            .expect("writes cur/");

        let mut names = folder.file_names().expect("lists both directories");
        names.sort();
        assert_eq!(
            names,
            vec!["in-cur.ms:2,S".to_owned(), "in-new.ms".to_owned()]
        );
    }

    #[test]
    fn nothing_is_left_behind_in_tmp() {
        let root = scratch("tmp-clean");
        let folder = Folder::new(&root);
        folder.ensure().expect("ensure");
        folder.write("a.ms", true, b"a").expect("writes");
        folder.write("b.ms:2,S", false, b"b").expect("writes");

        let tmp_entries: Vec<_> = std::fs::read_dir(root.join("tmp"))
            .expect("reads tmp/")
            .collect();
        assert!(
            tmp_entries.is_empty(),
            "tmp/ should be empty after a write lands"
        );
    }
}
