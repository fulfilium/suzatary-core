//! The data push's table (`suzatary_tooling::data_push::pushed`) and the vault's list
//! (`scripts/vault-backup.sh`), derived from the stores' rows for the deployment `suzatary init`
//! writes (`instance.sample.toml`). The tool links no member of the workspace and the script
//! spells its list out, so a quiet push runs git and no other program; each test holds one
//! spelling equal to its derivation.

use super::{Scratch, assignments, repo};
use suzatary_cli::instance::Instance;
use suzatary_stores::stores::{Files, Kind, Tier};
use suzatary_tooling::data_push::pushed::{Dir, PUSHED, Shape};

/// Every store of the sample deployment, by its row and its path under the data root.
fn placed() -> Vec<(Kind, String)> {
    let scratch = Scratch::new("lists");
    let path = scratch.join("instance.toml");
    std::fs::copy(repo().join("instance.sample.toml"), &path).expect("the sample copies");
    let env = suzatary_cli::paths::Env::under(scratch.join("home"), scratch.join("run"));
    let instance = Instance::read(&path, &env).expect("the sample reads");
    Kind::ALL
        .iter()
        .flat_map(|kind| {
            instance.directories(*kind).into_iter().map(|(_, dir)| {
                let relative = dir
                    .strip_prefix(instance.data())
                    .unwrap_or_else(|_| panic!("{} is outside the data root", dir.display()));
                (*kind, relative.to_string_lossy().into_owned())
            })
        })
        .collect()
}

/// The stores of `tier`, each path as a list names it: a directory with its slash.
fn listed(tier: Tier) -> Vec<(Kind, String)> {
    placed()
        .into_iter()
        .filter(|(kind, _)| kind.tier() == tier)
        .collect()
}

fn assigned(script: &str, key: &str) -> String {
    let all = assignments(script, key);
    assert_eq!(all.len(), 1, "{key} is assigned once: {all:?}");
    all[0].clone()
}

/// Every pushed store of the sample deployment is a row of the push's table, in its shape, and the
/// table holds no other: the push stages them, admits their files and walks the append-only ones
/// for a rewrite from this one row each.
#[test]
fn the_push_carries_every_pushed_store_in_its_shape() {
    let derived: Vec<(String, Shape)> = listed(Tier::Pushed)
        .into_iter()
        .map(|(kind, path)| {
            let shape = match kind.files() {
                Files::Chain => Shape::Dir(Dir::Chain),
                Files::Objects => Shape::Dir(Dir::Objects),
                Files::Records => Shape::Dir(Dir::Records),
                Files::File => Shape::File,
                Files::Directory => panic!("{path} is a directory the push does not carry"),
            };
            (path, shape)
        })
        .collect();
    let carried: Vec<(String, Shape)> = PUSHED
        .iter()
        .map(|pushed| (pushed.path.to_owned(), pushed.shape))
        .collect();
    assert_eq!(carried, derived);
}

#[test]
fn the_vault_carries_every_box_local_store() {
    let script = std::fs::read_to_string(repo().join("scripts/vault-backup.sh"))
        .expect("reads vault-backup.sh");
    let vaulted: Vec<String> = listed(Tier::Local)
        .into_iter()
        .map(|(_, path)| path)
        .collect();
    assert_eq!(assigned(&script, "VAULTED"), vaulted.join(" "));
}
