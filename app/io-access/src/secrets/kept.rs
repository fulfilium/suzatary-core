//! What `secretspec check` answered for a `pass` store, kept while the store's files stay as they
//! were. `check` decrypts every name that is present, and a name's answer (set or missing) is a
//! function of those files alone, so the answer holds until one of them changes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use suzatary_connect::secrets::Answer;

/// Where the files that decide the answers stood: the spec file, and each `.gpg` file of the
/// store with its length and change time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Fingerprint(Vec<(PathBuf, u64, Option<SystemTime>)>);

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
        Some(Self(files))
    }
}

fn stood(file: &Path) -> std::io::Result<(PathBuf, u64, Option<SystemTime>)> {
    let meta = std::fs::metadata(file)?;
    Ok((file.to_owned(), meta.len(), meta.modified().ok()))
}

/// Each name's answer at the files' last reading.
#[derive(Debug, Default)]
pub(super) struct Kept {
    at: Option<Fingerprint>,
    answers: BTreeMap<String, Answer>,
}

impl Kept {
    /// The answers held at `now`. Nothing is held across a change of the files, nor when they
    /// cannot be read.
    pub(super) fn recall(&mut self, now: Option<&Fingerprint>) -> &BTreeMap<String, Answer> {
        if self.at.as_ref() != now {
            *self = Self {
                at: now.cloned(),
                answers: BTreeMap::new(),
            };
        }
        &self.answers
    }

    /// Keeps what the store said at `at`, unless the files have moved on since, and never a
    /// failure, which a later call may not repeat.
    pub(super) fn keep(
        &mut self,
        at: &Fingerprint,
        said: impl IntoIterator<Item = (String, Answer)>,
    ) {
        if self.at.as_ref() == Some(at) {
            self.answers.extend(
                said.into_iter()
                    .filter(|(_, answer)| *answer != Answer::Failed),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
        let dir = suzatary_testkit::scratch("kept");
        let spec = dir.path().join("secretspec.toml");
        std::fs::write(&spec, "").expect("a spec file");
        for (name, text) in files {
            let file = dir.path().join("store").join(name);
            std::fs::create_dir_all(file.parent().expect("a directory")).expect("a directory");
            std::fs::write(file, text).expect("a file");
        }
        (dir, spec)
    }

    /// Law (a kept answer would hide a secret set or deleted at a terminal): after any write to
    /// the store or its spec file, `recall` holds nothing, and a name kept before it is asked
    /// again; a failure is never kept.
    #[test]
    fn a_kept_answer_is_forgotten_by_a_write_to_the_store() {
        let (dir, spec) = store(&[("x/A.gpg", "one")]);
        let files = dir.path().join("store");
        let fingerprint = || Fingerprint::of(&files, &spec).expect("a store");
        let mut kept = Kept::default();
        assert!(kept.recall(Some(&fingerprint())).is_empty());
        kept.keep(
            &fingerprint(),
            [
                ("A".to_owned(), Answer::Set),
                ("B".to_owned(), Answer::Failed),
            ],
        );
        let held = kept.recall(Some(&fingerprint())).clone();
        assert_eq!(held, BTreeMap::from([("A".to_owned(), Answer::Set)]));
        for (file, text) in [
            (files.join("x/A.gpg"), "changed length"),
            (files.join("x/B.gpg"), "new"),
            (spec.clone(), "[project]"),
        ] {
            std::fs::write(&file, text).expect("a write");
            assert!(kept.recall(Some(&fingerprint())).is_empty(), "{file:?}");
            kept.keep(&fingerprint(), [("A".to_owned(), Answer::Set)]);
            assert_eq!(kept.recall(Some(&fingerprint())).len(), 1);
        }
        assert!(
            kept.recall(None).is_empty(),
            "an unreadable store keeps nothing"
        );
    }
}
