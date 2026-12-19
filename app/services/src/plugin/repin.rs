//! What a deploy does with a bundle whose files are not the bytes its table pins.

use std::path::Path;

use super::{Digest, Pin};

/// What the host's admission found of a bundle's current files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found<'a> {
    pub files: Pin,
    pub contract: &'a str,
}

/// The decision over one plugin: the pin it has, and the files the host admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Repin {
    /// The files are the bytes the table pins.
    Same,
    /// The same plugin, built again: only the component's bytes differ, so the table pins `to`.
    Component {
        from: Digest,
        to: Digest,
    },
    Refused(Refusal),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The schema is another text, which is another plugin.
    Schema { pinned: Digest, found: Digest },
    /// The bundle now has a schema it had none of, or has none it had: another world.
    Shape,
    /// The component is linked at another contract than the running bundle's.
    Contract {
        pinned: Digest,
        found: Digest,
        live: String,
        linked: String,
    },
    /// No running bundle holds the pinned bytes, so there is no contract to compare.
    NoLive { pinned: Digest, found: Digest },
}

/// Decide for `pinned` and `found`. `live` reads the contract of the running bundle that holds
/// the pinned bytes, and runs only when the component differs and the schema does not.
#[must_use]
pub fn repin(
    pinned: &Pin,
    live: impl FnOnce() -> Option<&'static str>,
    found: &Found<'_>,
) -> Repin {
    match (pinned, &found.files) {
        (Pin::Table { schema: was, .. }, Pin::Table { schema: now, .. }) if was != now => {
            return Repin::Refused(Refusal::Schema {
                pinned: *was,
                found: *now,
            });
        }
        (Pin::Table { .. }, Pin::Table { .. }) | (Pin::Lookup { .. }, Pin::Lookup { .. }) => {}
        (Pin::Table { .. }, Pin::Lookup { .. }) | (Pin::Lookup { .. }, Pin::Table { .. }) => {
            return Repin::Refused(Refusal::Shape);
        }
    }
    let (pinned_component, found_component) = (*pinned.component(), *found.files.component());
    if found_component == pinned_component {
        return Repin::Same;
    }
    match live() {
        None => Repin::Refused(Refusal::NoLive {
            pinned: pinned_component,
            found: found_component,
        }),
        Some(live) if live != found.contract => Repin::Refused(Refusal::Contract {
            pinned: pinned_component,
            found: found_component,
            live: live.to_owned(),
            linked: found.contract.to_owned(),
        }),
        Some(_) => Repin::Component {
            from: pinned_component,
            to: found_component,
        },
    }
}

impl Refusal {
    /// The words of the refusal for the bundle in `dir`.
    #[must_use]
    pub fn says(&self, dir: &Path) -> String {
        match self {
            Self::Schema { pinned, found } => format!(
                "its schema in {} is {found}, and the instance pins {pinned}",
                dir.display()
            ),
            Self::Shape => format!(
                "its schema file in {} was added or removed since the instance pinned it",
                dir.display()
            ),
            Self::Contract {
                pinned,
                found,
                live,
                linked,
            } => format!(
                "its component in {} is {found}, and the instance pins {pinned}; it is linked at \
                 contract {linked} and the running bundle at {live}, which a person re-pins",
                dir.display()
            ),
            Self::NoLive { pinned, found } => format!(
                "its component in {} is {found}, and the instance pins {pinned}",
                dir.display()
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::Whence;

    fn pin() -> Pin {
        Pin::Table {
            from: Whence::parse("release:ics").expect("a whence"),
            component: Digest::of(b"component"),
            schema: Digest::of(b"schema"),
        }
    }

    fn found(component: &[u8], schema: &[u8], contract: &'static str) -> Found<'static> {
        Found {
            files: Pin::Table {
                from: Whence::parse("release:ics").expect("a whence"),
                component: Digest::of(component),
                schema: Digest::of(schema),
            },
            contract,
        }
    }

    /// A deploy re-pins only a rebuild of the same plugin: a new component at the contract the
    /// running one has and the schema it pins. Every other difference stays a person's.
    #[test]
    fn only_a_rebuilt_component_at_the_same_contract_and_schema_is_repinned() {
        let pinned = pin();
        let repin = |live: Option<&'static str>, found| super::repin(&pinned, || live, &found);
        assert_eq!(
            repin(None, found(b"component", b"schema", "0.8")),
            Repin::Same
        );
        assert_eq!(
            repin(Some("0.8"), found(b"rebuilt", b"schema", "0.8")),
            Repin::Component {
                from: Digest::of(b"component"),
                to: Digest::of(b"rebuilt"),
            }
        );
        assert_eq!(
            repin(Some("0.8"), found(b"rebuilt", b"another", "0.8")),
            Repin::Refused(Refusal::Schema {
                pinned: Digest::of(b"schema"),
                found: Digest::of(b"another"),
            })
        );
        assert_eq!(
            repin(Some("0.7"), found(b"rebuilt", b"schema", "0.8")),
            Repin::Refused(Refusal::Contract {
                pinned: Digest::of(b"component"),
                found: Digest::of(b"rebuilt"),
                live: "0.7".to_owned(),
                linked: "0.8".to_owned(),
            })
        );
        assert_eq!(
            repin(None, found(b"rebuilt", b"schema", "0.8")),
            Repin::Refused(Refusal::NoLive {
                pinned: Digest::of(b"component"),
                found: Digest::of(b"rebuilt"),
            })
        );
    }
}
