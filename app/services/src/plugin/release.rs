//! The bundles a deployment can connect: those the deployed release ships and those its
//! `[[plugins]]` tables admit, each pinned as a manifest would pin it.

use std::collections::BTreeMap;

use super::{Does, Pin, Setup, World};
use suzatary_health::health::plugin::PluginName;

/// Every bundle of the release's `.#suzatary-plugins`, by its directory's name, and every bundle
/// the instance admits, by its own. A name's first bundle is what a template pins when it writes a
/// plugin's first table, and the setup Settings offers it by.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Release(BTreeMap<PluginName, Vec<Shipped>>);

/// One bundle of the release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shipped {
    pub pin: Pin,
    /// The world its component exports; `None` for one this host cannot run.
    pub world: Option<World>,
    /// `None` for a bundle that does not say.
    pub does: Option<Does>,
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

    /// These bundles, those of one name in their order here.
    #[must_use]
    pub fn new(bundles: impl IntoIterator<Item = Shipped>) -> Self {
        let mut held: BTreeMap<PluginName, Vec<Shipped>> = BTreeMap::new();
        for shipped in bundles {
            let name = shipped.pin.from.bundle().clone();
            held.entry(name).or_default().push(shipped);
        }
        Self(held)
    }

    /// This release and the bundles a deployment admits, which come first of their name, since
    /// they are what the deployment runs.
    #[must_use]
    pub fn admitting(self, admitted: impl IntoIterator<Item = Shipped>) -> Self {
        Self::new(admitted.into_iter().chain(self.0.into_values().flatten()))
    }

    /// The pin of the bundle named `bundle`, or `None` when the release ships none.
    #[must_use]
    pub fn pin(&self, bundle: &PluginName) -> Option<&Pin> {
        Some(&self.0.get(bundle)?.first()?.pin)
    }

    /// The world of the bundle `pin` names, or `None` when this release holds none of those bytes
    /// or this host cannot run them.
    #[must_use]
    pub fn world(&self, pin: &Pin) -> Option<World> {
        self.shipped(pin)?.world
    }

    /// What the bundle `pin` names says it does, or `None` when this release holds none of those
    /// bytes or they do not say.
    #[must_use]
    pub fn does(&self, pin: &Pin) -> Option<&Does> {
        self.shipped(pin)?.does.as_ref()
    }

    /// What the bundle named `bundle` says it does: the words for a table known by its name alone.
    #[must_use]
    pub fn does_of(&self, bundle: &PluginName) -> Option<&Does> {
        self.0.get(bundle)?.first()?.does.as_ref()
    }

    fn shipped(&self, pin: &Pin) -> Option<&Shipped> {
        let named = self.0.get(pin.from.bundle())?;
        named.iter().find(|shipped| shipped.pin == *pin)
    }

    /// Each bundle that declares a setup, with it, in the bundles' order.
    pub fn setups(&self) -> impl Iterator<Item = (&PluginName, &Setup)> {
        (self.0.iter()).filter_map(|(name, shipped)| Some((name, shipped.first()?.setup.as_ref()?)))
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
        Self::new(bundles.into_iter().map(|(name, world)| Shipped {
            pin: Pin::of_nothing(super::Whence::Release(name)),
            world: Some(world),
            does: None,
            setup: None,
        }))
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
    pub fn shipping(self, text: &str) -> Self {
        let bundle: super::Bundle = toml::from_str(text).expect("a bundle manifest");
        self.admitting([Shipped {
            pin: Pin::of_nothing(super::Whence::Release(bundle.name().clone())),
            world: Some(World::Source),
            does: bundle.does().cloned(),
            setup: bundle.setup().cloned(),
        }])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::{Digest, Whence};

    /// Two tables may pin different bytes under one bundle's name: each is read by the bytes it
    /// pins, and a template pins the bundle the deployment admits first.
    #[test]
    fn a_world_is_read_by_the_pin_and_not_by_the_bundles_name() {
        let ours = PluginName::known("relay");
        let shipping = |bytes: &[u8], world| Shipped {
            pin: Pin {
                component: Digest::of(bytes),
                ..Pin::of_nothing(Whence::Release(ours.clone()))
            },
            world,
            does: None,
            setup: None,
        };
        let (new, old, unread) = (
            shipping(b"new", Some(World::Sink)),
            shipping(b"old", Some(World::Source)),
            shipping(b"unread", None),
        );
        let release = Release::new([unread.clone()]).admitting([old.clone(), new.clone()]);
        assert_eq!(release.world(&new.pin), Some(World::Sink));
        assert_eq!(release.world(&old.pin), Some(World::Source));
        assert_eq!(release.world(&unread.pin), None);
        assert_eq!(release.pin(&ours), Some(&old.pin));
    }
}
