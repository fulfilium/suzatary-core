//! What the owner is told when the box asks for a secret, keyed by its name.

use std::borrow::Cow;

use crate::connect::{ROUTINE_TOKEN, RoutineId};
use suzatary_health::health::Label;
use suzatary_health::health::plugin::PluginName;
use suzatary_services::plugin::Release;

/// How to find one secret's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Help {
    pub text: Cow<'static, str>,
    /// The issuing page, always https.
    pub link: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Unknown,
    At(&'static str),
    /// The page of the routine `[coding]` declares.
    Routine,
}

/// What a template tells the owner of one secret; a bundle's are its manifest's, shown as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// What the owner calls it; `{label}` is a plugin link's label.
    pub label: Cow<'static, str>,
    pub text: Cow<'static, str>,
    pub page: Page,
}

impl Help {
    /// The help on the secret `name`, from the catalog's words or those of a bundle `release`
    /// ships.
    #[must_use]
    pub fn of(name: &str, routine: Option<&RoutineId>, release: &Release) -> Option<Self> {
        let Words { text, page, .. } = Words::of(name, release)?;
        let link = match page {
            Page::Unknown => None,
            Page::At(href) => Some(href.to_owned()),
            Page::Routine => Some(routine?.page()),
        };
        Some(Self { text, link })
    }

    /// What the owner calls the secret `name`, never the name itself; a plugin's key has its
    /// bundle's words only where `release` holds the bundle.
    #[must_use]
    pub fn label(name: &str, release: &Release) -> String {
        match (Words::of(name, release), credential(name)) {
            (Some(words), _) => words.called(name),
            (None, Some((plugin, suffix))) => {
                let plugin = plugin.to_lowercase();
                let does = PluginName::parse(&plugin)
                    .ok()
                    .and_then(|bundle| release.does_of(&bundle));
                match does {
                    Some(does) => format!("the key of “{}”", does.labelled(&Label::read(suffix))),
                    None => key_of(&plugin),
                }
            }
            (None, None) => "a key this deployment declares".to_owned(),
        }
    }
}

/// A key of the plugin named `plugin`, where its bundle's words are not in hand.
pub(crate) fn key_of(plugin: &str) -> String {
    format!("a key of “{plugin}”")
}

/// A plugin credential's plugin and the rest of its name: `ICS` and `WORK` of `PLUGIN_ICS_WORK`.
fn credential(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix("PLUGIN_")
        .and_then(|rest| rest.split_once('_'))
}

impl Words {
    /// The words of one of the two secrets that make a client, `part` of the client the bundle
    /// describes.
    #[must_use]
    pub(crate) fn of_client(&self, part: &str) -> Self {
        Self {
            label: Cow::Owned(format!("the client {part} of {}", self.label)),
            ..self.clone()
        }
    }

    /// What the owner calls the secret `name` these words are of.
    #[must_use]
    pub fn called(&self, name: &str) -> String {
        match credential(name) {
            Some((_, suffix)) => self.label.replace("{label}", &Label::read(suffix)),
            None => self.label.clone().into_owned(),
        }
    }

    fn of(name: &str, release: &Release) -> Option<Self> {
        crate::connect::secret_words(name, release).or(match name {
            ROUTINE_TOKEN => Some(Self {
                label: Cow::Borrowed("the coding routine's token"),
                text: Cow::Borrowed("On the routine's page, generate its API trigger's token."),
                page: Page::Routine,
            }),
            // Set only at a terminal; listed so a page can label it.
            "PROTON_BRIDGE_PASSWORD" => Some(Self {
                label: Cow::Borrowed("the Proton Bridge password"),
                text: Cow::Borrowed("In `protonmail-bridge --cli`, `info` prints it."),
                page: Page::Unknown,
            }),
            crate::settings::DATA_PUSH_TOKEN => Some(Self {
                label: Cow::Borrowed("the data repository's push token"),
                text: Cow::Borrowed(
                    "On GitHub, create a fine-grained token for the data repository \
                               alone, with Contents read and write.",
                ),
                page: Page::At("https://github.com/settings/personal-access-tokens/new"),
            }),
            suzatary_services::repos::TOKEN => Some(Self {
                label: Cow::Borrowed("the repositories' token"),
                text: Cow::Borrowed(
                    "On GitHub, create a fine-grained token for the repositories the \
                               secretary reaches alone, with Contents and Pull requests read \
                               and write.",
                ),
                page: Page::At("https://github.com/settings/personal-access-tokens/new"),
            }),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every link is https, so a card never draws another scheme as a button.
    #[test]
    fn every_link_is_https() {
        let names = [
            ROUTINE_TOKEN,
            crate::settings::DATA_PUSH_TOKEN,
            suzatary_services::repos::TOKEN,
        ];
        let routine = routine();
        for name in names {
            let help = Help::of(name, Some(&routine), Release::none())
                .unwrap_or_else(|| panic!("{name} has help"));
            assert!(
                help.link.is_none_or(|link| link.starts_with("https://")),
                "{name}"
            );
        }
    }

    fn routine() -> RoutineId {
        "trig_01Example".parse().expect("a routine id")
    }
}
