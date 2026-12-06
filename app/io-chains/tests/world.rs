//! The test world the standing tests of this crate share: the chain's policy, the digests' owners
//! and a copy of a store's files.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use prodrome_data::event::Actor;
use prodrome_data::policy::Untrusted;

/// The chain's own policy: the triage agent's writes claim and do not bind.
pub(crate) fn triage() -> Untrusted {
    Untrusted::of([Actor::new("triage").expect("an actor")])
}

/// The digests' owners, whose retractions alone bind.
pub(crate) fn owners() -> BTreeSet<Actor> {
    [Actor::new("ada").expect("an actor")].into()
}

/// Every file under `root`, by its path relative to it, but a store's record of its heads and
/// the mark of its last hold: a record is derived from the objects beside it and local to one
/// machine, so it is checked against them and never pinned or copied, and a mark is drawn at
/// random at each hold.
pub(crate) fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).expect("a directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                walk(root, &path, into);
            } else if ![".heads", ".writes"]
                .map(std::ffi::OsStr::new)
                .contains(&path.file_name().unwrap_or_default())
            {
                let name = path.strip_prefix(root).expect("under root");
                into.insert(
                    name.to_string_lossy().into_owned(),
                    std::fs::read(&path).expect("a file"),
                );
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(root, root, &mut files);
    files
}

pub(crate) fn copy(from: &Path, to: &Path) {
    for (name, bytes) in tree(from) {
        let path = to.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        std::fs::write(path, bytes).expect("a copy");
    }
}
