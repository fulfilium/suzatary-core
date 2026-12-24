//! What `secretspec check` answered for a `pass` store, kept while the store's files stay as they
//! were. `check` decrypts every name that is present, and a name's answer (set or missing) is a
//! function of those files alone, so the files as they stand name it.

use std::path::Path;
use std::time::UNIX_EPOCH;

use prodrome_data::event::Hash;
use prodrome_memo::{Key, name};

/// Where the files that decide the answers stood: the spec file, and each `.gpg` file of the
/// store with its length and change time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Fingerprint(Hash);

impl Fingerprint {
    /// `None` when the store's directory cannot be read through, so nothing is kept for it.
    pub(super) fn of(store: &Path, spec: &Path) -> Option<Self> {
        let mut files = vec![stood(spec).ok()?];
        let mut dirs = vec![store.to_owned()];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(dir).ok()? {
                let path = entry.ok()?.path();
                if path.is_dir() {
                    if path.file_name().is_none_or(|name| name != ".git") {
                        dirs.push(path);
                    }
                } else if path.extension().is_some_and(|extension| extension == "gpg") {
                    files.push(stood(&path).ok()?);
                }
            }
        }
        files.sort();
        Some(Self(name(b"where the store's files stood", &files)))
    }

    /// The key of the answer `secretspec check` gives for `secret` over these files.
    pub(super) fn answer(self, secret: &str) -> Key {
        Key {
            function: name(b"secretspec check", []),
            argument: name(secret.as_bytes(), [&self.0]),
        }
    }
}

fn stood(file: &Path) -> std::io::Result<Hash> {
    let meta = std::fs::metadata(file)?;
    let changed = meta
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map_err(std::io::Error::other)?;
    Ok(name(
        format!("{} {}", meta.len(), changed.as_nanos()).as_bytes(),
        [&name(file.as_os_str().as_encoded_bytes(), [])],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Law (a kept answer would hide a secret set or deleted at a terminal): any write to the
    /// store or its spec file moves every name's key, and a store that does not read has none.
    #[test]
    fn a_write_to_the_store_moves_every_key() {
        let dir = suzatary_testkit::scratch("kept");
        let spec = dir.path().join("secretspec.toml");
        let files = dir.path().join("store");
        std::fs::create_dir_all(files.join("x")).expect("a directory");
        std::fs::write(&spec, "").expect("a spec file");
        std::fs::write(files.join("x/A.gpg"), "one").expect("a file");
        let key = || Fingerprint::of(&files, &spec).expect("a store").answer("A");
        assert_ne!(
            key(),
            Fingerprint::of(&files, &spec).expect("a store").answer("B")
        );
        for (file, text) in [
            (files.join("x/A.gpg"), "changed length"),
            (files.join("x/B.gpg"), "new"),
            (spec.clone(), "[project]"),
        ] {
            let before = key();
            assert_eq!(before, key(), "the files stood");
            std::fs::write(&file, text).expect("a write");
            assert_ne!(before, key(), "{file:?}");
        }
        assert_eq!(Fingerprint::of(&dir.path().join("none"), &spec), None);
    }
}
