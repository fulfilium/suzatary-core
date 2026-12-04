use std::path::{Path, PathBuf};

use suzatary_mail::mail::imap::{ImapError, Maildir};
use suzatary_os::present::Present as _;

use crate::Received;

/// One maildir leaf, `~/Mail/<subdir>/<leaf>`, in the layout `notmuch new` walks. It lists and
/// creates; the one way to write a message into it is its [`Leaf`], which holds the call's
/// [`Received`].
pub struct Folder {
    path: PathBuf,
}

/// A [`Folder`] that writes only bytes its call's [`Received`] holds: the one writer of a
/// message into a maildir, whoever pulled it.
pub struct Leaf<'r> {
    folder: &'r Folder,
    received: &'r Received,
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

impl Folder {
    /// This leaf as a writer of what `received` holds.
    #[must_use]
    pub fn leaf<'r>(&'r self, received: &'r Received) -> Leaf<'r> {
        Leaf {
            folder: self,
            received,
        }
    }

    /// Every file name under `new/` and `cur/`.
    pub fn file_names(&self) -> Result<Vec<String>, ImapError> {
        Ok(self
            .files()?
            .iter()
            .filter_map(|path| path.file_name())
            // Lossy rather than skipped: a non-UTF-8 name is another syncer's file, still real
            // mail.
            .map(|name| name.to_string_lossy().into_owned())
            .collect())
    }

    /// Callers hold bytes the law admitted: [`Leaf`] and the lander.
    pub(super) fn deliver(&self, name: &str, unread: bool, raw: &[u8]) -> Result<(), ImapError> {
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
}

impl Maildir for Leaf<'_> {
    fn write(&self, name: &str, unread: bool, raw: &[u8]) -> Result<(), ImapError> {
        self.received
            .admit(&[raw])
            .map_err(|forged| ImapError::Maildir {
                what: "written",
                why: forged.to_string(),
            })?;
        self.folder.deliver(name, unread, raw)
    }

    fn file_names(&self) -> Result<Vec<String>, ImapError> {
        self.folder.file_names()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        suzatary_testkit::this_test().join(format!("folder-{tag}"))
    }

    fn received(held: &[&[u8]]) -> Received {
        let received = Received::default();
        for bytes in held {
            received.literal(bytes);
        }
        received
    }

    /// A refetch never gives notmuch two copies of one message.
    #[test]
    fn writing_the_same_name_twice_leaves_one_file() {
        let root = scratch("write-idempotent");
        let folder = Folder::new(&root);
        folder.ensure().expect("ensure");
        let received = received(&[b"first", b"second"]);
        let leaf = folder.leaf(&received);

        leaf.write("same.ms", true, b"first").expect("first write");
        leaf.write("same.ms", true, b"second")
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
        let received = received(&[b"hello unread", b"hello read"]);
        let leaf = folder.leaf(&received);

        leaf.write("unread.ms", true, b"hello unread")
            .expect("writes unread");
        leaf.write("read.ms:2,S", false, b"hello read")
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
        let received = received(&[b"a", b"b"]);
        let leaf = folder.leaf(&received);
        leaf.write("in-new.ms", true, b"a").expect("writes new/");
        leaf.write("in-cur.ms:2,S", false, b"b")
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
        let received = received(&[b"a", b"b"]);
        let leaf = folder.leaf(&received);
        leaf.write("a.ms", true, b"a").expect("writes");
        leaf.write("b.ms:2,S", false, b"b").expect("writes");

        let tmp_entries: Vec<_> = std::fs::read_dir(root.join("tmp"))
            .expect("reads tmp/")
            .collect();
        assert!(
            tmp_entries.is_empty(),
            "tmp/ should be empty after a write lands"
        );
    }

    /// The door is the law: bytes the call did not receive reach no file.
    #[test]
    fn bytes_the_call_did_not_receive_are_not_written() {
        let root = scratch("forged");
        let folder = Folder::new(&root);
        folder.ensure().expect("ensure");
        let received = received(&[b"sent by the server"]);

        let refused = folder
            .leaf(&received)
            .write("forged.ms", true, b"a plugin's own words")
            .expect_err("refused");

        assert!(refused.to_string().contains("no bytes this call received"));
        assert!(folder.file_names().expect("listed").is_empty());
    }
}
