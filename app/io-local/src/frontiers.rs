//! The box's recorded frontiers on disk (`prodrome_store::store::frontier`), box-local and never
//! backed up: a lost record costs a replica one full pull. Layout: a directory per store (`/`
//! spelled `-`), a file per frontier named by its token with one tip per line, and `ring`
//! listing the store's tokens, newest last.

use std::collections::BTreeSet;
use std::path::PathBuf;

use prodrome_data::event::Hash;
use prodrome_store::store::frontier::{Frontiers, KEPT, Records, Token, Unrecorded};
use suzatary_store::store::{Doc as _, Gets as _};

use crate::docs::{DocCodec, Docs};

#[must_use]
pub fn open(root: PathBuf) -> Frontiers {
    let rings = root.clone();
    Frontiers::over(
        OnDisk {
            sets: Docs::new(
                "frontiers",
                move |kept: &Kept| directory(&root, &kept.store).join(kept.token.to_hex()),
                &SETS,
            ),
            rings: Docs::new(
                "frontiers",
                move |store: &String| directory(&rings, store).join("ring"),
                &RINGS,
            ),
        },
        KEPT,
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Kept {
    store: String,
    token: Token,
}

struct OnDisk {
    sets: Docs<Kept, BTreeSet<Hash>>,
    rings: Docs<String, Vec<Token>>,
}

fn kept(store: &str, token: &Token) -> Kept {
    Kept {
        store: store.to_owned(),
        token: token.clone(),
    }
}

fn said(failed: impl std::fmt::Display) -> Unrecorded {
    Unrecorded(failed.to_string())
}

impl Records for OnDisk {
    fn tips(&self, store: &str, token: &Token) -> Result<Option<BTreeSet<Hash>>, Unrecorded> {
        self.sets.get(&kept(store, token)).map_err(said)
    }

    fn keep(&self, store: &str, token: &Token, tips: &BTreeSet<Hash>) -> Result<(), Unrecorded> {
        self.sets.set(&kept(store, token), tips).map_err(said)
    }

    fn let_go(&self, store: &str, token: &Token) -> Result<(), Unrecorded> {
        self.sets.remove(&kept(store, token)).map_err(said)
    }

    fn ring(&self, store: &str) -> Result<Vec<Token>, Unrecorded> {
        Ok(self
            .rings
            .get(&store.to_owned())
            .map_err(said)?
            .unwrap_or_default())
    }

    fn keep_ring(&self, store: &str, ring: &[Token]) -> Result<(), Unrecorded> {
        self.rings
            .set(&store.to_owned(), &ring.to_vec())
            .map_err(said)
    }
}

fn directory(root: &std::path::Path, store: &str) -> PathBuf {
    root.join(store.replace('/', "-"))
}

fn one_per_line(names: impl Iterator<Item = String>) -> Vec<u8> {
    let mut text = String::new();
    for name in names {
        text.push_str(&name);
        text.push('\n');
    }
    text.into_bytes()
}

fn lines<T>(bytes: Vec<u8>, parse: impl Fn(&str) -> Result<T, String>) -> Result<Vec<T>, String> {
    String::from_utf8(bytes)
        .map_err(|failed| failed.to_string())?
        .lines()
        .map(parse)
        .collect()
}

const SETS: DocCodec<Kept, BTreeSet<Hash>> = DocCodec {
    print: |_, tips| Ok(one_per_line(tips.iter().map(|tip| tip.to_hex()))),
    // A file whose tips are not what its name is the token of is no record of that frontier.
    parse: |kept, bytes| {
        let tips: BTreeSet<Hash> = lines(bytes, |line| {
            Hash::new(line).map_err(|failed| failed.to_string())
        })?
        .into_iter()
        .collect();
        Ok((Token::of(&tips) == kept.token).then_some(tips))
    },
};

const RINGS: DocCodec<String, Vec<Token>> = DocCodec {
    print: |_, ring| {
        Ok(one_per_line(
            ring.iter()
                .map(prodrome_store::store::frontier::Token::to_hex),
        ))
    },
    parse: |_, bytes| {
        lines(bytes, |line| {
            Token::parse(line).map_err(|failed| failed.to_string())
        })
        .map(Some)
    },
};

#[cfg(test)]
mod tests {
    use super::*;
    use prodrome_dag::dag::Dag;
    use prodrome_data::event::{Envelope, seal_hash};
    use prodrome_data::genesis::mk_genesis;
    use prodrome_store::store::frontier::{Reached, Since};
    use suzatary_topics::secretary::topics::reading::MembershipEvent;

    /// A token is the sha256 of the tips, one per line: the stored file names depend on it.
    #[test]
    fn a_token_is_the_name_the_box_s_files_carry() {
        let tips: BTreeSet<Hash> = [Hash::new("a".repeat(64)).expect("a name")].into();
        assert_eq!(
            Token::of(&tips).to_hex(),
            "44c2336fedab8ff6a85c74c2b94165377b0981f526adb9487895ca6314165e86"
        );
    }

    /// A frontier recorded by one process reads back in the next, as every object where its tips
    /// are the store's, and a file whose tips are not its name's reads as unknown.
    #[test]
    fn a_frontier_outlives_the_process_that_recorded_it() {
        let dir = suzatary_testkit::scratch("frontiers");
        let genesis: Envelope<MembershipEvent> =
            Envelope::Genesis(mk_genesis("topics", &"0".repeat(32)).expect("a genesis"));
        let name = seal_hash(&genesis);
        let dag: Dag<MembershipEvent> = [(name, genesis)].into_iter().collect();
        let token = open(dir.path().to_path_buf())
            .answer("store/topics", &Since::Nothing, &dag)
            .expect("answered")
            .record(1)
            .expect("recorded")
            .token;
        assert_eq!(token, Token::of(&[name].into()));
        let since = Since::Frontier(token.clone());
        // What the answer reached, by name: a reach borrows the answer it is read from.
        let reached = |frontiers: Frontiers| match frontiers
            .answer("store/topics", &since, &dag)
            .expect("answered")
            .reached()
        {
            Reached::Everything => "everything",
            Reached::Known(_) => "known",
            Reached::Unknown => "unknown",
        };
        assert_eq!(reached(open(dir.path().to_path_buf())), "everything");
        std::fs::write(
            dir.path().join("store-topics").join(token.to_hex()),
            format!("{}\n", "b".repeat(64)),
        )
        .expect("rewritten");
        assert_eq!(reached(open(dir.path().to_path_buf())), "unknown");
    }
}
