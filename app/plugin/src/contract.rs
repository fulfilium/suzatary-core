//! The contract a component was built against: the version that the names of its `suzatary:plugin`
//! imports and exports carry.

use std::fmt;

use wasmtime::Engine;
use wasmtime::component::Component;

/// A version of the contract that this host links. While the version is 0.x, every minor version
/// is a break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contract {
    /// `source` only: one function and `fetch`.
    V0_4,
    /// `source` and `mailbox`.
    V0_5,
    /// `fetch` takes headers and may name a grant.
    V0_6,
    /// The same `source` and `mailbox`, and `sink`.
    V0_7,
    /// `sync` is told the name of its table.
    V0_8,
}

impl Contract {
    /// Every version the host links, oldest first.
    pub const HOSTED: [Self; 5] = [Self::V0_4, Self::V0_5, Self::V0_6, Self::V0_7, Self::V0_8];

    #[must_use]
    pub const fn version(self) -> &'static str {
        match self {
            Self::V0_4 => "0.4.0",
            Self::V0_5 => "0.5.0",
            Self::V0_6 => "0.6.0",
            Self::V0_7 => "0.7.0",
            Self::V0_8 => "0.8.0",
        }
    }

    fn of(version: &str) -> Option<Self> {
        Self::HOSTED
            .into_iter()
            .find(|hosted| hosted.version() == version)
    }
}

impl fmt::Display for Contract {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.version())
    }
}

/// The versions this host links, as the version text of each.
pub const HOSTED: &[&str] = &[
    Contract::V0_4.version(),
    Contract::V0_5.version(),
    Contract::V0_6.version(),
    Contract::V0_7.version(),
    Contract::V0_8.version(),
];

/// The package of every name in the contract, up to its version.
const PACKAGE: &str = "suzatary:plugin/";

/// What `names` say of a component's contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Built {
    /// Every name of the contract carries this one hosted version.
    At(Contract),
    /// No name belongs to the contract.
    Unnamed,
    /// The first version one name carries that this host does not link, or the second hosted
    /// version when the names mix two.
    Refused(String),
}

/// A name outside the contract (`wasi:io/poll@0.2.6`) is the linker's question, not this one.
pub(crate) fn built<'n>(names: impl IntoIterator<Item = &'n str>) -> Built {
    let mut found: Option<Contract> = None;
    for version in names
        .into_iter()
        .filter_map(|name| name.strip_prefix(PACKAGE)?.split_once('@'))
        .map(|(_, version)| version)
    {
        match (Contract::of(version), found) {
            (None, _) => return Built::Refused(version.to_owned()),
            (Some(hosted), None) => found = Some(hosted),
            (Some(hosted), Some(first)) if hosted != first => {
                return Built::Refused(hosted.version().to_owned());
            }
            (Some(_), Some(_)) => {}
        }
    }
    found.map_or(Built::Unnamed, Built::At)
}

/// The world a component implements, by the function it exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum World {
    /// Exports `sync`.
    Source,
    /// Exports `pull`.
    Mailbox,
    /// Exports `render`.
    Sink,
}

impl World {
    /// The world whose function the export `name` is.
    fn exported(name: &str) -> Option<Self> {
        [
            ("suzatary:plugin/sync@", Self::Source),
            ("suzatary:plugin/pull@", Self::Mailbox),
            ("suzatary:plugin/render@", Self::Sink),
        ]
        .into_iter()
        .find_map(|(prefix, world)| name.starts_with(prefix).then_some(world))
    }
}

/// The world `names` export, when they export the function of exactly one.
pub(crate) fn world<'n>(names: impl IntoIterator<Item = &'n str>) -> Option<World> {
    let mut found = None;
    for world in names.into_iter().filter_map(World::exported) {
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
    fn a_component_is_built_at_the_one_hosted_version_its_names_carry() {
        for contract in Contract::HOSTED {
            assert_eq!(read(&at(contract.version())), Built::At(contract));
        }
        assert_eq!(read(&at("0.3.0")), Built::Refused("0.3.0".to_owned()));
        assert_eq!(read(&at("0.8.0")), Built::Refused("0.8.0".to_owned()));
        assert_eq!(built(["wasi:filesystem/preopens@0.2.0"]), Built::Unnamed);
        let mixed = [
            "suzatary:plugin/fetch@0.4.0".to_owned(),
            "suzatary:plugin/sync@0.5.0".to_owned(),
        ];
        assert_eq!(read(&mixed), Built::Refused("0.5.0".to_owned()));
    }
}
