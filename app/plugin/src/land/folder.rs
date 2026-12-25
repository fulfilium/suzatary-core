use std::path::{Path, PathBuf};

use suzatary_os::present::Present as _;

/// A maildir could not be read or written; it is a rebuildable cache.
#[derive(Debug, thiserror::Error)]
#[error("the maildir could not be {what}: {why}")]
pub struct MaildirError {
    /// "read" or "written".
    pub what: &'static str,
    pub why: String,
}

/// One maildir leaf, `~/Mail/<subdir>/<leaf>`, in the layout `notmuch new` walks. It lists and
/// creates; the lander alone writes a message into it.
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
    pub fn ensure(&self) -> Result<(), MaildirError> {
        for leaf in ["new", "cur", "tmp"] {
            std::fs::create_dir_all(self.path.join(leaf)).map_err(|error| MaildirError {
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
    pub fn files(&self) -> Result<Vec<PathBuf>, MaildirError> {
        let mut files = Vec::new();
        for leaf in ["new", "cur"] {
            let dir = self.path.join(leaf);
            let Some(entries) =
                std::fs::read_dir(&dir)
                    .present()
                    .map_err(|error| MaildirError {
                        what: "read",
                        why: format!("listing {}: {error}", dir.display()),
                    })?
            else {
                continue;
            };
            for entry in entries {
                let entry = entry.map_err(|error| MaildirError {
                    what: "read",
                    why: format!("reading an entry under {}: {error}", dir.display()),
                })?;
                files.push(entry.path());
            }
        }
        Ok(files)
    }

    /// The caller holds bytes the law admitted.
    pub(super) fn deliver(&self, name: &str, unread: bool, raw: &[u8]) -> Result<(), MaildirError> {
        let leaf = if unread { "new" } else { "cur" };
        let landed = self.path.join(leaf).join(name);
        // Synced before the caller keeps the plugin's cursor: a power cut never loses a message
        // the cursor says was read.
        suzatary_os::durable::deliver(
            &landed,
            &self.path.join("tmp"),
            raw,
            suzatary_os::durable::Mode::Private,
        )
        .map_err(|error| MaildirError {
            what: "written",
            why: format!("delivering {}: {error}", landed.display()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        suzatary_testkit::this_test().join(format!("folder-{tag}"))
    }

    /// A leaf is a maildir: `ensure` makes its three directories and is idempotent, an unread
    /// write lands in `new/` and a read one in `cur/`, a refetch of one name leaves one file with
    /// the rewrite's bytes, `tmp/` is left empty, and `files` sees both directories and is
    /// empty for a leaf not yet made.
    #[test]
    fn a_leaf_is_a_maildir_that_a_write_lands_in_once() {
        let root = scratch("maildir");
        let folder = Folder::new(&root);
        assert_eq!(
            folder.files().expect("an empty list, not an error"),
            Vec::<PathBuf>::new()
        );
        folder.ensure().expect("creates the three directories");
        folder.ensure().expect("ensure is idempotent");
        for leaf in ["new", "cur", "tmp"] {
            assert!(root.join(leaf).is_dir(), "{leaf}/ should exist");
        }

        folder
            .deliver("same.ms", true, b"first")
            .expect("first write");
        folder
            .deliver("same.ms", true, b"second")
            .expect("second write");
        let same: Vec<_> = std::fs::read_dir(root.join("new"))
            .expect("reads new/")
            .collect();
        assert_eq!(same.len(), 1, "exactly one file, not two");
        assert_eq!(
            std::fs::read(root.join("new").join("same.ms")).expect("reads it back"),
            b"second",
            "the rewrite's bytes win"
        );

        folder
            .deliver("unread.ms", true, b"hello unread")
            .expect("writes unread");
        folder
            .deliver("read.ms:2,S", false, b"hello read")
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

        let mut names = folder.files().expect("lists both directories");
        names.sort();
        assert_eq!(
            names,
            vec![
                root.join("cur/read.ms:2,S"),
                root.join("new/same.ms"),
                root.join("new/unread.ms")
            ]
        );
        assert!(
            std::fs::read_dir(root.join("tmp"))
                .expect("reads tmp/")
                .next()
                .is_none(),
            "tmp/ should be empty after a write lands"
        );
    }
}
