//! What the box uses, by the use it makes of it: the key its health register holds each use's
//! results under.

use std::fmt;

use prodrome_data::sign::PublicKey;
use serde::{Deserialize, Serialize};

use crate::health::plugin::{CredentialName, PluginName};
use suzatary_mail::mail::account_email::AccountEmail;

/// One use the box makes of something outside it: a plugin that is read and a plugin that is
/// delivered through are two keys, so what a read came to says nothing of a delivery. Its print is
/// its name in the health register and parses back to it: `mail:ada@example.test`, `plugin:ics`,
/// `link:ics/PLUGIN_ICS_WORK`, `delivery:fcm`, `drive`, `search`, `device:<64 hex>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum SourceKey {
    /// A mail account's sync.
    Mail(AccountEmail),
    /// A plugin's runs: whether what each reported was stored.
    Plugin(PluginName),
    /// A plugin's fetches of one credential's link.
    Link {
        /// The plugin.
        plugin: PluginName,
        /// The credential, in the plugin's namespace.
        credential: CredentialName,
    },
    /// The deliveries through a plugin's sink.
    Delivery(PluginName),
    /// The Drive folders the secretary may read, listed together.
    Drive,
    /// The model's own web search.
    Search,
    /// What a device says it holds unsent or could not make, by the key that signs its reports.
    Device(PublicKey),
}

/// Text that names no source.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a source: {0:?}")]
pub struct NotASource(String);

impl SourceKey {
    /// Parse a print.
    pub fn parse(text: &str) -> Result<Self, NotASource> {
        let parsed = match text.split_once(':') {
            None if text == "drive" => Some(Self::Drive),
            None if text == "search" => Some(Self::Search),
            Some(("device", rest)) => PublicKey::new(rest).ok().map(Self::Device),
            Some(("mail", rest)) => AccountEmail::new(rest).ok().map(Self::Mail),
            Some(("plugin", rest)) => PluginName::parse(rest).ok().map(Self::Plugin),
            Some(("delivery", rest)) => PluginName::parse(rest).ok().map(Self::Delivery),
            Some(("link", rest)) => rest.split_once('/').and_then(|(plugin, credential)| {
                let plugin = PluginName::parse(plugin).ok()?;
                let credential = CredentialName::parse(&plugin, credential).ok()?;
                Some(Self::Link { plugin, credential })
            }),
            _ => None,
        };
        parsed.ok_or_else(|| NotASource(text.to_owned()))
    }
}

impl fmt::Display for SourceKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mail(email) => write!(f, "mail:{email}"),
            Self::Plugin(plugin) => write!(f, "plugin:{plugin}"),
            Self::Link { plugin, credential } => write!(f, "link:{plugin}/{credential}"),
            Self::Delivery(plugin) => write!(f, "delivery:{plugin}"),
            Self::Drive => f.write_str("drive"),
            Self::Search => f.write_str("search"),
            Self::Device(key) => write!(f, "device:{}", key.as_str()),
        }
    }
}

impl TryFrom<String> for SourceKey {
    type Error = NotASource;
    fn try_from(text: String) -> Result<Self, NotASource> {
        Self::parse(&text)
    }
}

impl From<SourceKey> for String {
    fn from(key: SourceKey) -> String {
        key.to_string()
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// Two keys Ed25519 accepts: the base point and the identity.
    const BASE_POINT: &str = "5866666666666666666666666666666666666666666666666666666666666666";
    const IDENTITY: &str = "0100000000000000000000000000000000000000000000000000000000000000";

    fn key() -> impl Strategy<Value = SourceKey> {
        let email = "[a-z0-9]{1,8}(\\.[a-z0-9]{1,3})?@[a-z]{1,6}\\.(test|example)"
            .prop_map(|text| AccountEmail::new(&text).expect("a lower-case address"));
        let plugin =
            "[a-z][a-z0-9]{0,8}".prop_map(|name| PluginName::parse(&name).expect("a name"));
        let link = (plugin.clone(), "[A-Z0-9_]{1,12}").prop_map(|(plugin, label)| {
            let credential =
                CredentialName::parse(&plugin, &format!("{}{label}", plugin.credential_prefix()))
                    .expect("a credential in its namespace");
            SourceKey::Link { plugin, credential }
        });
        prop_oneof![
            email.prop_map(SourceKey::Mail),
            plugin.clone().prop_map(SourceKey::Plugin),
            plugin.prop_map(SourceKey::Delivery),
            link,
            Just(SourceKey::Drive),
            Just(SourceKey::Search),
            proptest::sample::select(vec![BASE_POINT, IDENTITY]).prop_map(|hex| {
                SourceKey::Device(PublicKey::new(hex).expect("a point on the curve"))
            }),
        ]
    }

    proptest! {
        /// The register's file names each source by its print, so a print parses back to the
        /// source it printed, as JSON's map key too.
        #[test]
        fn a_source_survives_print_and_parse(key in key()) {
            prop_assert_eq!(SourceKey::parse(&key.to_string()), Ok(key.clone()));
            let keyed = std::collections::BTreeMap::from([(key.clone(), 1)]);
            let json = serde_json::to_string(&keyed).expect("prints");
            prop_assert_eq!(
                serde_json::from_str::<std::collections::BTreeMap<SourceKey, i32>>(&json)
                    .expect("parses"),
                keyed
            );
        }
    }

    /// Text that is no print is refused, a credential outside its plugin's namespace included.
    #[test]
    fn text_that_no_source_prints_is_refused() {
        for text in [
            "",
            "drive:",
            "ada@example.test",
            "mail:Ada@example.test",
            "link:ics",
            "plugin:",
            "link:ics/PLUGIN_OTHER_WORK",
            "calendar:ada@example.test",
        ] {
            assert!(SourceKey::parse(text).is_err(), "{text:?} parsed");
        }
    }
}
