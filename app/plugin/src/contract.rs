//! The contract a component was built against: the version that the names of its `suzatary:plugin`
//! imports and exports carry.

use suzatary_services::plugin::World;
use wasmparser::{BinaryReaderError, Parser, Payload};

/// The version of the contract this host links. While the version is 0.x, every minor version is a
/// break, and a patch only adds: a component built at any `0.8.x` loads, because the linker matches
/// a name against a definition of the same 0.x line.
pub const VERSION: &str = "0.8.1";

/// The line of versions the host accepts.
const LINE: &str = "0.8.";

/// The package of every name in the contract, up to its version.
const PACKAGE: &str = "suzatary:plugin/";

/// What `names` say of a component's contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Built {
    /// Every name of the contract carries a version of [`VERSION`]'s line.
    Current,
    /// No name belongs to the contract.
    Unnamed,
    /// The first version one name carries that is outside [`VERSION`]'s line.
    Refused(String),
}

/// A name outside the contract (`wasi:io/poll@0.2.6`) is the linker's question, not this one.
pub(crate) fn built<'n>(names: impl IntoIterator<Item = &'n str>) -> Built {
    let versions: Vec<&str> = names
        .into_iter()
        .filter_map(|name| name.strip_prefix(PACKAGE)?.split_once('@'))
        .map(|(_, version)| version)
        .collect();
    match versions.iter().find(|version| !on_line(version)) {
        Some(other) => Built::Refused((*other).to_owned()),
        None if versions.is_empty() => Built::Unnamed,
        None => Built::Current,
    }
}

/// Whether `version` is `0.8.` and a patch number.
fn on_line(version: &str) -> bool {
    version
        .strip_prefix(LINE)
        .is_some_and(|patch| !patch.is_empty() && patch.bytes().all(|b| b.is_ascii_digit()))
}

/// The world whose function the export `name` is.
fn exported(name: &str) -> Option<World> {
    [
        ("suzatary:plugin/sync@", World::Source),
        ("suzatary:plugin/pull@", World::Mailbox),
        ("suzatary:plugin/render@", World::Sink),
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

/// The world `component` implements at a version this host links, read from its bytes with nothing
/// compiled. `None` for bytes the host would refuse to load for their contract.
#[must_use]
pub fn world_of(component: &[u8]) -> Option<World> {
    let names = names(component).ok()?;
    match built(names.iter().copied()) {
        Built::Current => world(names),
        Built::Unnamed | Built::Refused(_) => None,
    }
}

/// The names of `component`'s own imports and exports, and none of a component or module inside
/// it.
pub(crate) fn names(component: &[u8]) -> Result<Vec<&str>, BinaryReaderError> {
    let mut depth = 0_usize;
    let mut names = Vec::new();
    for payload in Parser::new(0).parse_all(component) {
        match payload? {
            Payload::ModuleSection { .. } | Payload::ComponentSection { .. } => depth += 1,
            Payload::End(_) => depth = depth.saturating_sub(1),
            Payload::ComponentImportSection(imports) if depth == 0 => {
                for import in imports {
                    names.push(import?.name.name);
                }
            }
            Payload::ComponentExportSection(exports) if depth == 0 => {
                for export in exports {
                    names.push(export?.name.name);
                }
            }
            _ => {}
        }
    }
    Ok(names)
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
    fn a_component_is_built_at_a_version_of_the_line_all_its_names_carry() {
        assert_eq!(read(&at(VERSION)), Built::Current);
        assert_eq!(read(&at("0.8.0")), Built::Current);
        assert_eq!(read(&at("0.7.0")), Built::Refused("0.7.0".to_owned()));
        assert_eq!(read(&at("0.9.0")), Built::Refused("0.9.0".to_owned()));
        assert_eq!(read(&at("0.8")), Built::Refused("0.8".to_owned()));
        assert_eq!(built(["wasi:filesystem/preopens@0.2.0"]), Built::Unnamed);
        let mixed = [
            format!("suzatary:plugin/fetch@{VERSION}"),
            "suzatary:plugin/sync@0.7.0".to_owned(),
        ];
        assert_eq!(read(&mixed), Built::Refused("0.7.0".to_owned()));
    }
}
