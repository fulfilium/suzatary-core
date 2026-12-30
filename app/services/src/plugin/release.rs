//! The bundles a deployment can connect: those the deployed release ships and those its
//! `[[plugins]]` tables admit, each pinned as a manifest would pin it.

use std::collections::BTreeMap;

use super::{Pin, Setup, World};
use suzatary_health::health::plugin::PluginName;

/// Every bundle of the release's `.#suzatary-plugins`, by its directory's name, and every bundle
/// the instance admits, by its own: what a template pins when it writes a plugin's first table,
/// and the setup Settings offers it by.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Release(BTreeMap<PluginName, Shipped>);

/// One bundle of the release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shipped {
    pub pin: Pin,
    /// The world its component exports.
    pub world: World,
    /// `None` for a bundle Settings does not offer.
    pub setup: Option<Setup>,
}

impl Release {
    /// The release that ships no bundle: what a reader holds where the box's release is not,
    /// such as the browser.
    #[must_use]
    pub fn none() -> &'static Self {
        static NONE: Release = Release(BTreeMap::new());
        &NONE
    }

    #[must_use]
    pub fn new(bundles: BTreeMap<PluginName, Shipped>) -> Self {
        Self(bundles)
    }

    /// This release and the bundles a deployment admits. Where both hold a bundle of one name,
    /// the admitted one stays, since it is what the deployment runs, and of two admitted
    /// bundles of one name the first stays.
    #[must_use]
    pub fn admitting(mut self, admitted: impl IntoIterator<Item = (PluginName, Shipped)>) -> Self {
        let mut first = BTreeMap::new();
        for (name, shipped) in admitted {
            first.entry(name).or_insert(shipped);
        }
        self.0.extend(first);
        self
    }

    /// The pin of the bundle named `bundle`, or `None` when the release ships none.
    #[must_use]
    pub fn pin(&self, bundle: &PluginName) -> Option<&Pin> {
        self.0.get(bundle).map(|shipped| &shipped.pin)
    }

    /// The world of the bundle `pin` names, or `None` when this release holds none of those bytes.
    #[must_use]
    pub fn world(&self, pin: &Pin) -> Option<World> {
        let held = self.0.get(pin.from.bundle())?;
        (held.pin == *pin).then_some(held.world)
    }

    /// Each bundle that declares a setup, with it, in the bundles' order.
    pub fn setups(&self) -> impl Iterator<Item = (&PluginName, &Setup)> {
        self.0
            .iter()
            .filter_map(|(name, shipped)| Some((name, shipped.setup.as_ref()?)))
    }
}

/// Test support: the calendar's bundle manifest, as the box's release ships it; the one source
/// tree that includes it.
#[cfg(any(test, feature = "nothing"))]
pub const ICS_BUNDLE: &str = include_str!("../../../plugin-ics/plugin.toml");

/// Test support: a release whose bundles are pinned to the digests of nothing, for a test that
/// writes a plugin's first table and never syncs it.
#[cfg(any(test, feature = "nothing"))]
impl Release {
    #[must_use]
    pub fn of_nothing(bundles: impl IntoIterator<Item = (PluginName, World)>) -> Self {
        Self(
            bundles
                .into_iter()
                .map(|(name, world)| {
                    let pin = Pin::of_nothing(super::Whence::Release(name.clone()));
                    (
                        name,
                        Shipped {
                            pin,
                            world,
                            setup: None,
                        },
                    )
                })
                .collect(),
        )
    }

    /// This release, and each bundle of `other` this one ships nothing by the name of.
    #[must_use]
    pub fn or_shipping(mut self, other: Self) -> Self {
        for (name, shipped) in other.0 {
            self.0.entry(name).or_insert(shipped);
        }
        self
    }

    /// This release, with the source `plugin.toml`'s `text` declares.
    ///
    /// # Panics
    /// When `text` is no bundle manifest.
    #[must_use]
    pub fn shipping(mut self, text: &str) -> Self {
        let bundle: super::Bundle = toml::from_str(text).expect("a bundle manifest");
        let name = bundle.name().clone();
        let pin = Pin::of_nothing(super::Whence::Release(name.clone()));
        let setup = bundle.setup().cloned();
        let world = World::Source;
        self.0.insert(name, Shipped { pin, world, setup });
        self
    }
}
