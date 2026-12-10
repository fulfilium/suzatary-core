//! What the data push may commit: the stores it carries and the files of each. The rows are the
//! stores' (`suzatary_stores::stores::Kind`), spelled out here because the tool links no member of
//! the workspace; `app/cli/tests/guards/lists.rs` holds this table equal to them.

/// The files a pushed directory keeps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    /// Objects and the chain's lock.
    Chain,
    Objects,
    /// One `<sha256>.json` per request.
    Records,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Dir(Dir),
    File,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pushed {
    pub path: &'static str,
    pub shape: Shape,
}

/// Never staged, because a pushed object cannot be erased: the words stores
/// (`secretary-memory-texts/`, `secretary-digest-texts/`), the locked words' keys
/// (`secretary-lines-keys/`, so destroying a key erases words a pushed object holds as
/// ciphertext) and the topics. Tips are derived, so no run writes `HEAD` or `refs/`.
pub const PUSHED: [Pushed; 9] = [
    Pushed::dir("events", Dir::Chain),
    Pushed::dir("events-suzatary", Dir::Chain),
    Pushed::dir("inbox", Dir::Objects),
    Pushed::dir("secretary-lines", Dir::Objects),
    Pushed::dir("memory", Dir::Objects),
    Pushed::dir("digests", Dir::Objects),
    Pushed::dir("decisions", Dir::Objects),
    Pushed {
        path: "state.json",
        shape: Shape::File,
    },
    Pushed::dir("requests", Dir::Records),
];

/// The lines' store, whose objects alone may change in place, into a husk.
pub(super) const LINES: &str = "secretary-lines";

/// Whether the data tree is a repository of its own, which holds human-edited files beside the
/// stores. When it is the code checkout those files are the code, and nothing of them is staged.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Extras {
    None,
    Beside,
}

/// Directories of data the human edits (`plugins/` holds the deployment's own bundles, each
/// committed by its author, which the box loads only by the digests the instance pins).
const EXTRA_DIRS: [&str; 3] = ["notes/", "briefings/", "plugins/"];
const EXTRA_FILES: [&str; 2] = ["instance.toml", "mbsyncrc"];

impl Pushed {
    const fn dir(path: &'static str, dir: Dir) -> Pushed {
        Pushed {
            path,
            shape: Shape::Dir(dir),
        }
    }

    /// The path as git is asked to stage it: a directory with its slash.
    #[must_use]
    pub fn staged(&self) -> String {
        match self.shape {
            Shape::File => self.path.to_owned(),
            Shape::Dir(_) => format!("{}/", self.path),
        }
    }

    fn admits(&self, path: &str) -> bool {
        match self.shape {
            Shape::File => path == self.path,
            Shape::Dir(dir) => path
                .strip_prefix(self.path)
                .and_then(|rest| rest.strip_prefix('/'))
                .is_some_and(|rest| dir.admits(rest)),
        }
    }

    /// Whether a change at `path` is a rewrite to refuse: the objects of a store are only added.
    pub(super) fn walks(&self, path: &str) -> bool {
        match self.shape {
            Shape::File => false,
            Shape::Dir(Dir::Records) => path.starts_with("requests/"),
            Shape::Dir(Dir::Chain | Dir::Objects) => path
                .strip_prefix(self.path)
                .is_some_and(|rest| rest.starts_with("/objects/")),
        }
    }
}

impl Dir {
    fn admits(self, rest: &str) -> bool {
        let marks = matches!(rest, ".gitattributes" | ".gitignore");
        match self {
            Dir::Chain => marks || rest == ".lock" || named(rest, "objects/", ".py"),
            Dir::Objects => marks || named(rest, "objects/", ".py"),
            Dir::Records => rest == ".gitignore" || named(rest, "", ".json"),
        }
    }
}

/// `<prefix><sha256 in lower-case hex><suffix>`.
pub(super) fn named(path: &str, prefix: &str, suffix: &str) -> bool {
    path.strip_prefix(prefix)
        .and_then(|rest| rest.strip_suffix(suffix))
        .is_some_and(|name| {
            name.len() == 64 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
}

impl Extras {
    pub fn paths(self) -> Vec<String> {
        match self {
            Extras::None => Vec::new(),
            Extras::Beside => EXTRA_FILES
                .into_iter()
                .chain(EXTRA_DIRS)
                .map(str::to_owned)
                .collect(),
        }
    }

    /// Whether `path` is one of the data files the human edits, which only [`Extras::Beside`] stages.
    #[must_use]
    pub fn holds(self, path: &str) -> bool {
        match self {
            Extras::None => false,
            Extras::Beside => {
                EXTRA_FILES.contains(&path) || EXTRA_DIRS.iter().any(|dir| path.starts_with(dir))
            }
        }
    }

    /// Every path the push may commit.
    #[must_use]
    pub fn admits_path(self, path: &str) -> bool {
        PUSHED.iter().any(|pushed| pushed.admits(path)) || self.holds(path)
    }
}

/// A store's own `.gitignore`: it keeps the record of heads and the mark of its last hold on the
/// box. One that ignored more could keep the store's objects out of every push.
pub(super) fn own_ignore(content: &str) -> bool {
    content.trim_end_matches('\n') == "/.heads\n/.writes"
}

/// Whether `path` is a store's `.gitignore` (a request's is judged by the allowlist alone).
pub(super) fn is_store_ignore(path: &str) -> bool {
    path.split_once('/').is_some_and(|(dir, file)| {
        file == ".gitignore"
            && dir != "requests"
            && !dir.is_empty()
            && dir.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pushed object can never be erased, so the allowlist admits what a store writes and never
    /// the words, the keys to them, the cache tier, a store's record of heads or a write in
    /// progress.
    #[test]
    fn admits_what_a_store_writes_and_never_words_keys_or_the_cache() {
        let name = "a".repeat(64);
        let admitted = [
            format!("events/objects/{name}.py"),
            "events-suzatary/.lock".to_owned(),
            format!("secretary-lines/objects/{name}.py"),
            "memory/.gitignore".to_owned(),
            "decisions/.gitattributes".to_owned(),
            "state.json".to_owned(),
            format!("requests/{name}.json"),
            "requests/.gitignore".to_owned(),
        ];
        let refused = [
            format!("requests/{name}.json.4242.writing"),
            "requests/sub/x.json".to_owned(),
            "inbox/.lock".to_owned(),
            "memory/.heads".to_owned(),
            "inbox/stray.txt".to_owned(),
            format!("inbox/objects/{}.py", "A".repeat(64)),
            "secretary-memory-texts/.gitattributes".to_owned(),
            format!("secretary-memory-texts/objects/{name}.py"),
            format!("secretary-lines-keys/objects/{name}.py"),
            "secretary-topics/.gitattributes".to_owned(),
            format!("cache/plugins/ics/store/objects/{name}.py"),
            "instance.toml".to_owned(),
            "notes/a.typ".to_owned(),
            "scripts/hourly-triage.sh".to_owned(),
        ];
        for path in &admitted {
            assert!(Extras::None.admits_path(path), "{path}");
        }
        for path in &refused {
            assert!(!Extras::None.admits_path(path), "{path}");
        }
        assert!(Extras::Beside.admits_path("notes/a.typ"));
        assert!(Extras::Beside.admits_path("instance.toml"));
        assert!(!Extras::Beside.admits_path("scripts/hourly-triage.sh"));
        assert!(!Extras::Beside.admits_path("flake.nix"));
    }

    /// A store's `.gitignore` is committed only while it is the store's own.
    #[test]
    fn a_store_s_ignore_is_committed_only_as_the_store_writes_it() {
        assert!(own_ignore("/.heads\n/.writes\n"));
        assert!(!own_ignore("/.heads\n"));
        assert!(!own_ignore("/.heads\n/.writes\nobjects/\n"));
        assert!(is_store_ignore("inbox/.gitignore"));
        assert!(is_store_ignore("notes/.gitignore"));
        assert!(!is_store_ignore("requests/.gitignore"));
        assert!(!is_store_ignore("inbox/objects/.gitignore"));
    }
}
