//! A template: how one kind of connection is made, as data.

use super::{Check, Group, Params, Shape, StepShape};
use suzatary_health::health::Refused;
use suzatary_health::health::plugin::PluginName;
use suzatary_mail::mail::account::{Authority, MailAccount, MsImap, Proton, Sync, slug_of};
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_mail::mail::folders::Folders;
use suzatary_services::plugin::{Manifest, Release};

/// How one kind of connection is made; every value that grants access is here or parsed by its
/// constructor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Template {
    pub id: TemplateId,
    pub group: Group,
    pub title: &'static str,
    pub table: Table,
    pub steps: &'static [StepShape],
    pub check: Check,
}

impl Template {
    #[must_use]
    pub const fn shape(&self) -> Shape {
        self.table.shape()
    }

    /// The title of a conversation that connects it.
    #[must_use]
    pub fn called(&self) -> String {
        let what = self.title.split(" (").next().unwrap_or(self.title);
        format!("Connect {what}")
    }

    /// The setup conversation's first line; a box that keeps its Google client is never told to
    /// make one.
    #[must_use]
    pub fn opening(&self, client: crate::secrets::SecretState) -> String {
        let owed = self.steps.iter().filter(|step| match step {
            StepShape::GoogleClient => !client.is_set(),
            StepShape::Secret { .. }
            | StepShape::Consent(_)
            | StepShape::AuthCode
            | StepShape::SignIn
            | StepShape::Terminal { .. } => true,
        });
        let steps = owed.enumerate().map(|(at, step)| {
            let when = if at == 0 { "First," } else { "Then" };
            format!("{when} {}.", step.sentence())
        });
        std::iter::once(format!("Connect {}.", self.title))
            .chain(steps)
            .chain([
                format!("To begin, {}.", self.shape().asked()),
                "Each step after it stands on its line in Settings and in the Inbox.".to_owned(),
            ])
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The table of the instance file a template writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Table {
    /// None: every deployment has exactly one data repository.
    Always,
    /// None: every deployment runs its model.
    Model,
    /// A `url` credential its label names on the fragment's plugin.
    Link(Fragment),
    /// A `[[mail.accounts]]` entry of this kind.
    Account(AccountKind),
    /// A folder in `[secretary] drive_allow`.
    Folder,
    Channel(Channel),
}

/// A channel that wakes the owner's phones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Channel {
    Fcm,
    Ntfy,
}

impl Channel {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Channel::Ntfy => "ntfy",
            Channel::Fcm => "fcm",
        }
    }

    pub const ALL: [Channel; 2] = [Channel::Fcm, Channel::Ntfy];

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|channel| channel.as_str() == name)
    }

    #[must_use]
    pub const fn template(self) -> TemplateId {
        match self {
            Channel::Ntfy => TemplateId::Ntfy,
            Channel::Fcm => TemplateId::Fcm,
        }
    }
}

impl std::fmt::Display for Channel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl serde::Serialize for Channel {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for Channel {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Self::parse(&name).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "{name:?} is no notification channel; the channels are {}",
                Self::ALL.map(Channel::as_str).join(", ")
            ))
        })
    }
}

impl Table {
    #[must_use]
    pub const fn shape(&self) -> Shape {
        match self {
            Table::Always | Table::Model | Table::Channel(_) => Shape::Nothing,
            Table::Link(_) => Shape::Label,
            Table::Account(AccountKind::Microsoft) => Shape::Microsoft,
            Table::Account(AccountKind::Gmail | AccountKind::Google | AccountKind::Proton) => {
                Shape::Address
            }
            Table::Folder => Shape::Folder,
        }
    }
}

/// One kind of mail account per sync strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKind {
    /// Through lieer and its own sign-in.
    Gmail,
    /// Signed in from the box's card.
    Google,
    /// Over IMAP and XOAUTH2.
    Microsoft,
    Proton,
}

impl AccountKind {
    #[must_use]
    pub const fn of(sync: &Sync) -> Self {
        match sync {
            Sync::Gmail => AccountKind::Gmail,
            Sync::Google => AccountKind::Google,
            Sync::MsImap(_) => AccountKind::Microsoft,
            Sync::Proton(_) => AccountKind::Proton,
        }
    }

    #[must_use]
    pub const fn template(self) -> TemplateId {
        match self {
            AccountKind::Gmail => TemplateId::Gmail,
            AccountKind::Google => TemplateId::Google,
            AccountKind::Microsoft => TemplateId::MsImap,
            AccountKind::Proton => TemplateId::Proton,
        }
    }

    /// The roster entry for `params`, with this kind's defaults.
    pub fn account(self, params: &Params) -> Result<MailAccount, Refused> {
        let (email, sync) = match (self, params) {
            (AccountKind::Gmail, Params::Address(email)) => (email, Sync::Gmail),
            (AccountKind::Google, Params::Address(email)) => (email, Sync::Google),
            (AccountKind::Microsoft, Params::Microsoft { email, tenant }) => (
                email,
                Sync::MsImap(MsImap {
                    authority: *tenant,
                    inbox_folders: Folders::inbox(),
                    sent_folder: match tenant {
                        Authority::Organizations => "Sent Items",
                        Authority::Consumers => "Sent",
                    }
                    .to_owned(),
                }),
            ),
            (AccountKind::Proton, Params::Address(email)) => (
                email,
                Sync::Proton(Proton {
                    channel: "proton".to_owned(),
                    smtp_user: email.as_str().to_owned(),
                    send_addresses: vec![email.as_str().to_owned()],
                    inbox_folders: Folders::inbox(),
                }),
            ),
            _ => {
                return Err(Refused::Params {
                    template: "a mail account",
                    wanted: Table::Account(self).shape().wanted(),
                });
            }
        };
        let email = AccountEmail::folded(email);
        Ok(MailAccount {
            subdir: slug_of(email.as_str()),
            email,
            sync,
        })
    }

    #[must_use]
    pub fn params(account: &MailAccount) -> Params {
        let email = account.email.address().clone();
        match &account.sync {
            Sync::Gmail | Sync::Google | Sync::Proton(_) => Params::Address(email),
            Sync::MsImap(ms) => Params::Microsoft {
                email,
                tenant: ms.authority,
            },
        }
    }
}

/// The manifest a calendar-like template declares for its plugin, whose bundle the release ships
/// under the plugin's own name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fragment {
    /// The plugin, which is also its credentials' namespace and its release bundle's name.
    pub plugin: &'static PluginName,
    /// The origins it may reach before any grant.
    pub origins: &'static [&'static str],
}

impl Fragment {
    /// The plugin's first table, pinned to the bundle `release` ships.
    ///
    /// # Errors
    /// [`Refused::NoBundle`] when the release ships none, and the refusal the file's table would
    /// get.
    pub fn manifest(&self, release: &Release) -> Result<Manifest, Refused> {
        let pin = release
            .pin(self.plugin)
            .ok_or_else(|| Refused::NoBundle(self.plugin.to_string()))?;
        Ok(Manifest::declare(
            self.plugin.as_str(),
            pin.clone(),
            self.origins,
        )?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TemplateId {
    GitRemote,
    DriveCli,
    Ics,
    Gmail,
    Google,
    MsImap,
    Proton,
    Model,
    Ntfy,
    Fcm,
}

impl TemplateId {
    /// Every template, in [`super::CATALOG`]'s order.
    pub const ALL: [TemplateId; 10] = [
        TemplateId::GitRemote,
        TemplateId::DriveCli,
        TemplateId::Ics,
        TemplateId::Google,
        TemplateId::Gmail,
        TemplateId::MsImap,
        TemplateId::Proton,
        TemplateId::Model,
        TemplateId::Ntfy,
        TemplateId::Fcm,
    ];

    /// The name a stored act spells.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            TemplateId::GitRemote => "git-remote",
            TemplateId::DriveCli => "drive-cli",
            TemplateId::Ics => "ics",
            TemplateId::Gmail => "lieer",
            TemplateId::Google => "google",
            TemplateId::MsImap => "imap-device-code",
            TemplateId::Proton => "bridge",
            TemplateId::Model => "model",
            TemplateId::Ntfy => "ntfy",
            TemplateId::Fcm => "fcm",
        }
    }

    pub fn parse(text: &str) -> Result<Self, Refused> {
        Self::ALL
            .into_iter()
            .find(|id| id.as_str() == text)
            .ok_or_else(|| Refused::Template(text.to_owned()))
    }

    #[must_use]
    pub const fn template(self) -> &'static Template {
        super::catalog::of(self)
    }
}

prodrome_data::word_literal!(TemplateId: TemplateId::ALL => |id| id.as_str());

#[must_use]
pub fn channel_secrets(channel: crate::connect::Channel) -> Vec<&'static str> {
    use crate::connect::{SecretName, StepShape};
    channel
        .template()
        .template()
        .steps
        .iter()
        .filter_map(|step| match step {
            StepShape::Secret {
                name: SecretName::Fixed(secret),
                ..
            } => Some(*secret),
            StepShape::Secret {
                name: SecretName::Link,
                ..
            }
            | StepShape::Consent(_)
            | StepShape::GoogleClient
            | StepShape::AuthCode
            | StepShape::SignIn
            | StepShape::Terminal { .. } => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Google account's opening asks for the client only while the box keeps none.
    #[test]
    fn the_opening_asks_for_the_client_only_while_none_is_kept() {
        use crate::secrets::SecretState;
        let google = TemplateId::Google.template();
        let client = "make the box's Google Cloud client";
        assert!(google.opening(SecretState::Missing).contains(client));
        let kept = google.opening(SecretState::Set);
        assert!(!kept.contains(client), "{kept}");
        assert!(
            kept.contains("First, tap the account's Sign in with Google card"),
            "{kept}"
        );
    }

    /// A channel reads back from its name and its template writes it; an unknown name is refused.
    #[test]
    fn a_channel_reads_back_from_its_name_and_its_template_writes_it() {
        for channel in Channel::ALL {
            assert_eq!(Channel::parse(channel.as_str()), Some(channel));
            assert_eq!(channel.template().template().table, Table::Channel(channel));
            let read: Channel =
                serde_json::from_value(serde_json::json!(channel.as_str())).expect("a channel");
            assert_eq!(read, channel);
        }
        assert_eq!(Channel::parse("carrier-pigeon"), None);
        let refused = serde_json::from_value::<Channel>(serde_json::json!("carrier-pigeon"))
            .expect_err("no channel");
        assert!(refused.to_string().contains("fcm, ntfy"), "{refused}");
    }
}
