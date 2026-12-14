//! The link that tells the generic APK which box to pair with, `suzatary://box/<host>`.

use crate::part::Part;
use qrcode::{Color, EcLevel, QrCode};

/// A box's DNS name as `nix/apk-profile.nix` and `Box.hostOf` accept it: lower case, at least two labels,
/// no scheme, port or path. A link made from it opens the pairing screen's field and nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PairLink(String);

impl PairLink {
    /// None for a host that is no such name: an address, `localhost`, or a name with a port.
    pub(crate) fn of(host: &str) -> Option<PairLink> {
        let label = |l: &str| {
            (1..=63).contains(&l.len())
                && l.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                && !l.starts_with('-')
                && !l.ends_with('-')
        };
        let named = host.len() <= 253 && host.split('.').count() >= 2 && host.split('.').all(label);
        named.then(|| PairLink(format!("suzatary://box/{host}")))
    }

    /// Its QR code, one dark-or-light cell per module. A link this short always fits a code.
    pub(crate) fn qr(&self) -> Part {
        let code = QrCode::with_error_correction_level(&self.0, EcLevel::M)
            .expect("a link of at most 270 bytes fits a QR code");
        Part::Qr {
            dark: code
                .to_colors()
                .into_iter()
                .map(|c| c == Color::Dark)
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names `Box.hostOf` and `nix/apk-profile.nix` accept are the names a link is made for.
    #[test]
    fn only_a_dns_name_makes_a_link() {
        for named in ["box.example.ts.net", "a-b.c1.test"] {
            assert!(PairLink::of(named).is_some(), "{named}");
        }
        for other in [
            "",
            "localhost",
            "127.0.0.1:8787",
            "box.example.ts.net:8443",
            "Box.example.test",
            "-a.example.test",
            "a..example.test",
            "https://box.example.test",
        ] {
            assert_eq!(PairLink::of(other), None, "{other}");
        }
    }
}
