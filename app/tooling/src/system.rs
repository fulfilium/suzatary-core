//! Which Linux the box is, told as `scripts/box.sh` tells it.

use std::path::Path;

/// The file a `NixOS` system has.
pub const NIXOS_MARKER: &str = "/etc/NIXOS";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// The system configuration declares what the box runs.
    NixOs,
    /// Another Linux with Nix, where `box -- install` puts the units.
    Other,
}

impl System {
    #[must_use]
    pub fn read(marker: &Path) -> System {
        if marker.exists() {
            System::NixOs
        } else {
            System::Other
        }
    }
}
