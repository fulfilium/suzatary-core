//! The contract a component was built against: the version that the names of its `suzatary:plugin`
//! imports and exports carry.

use wasmtime::Engine;
use wasmtime::component::Component;

/// The version of `app/wit/plugin.wit`'s package that the host's bindings are generated from,
/// which every source it loads is linked at.
pub(crate) const LINKED: &str = "0.4.0";

/// The versions of the contract that this host links. While the version is 0.x, every minor
/// version is a break.
pub const HOSTED: &[&str] = &[LINKED];

/// The package of every name in the contract, up to its version.
const PACKAGE: &str = "suzatary:plugin/";

/// The first contract version that one of `names` carries and this host does not link, or `None`
/// when every name of the contract carries a hosted version.
///
/// A name outside the contract (`wasi:io/poll@0.2.6`) is the linker's question, not this one.
pub(crate) fn unhosted<'n>(names: impl IntoIterator<Item = &'n str>) -> Option<String> {
    names
        .into_iter()
        .filter_map(|name| name.strip_prefix(PACKAGE)?.split_once('@'))
        .map(|(_, version)| version)
        .find(|version| !HOSTED.contains(version))
        .map(str::to_owned)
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

    #[test]
    fn the_hosted_version_is_the_wit_package() {
        let wit = include_str!("../../wit/plugin.wit");
        for version in HOSTED {
            let line = format!("package suzatary:plugin@{version};");
            assert!(wit.contains(&line), "{line}");
        }
    }

    #[test]
    fn a_name_of_another_contract_version_is_named() {
        let at = |version: &str| {
            vec![
                "wasi:io/poll@0.2.6".to_owned(),
                format!("suzatary:plugin/fetch@{version}"),
                format!("suzatary:plugin/sync@{version}"),
            ]
        };
        assert_eq!(unhosted(at(HOSTED[0]).iter().map(String::as_str)), None);
        assert_eq!(
            unhosted(at("0.3.0").iter().map(String::as_str)),
            Some("0.3.0".to_owned())
        );
        assert_eq!(unhosted(["wasi:filesystem/preopens@0.2.0"]), None);
    }
}
