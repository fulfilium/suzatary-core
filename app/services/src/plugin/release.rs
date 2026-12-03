//! The bundles the deployed release ships, each pinned as a manifest would pin it.

use std::collections::BTreeMap;

use super::Pin;
use suzatary_health::health::plugin::PluginName;

/// Every bundle of the release's `.#suzatary-plugins`, by its directory's name: what a template
/// pins when it writes a plugin's first table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Release(BTreeMap<PluginName, Pin>);

impl Release {
    #[must_use]
    pub fn new(pins: BTreeMap<PluginName, Pin>) -> Self {
        Self(pins)
    }

    /// The pin of the bundle named `bundle`, or `None` when the release ships none.
    #[must_use]
    pub fn pin(&self, bundle: &PluginName) -> Option<&Pin> {
        self.0.get(bundle)
    }
}

/// Test support: a release whose bundles are pinned to the digests of nothing, for a test that
/// writes a plugin's first table and never syncs it.
#[cfg(any(test, feature = "nothing"))]
impl Release {
    #[must_use]
    pub fn of_nothing(bundles: &[&'static str]) -> Self {
        Self(
            bundles
                .iter()
                .map(|bundle| {
                    let name = PluginName::known(bundle);
                    (name.clone(), Pin::of_nothing(super::Whence::Release(name)))
                })
                .collect(),
        )
    }
}
