//! What one consent to an account's grant asks, over every plugin that uses the grant.

use std::collections::BTreeSet;

use suzatary_grant::{AuthCode, Flow};
use suzatary_health::health::plugin::CredentialName;

use super::Manifest;

/// What a sign-in to an authorization-code grant asks its provider, given the parts the kept
/// grant holds.
///
/// The consent asks for every part a use needs, the held ones too. A provider that merges a new
/// grant with an earlier one (Google's `include_granted_scopes`) is no rule of RFC 6749, so a
/// consent that asked only for the new parts could keep a grant that has lost the old ones. The
/// provider's page shows the owner only what it has not granted before, and the box's card names
/// `new`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Consent<'a> {
    /// The grant holds every part a use of it needs.
    Held,
    Ask {
        flow: &'a AuthCode,
        /// Every part a use needs, each once.
        asked: BTreeSet<&'a str>,
        /// The parts of `asked` the grant does not hold, never none.
        new: BTreeSet<&'a str>,
    },
}

impl<'a> Consent<'a> {
    /// The consent to the grant `name` that `manifests` use, when it holds `held`; `None` when
    /// none of them uses an authorization-code grant of that name.
    pub fn of(
        manifests: impl IntoIterator<Item = &'a Manifest>,
        name: &CredentialName,
        held: &BTreeSet<String>,
    ) -> Option<Self> {
        let uses: Vec<_> = manifests
            .into_iter()
            .flat_map(|manifest| manifest.allowed().grants())
            .filter(|grant| grant.name() == name)
            .collect();
        let flow = match uses.first()?.flow() {
            Flow::AuthCode(flow) => flow,
            Flow::Password | Flow::DeviceCode(_) | Flow::JwtBearer(_) => return None,
        };
        let asked: BTreeSet<&str> = uses
            .iter()
            .flat_map(|grant| grant.needs().parts().iter().map(String::as_str))
            .collect();
        let new: BTreeSet<&str> = asked
            .iter()
            .copied()
            .filter(|part| !held.contains(*part))
            .collect();
        Some(if new.is_empty() {
            Consent::Held
        } else {
            Consent::Ask { flow, asked, new }
        })
    }
}

#[cfg(test)]
mod tests {
    use suzatary_health::health::plugin::PluginName;

    use super::super::manifest::tests::{ACCOUNT, parse_all};
    use super::*;

    /// One consent serves every bundle of an account: it asks the union of the parts their uses
    /// need, names as new only those the kept grant does not hold, and asks nothing once it holds
    /// them all. A part held that no use needs is not asked again.
    #[test]
    fn a_consent_asks_the_union_of_its_uses_parts() {
        let plugins = parse_all(ACCOUNT).expect("two bundles of one account");
        let name = CredentialName::parse(&PluginName::known("mail"), "PLUGIN_MAIL_ACCOUNT")
            .expect("a name");
        let held = |parts: &[&str]| parts.iter().map(|part| (*part).to_owned()).collect();
        let asked = |held: &BTreeSet<String>| match Consent::of(&plugins, &name, held) {
            Some(Consent::Ask { asked, new, .. }) => Some((asked, new)),
            Some(Consent::Held) => None,
            None => panic!("an authorization-code grant"),
        };
        let both = BTreeSet::from(["calendar", "mail"]);
        assert_eq!(asked(&held(&[])), Some((both.clone(), both.clone())));
        assert_eq!(
            asked(&held(&["mail"])),
            Some((both.clone(), BTreeSet::from(["calendar"])))
        );
        assert_eq!(asked(&held(&["calendar", "mail"])), None);
        assert_eq!(
            asked(&held(&["calendar"])),
            Some((both, BTreeSet::from(["mail"])))
        );
        let alone = Consent::of(&plugins[..1], &name, &held(&["calendar"]));
        assert!(
            matches!(alone, Some(Consent::Ask { asked, .. }) if asked == BTreeSet::from(["mail"]))
        );
    }
}
