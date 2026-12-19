//! The contract a component was built against: the version that the names of its `suzatary:plugin`
//! imports and exports carry.

use suzatary_services::plugin::World;
use wasmtime::Engine;
use wasmtime::component::Component;

/// The one version of the contract this host links. While the version is 0.x, every minor version
/// is a break.
pub const VERSION: &str = "0.9.0";

/// The package of every name in the contract, up to its version.
const PACKAGE: &str = "suzatary:plugin/";

/// What `names` say of a component's contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Built {
    /// Every name of the contract carries [`VERSION`].
    Current,
    /// No name belongs to the contract.
    Unnamed,
    /// The first version one name carries that is not [`VERSION`].
    Refused(String),
}

/// A name outside the contract (`wasi:io/poll@0.2.6`) is the linker's question, not this one.
pub(crate) fn built<'n>(names: impl IntoIterator<Item = &'n str>) -> Built {
    let versions: Vec<&str> = names
        .into_iter()
        .filter_map(|name| name.strip_prefix(PACKAGE)?.split_once('@'))
        .map(|(_, version)| version)
        .collect();
    match versions.iter().find(|version| **version != VERSION) {
        Some(other) => Built::Refused((*other).to_owned()),
        None if versions.is_empty() => Built::Unnamed,
        None => Built::Current,
    }
}

/// The world whose function the export `name` is.
fn exported(name: &str) -> Option<World> {
    [
        ("suzatary:plugin/sync@", World::Source),
        ("suzatary:plugin/pull@", World::Mailbox),
        ("suzatary:plugin/render@", World::Sink),
        ("suzatary:plugin/ask@", World::Lookup),
    ]
    .into_iter()
    .find_map(|(prefix, world)| name.starts_with(prefix).then_some(world))
}

/// The world `names` export, when they export the function of exactly one.
pub(crate) fn world<'n>(names: impl IntoIterator<Item = &'n str>) -> Option<World> {
    let mut found = None;
    for world in names.into_iter().filter_map(exported) {
        match found {
            Some(first) if first != world => return None,
            _ => found = Some(world),
        }
    }
    found
}

/// The names of `component`'s imports and exports, read from its type before anything is linked.
pub(crate) fn names(engine: &Engine, component: &Component) -> Vec<String> {
    let kind = component.component_type();
    kind.imports(engine)
        .map(|(name, _)| name.to_owned())
        .chain(kind.exports(engine).map(|(name, _)| name.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(version: &str) -> Vec<String> {
        vec![
            "wasi:io/poll@0.2.6".to_owned(),
            format!("suzatary:plugin/fetch@{version}"),
            format!("suzatary:plugin/sync@{version}"),
        ]
    }

    fn read(names: &[String]) -> Built {
        built(names.iter().map(String::as_str))
    }

    #[test]
    fn a_component_is_built_at_the_one_version_all_its_names_carry() {
        assert_eq!(read(&at(VERSION)), Built::Current);
        assert_eq!(read(&at("0.8.0")), Built::Refused("0.8.0".to_owned()));
        assert_eq!(read(&at("0.10.0")), Built::Refused("0.10.0".to_owned()));
        assert_eq!(built(["wasi:filesystem/preopens@0.2.0"]), Built::Unnamed);
        let mixed = [
            format!("suzatary:plugin/fetch@{VERSION}"),
            "suzatary:plugin/sync@0.8.0".to_owned(),
        ];
        assert_eq!(read(&mixed), Built::Refused("0.8.0".to_owned()));
    }
}
