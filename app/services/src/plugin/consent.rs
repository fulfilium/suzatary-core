//! What one consent to an account's grant asks, over every plugin that uses the grant.

use std::collections::BTreeSet;

use suzatary_grant::{AuthCode, Flow};
use suzatary_health::health::plugin::CredentialName;

use super::{Grant, Manifest};

/// What a sign-in to an authorization-code grant asks its provider, given the parts the kept
/// grant holds. It asks every part a use needs, the held ones too: merging a new grant with an
/// earlier one is no rule of RFC 6749, so asking only the new parts could keep a grant that lost
/// the old ones. The card names `new`.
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

/// Whether the sign-in `held` is read through is asked for all that `wanted` asks: both sign in
/// at one provider, and what `tables` ask of `held`'s grant holds every scope of `wanted`'s. A
/// scope is a name in its provider's space, so the token address says whose it is and no more.
#[must_use]
pub fn covers(tables: &[Manifest], held: &Manifest, wanted: &Manifest) -> bool {
    let (Some((grant, flow)), Some((sought, other))) = (
        held.allowed().auth_code_grant(),
        wanted.allowed().auth_code_grant(),
    ) else {
        return false;
    };
    let Some(Consent::Ask {
        flow: consented,
        asked,
        ..
    }) = Consent::of(tables, grant.name(), &BTreeSet::new())
    else {
        return false;
    };
    let asked: BTreeSet<&str> = (asked.iter())
        .filter_map(|part| consented.parts().get(part))
        .flat_map(|part| part.scopes().iter().map(String::as_str))
        .collect();
    let mut needed = scopes(sought).peekable();
    flow.token() == other.token()
        && needed.peek().is_some()
        && needed.all(|scope| asked.contains(scope))
}

/// The scopes of the parts `grant` needs.
fn scopes(grant: &Grant) -> impl Iterator<Item = &str> {
    let parts = match grant.flow() {
        Flow::AuthCode(flow) => Some(flow.parts()),
        Flow::Password | Flow::DeviceCode(_) | Flow::JwtBearer(_) => None,
    };
    parts.into_iter().flat_map(|parts| {
        (grant.needs().parts().iter())
            .filter_map(|part| parts.get(part))
            .flat_map(|part| part.scopes().iter().map(String::as_str))
    })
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
