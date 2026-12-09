//! A template: how one kind of connection is made, as data.

use std::borrow::Cow;

use super::{Check, Group, Params, SecretName, Shape, StepShape};
use crate::settings::{Page, Words};
use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::{ProdromeError, Value};
use suzatary_health::health::Refused;
use suzatary_health::health::plugin::{Origin, PluginName};
use suzatary_mail::mail::account::{ByPlugin, MailAccount, Proton, Sync, slug_of};
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::folders::Folders;
use suzatary_mail::mail::kept::Kept;
use suzatary_services::plugin::{Account, How, Manifest, Release, Setup, Steps};

/// How one kind of connection is made; every value that grants access is here or parsed by its
/// constructor. The catalog's are constants, a bundle's are its setup's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub id: TemplateId,
    pub group: Group,
    pub title: Cow<'static, str>,
    pub table: Table,
    pub steps: Cow<'static, [StepShape]>,
    pub check: Check,
}

impl Template {
    /// The template the bundle `plugin` declares by `setup`: a link per label, asked for in its
    /// card's field, or a plugin account, whose steps are the sign-in to each grant.
    #[must_use]
    pub fn of_setup(plugin: &PluginName, setup: &Setup) -> Self {
        let fragment = Fragment {
            plugin: plugin.clone(),
            origins: setup.origins().to_vec(),
        };
        let (table, steps) = match setup.steps() {
            Steps::Link(asked) => (
                Table::Link(fragment),
                vec![StepShape::Secret {
                    name: SecretName::Link,
                    help: Words {
                        label: Cow::Owned(asked.label().to_owned()),
                        text: Cow::Owned(asked.text().to_owned()),
                        page: Page::Unknown,
                    },
                }],
            ),
            Steps::Account(account) => (
                Table::Plugin(fragment, account.clone()),
                account
                    .consents
                    .iter()
                    .flat_map(|consent| match &consent.how {
                        How::DeviceCode(slot) => vec![StepShape::Consent(*slot)],
                        How::AuthCode { client } => vec![
                            StepShape::Client {
                                help: Words {
                                    label: Cow::Owned(client.label().to_owned()),
                                    text: Cow::Owned(client.text().to_owned()),
                                    page: Page::Unknown,
                                },
                            },
                            StepShape::Grant,
                        ],
                    })
                    .collect(),
            ),
        };
        let check = match table {
            Table::Plugin(..) => Check::MailSynced,
            _ => Check::Synced,
        };
        Self {
            id: TemplateId::Bundle(plugin.clone()),
            group: setup.group(),
            title: Cow::Owned(setup.title().to_owned()),
            table,
            steps: Cow::Owned(steps),
            check,
        }
    }

    /// The template of the bundle `plugin` where its setup is not in hand, as in the browser:
    /// the same link, in the plugins' group and named by the plugin alone.
    #[must_use]
    pub fn unshipped(plugin: &PluginName) -> Self {
        Self {
            id: TemplateId::Bundle(plugin.clone()),
            group: Group::Plugins,
            title: Cow::Owned(format!("a link of the {plugin} plugin")),
            table: Table::Link(Fragment {
                plugin: plugin.clone(),
                origins: Vec::new(),
            }),
            steps: Cow::Owned(vec![StepShape::Secret {
                name: SecretName::Link,
                help: Words {
                    label: Cow::Owned(format!("a credential of the {plugin} plugin")),
                    text: Cow::Borrowed(""),
                    page: Page::Unknown,
                },
            }]),
            check: Check::Synced,
        }
    }

    #[must_use]
    pub const fn shape(&self) -> Shape {
        self.table.shape()
    }

    /// The title of a conversation that connects it.
    #[must_use]
    pub fn called(&self) -> String {
        called(&self.title)
    }

    /// The setup conversation's first line; a box that keeps its Google client is never told to
    /// make one.
    #[must_use]
    pub fn opening(&self, client: crate::secrets::SecretState) -> String {
        let owed = self.steps.iter().filter(|step| match step {
            StepShape::GoogleClient => !client.is_set(),
            StepShape::Secret { .. }
            | StepShape::Consent(_)
            | StepShape::Client { .. }
            | StepShape::Grant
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

/// The title of a conversation that connects the template titled `title`.
#[must_use]
pub fn called(title: &str) -> String {
    let what = title.split(" (").next().unwrap_or(title);
    format!("Connect {what}")
}

/// The table of the instance file a template writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Table {
    /// None: every deployment has exactly one data repository.
    Always,
    /// None: every deployment runs its model.
    Model,
    /// A `url` credential its label names on the fragment's plugin.
    Link(Fragment),
    /// A `[[mail.accounts]]` entry of this kind.
    Account(AccountKind),
    /// A bundle's table with the grants its account setup declares, and the `[[mail.accounts]]`
    /// entry that names it.
    Plugin(Fragment, Account),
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
            Table::Account(AccountKind::Gmail | AccountKind::Google | AccountKind::Proton) => {
                Shape::Address
            }
            Table::Plugin(_, account) if account.choice.is_some() => Shape::Plugin,
            Table::Plugin(..) => Shape::Address,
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
    Proton,
}

impl AccountKind {
    #[must_use]
    pub const fn template(self) -> TemplateId {
        match self {
            AccountKind::Gmail => TemplateId::Gmail,
            AccountKind::Google => TemplateId::Google,
            AccountKind::Proton => TemplateId::Proton,
        }
    }

    /// The roster entry for `params`, with this kind's defaults.
    pub fn account(self, params: &Params) -> Result<MailAccount, Refused> {
        let (email, sync) = match (self, params) {
            (AccountKind::Gmail, Params::Address(email)) => (email, Sync::Gmail),
            (AccountKind::Google, Params::Address(email)) => (email, Sync::Google),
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
                    template: "a mail account".to_owned(),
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

    /// The built-in template's connection `account` is, or `None` for an account a plugin reads,
    /// whose connection is its plugin's table.
    #[must_use]
    pub fn connection(account: &MailAccount) -> Option<(Self, Params)> {
        let email = account.email.address().clone();
        match &account.sync {
            Sync::Gmail => Some((AccountKind::Gmail, Params::Address(email))),
            Sync::Google => Some((AccountKind::Google, Params::Address(email))),
            Sync::Proton(_) => Some((AccountKind::Proton, Params::Address(email))),
            Sync::Plugin(_) => None,
        }
    }
}

/// The manifest a bundle's template declares for its plugin, whose bundle the release ships
/// under the plugin's own name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    /// The bundle, by the release's name for it: the name of its first table, and the namespace
    /// its setup spells its grants in.
    pub plugin: PluginName,
    /// The origins it may reach before any grant.
    pub origins: Vec<Origin>,
}

impl Fragment {
    /// The `[[plugins]]` table named `table` that `account` declares for the option `choice`,
    /// pinned to the bundle `release` ships.
    ///
    /// # Errors
    /// [`Refused::Param`] for a text that is no option of the choice, and [`Refused::NoBundle`]
    /// when the release ships none.
    pub fn account_table(
        &self,
        release: &Release,
        account: &Account,
        (table, choice): (&PluginName, Option<&str>),
    ) -> Result<toml::Table, Refused> {
        let pin = release
            .pin(&self.plugin)
            .ok_or_else(|| Refused::NoBundle(self.plugin.to_string()))?;
        account
            .table(table, (pin, &self.origins), choice)
            .ok_or_else(|| Refused::Param {
                param: "choice",
                said: account.choice.as_ref().map_or_else(
                    || "the bundle has no choice".to_owned(),
                    |held| format!("{choice:?} is none of {}", held.options.join(", ")),
                ),
            })
    }

    /// [`Fragment::account_table`], read as the instance file reads a `[[plugins]]` table.
    ///
    /// # Errors
    /// The refusals of the table, and of the file's reading of it.
    pub fn account_manifest(
        &self,
        release: &Release,
        account: &Account,
        named: (&PluginName, Option<&str>),
    ) -> Result<Manifest, Refused> {
        Ok(Manifest::from_table(
            self.account_table(release, account, named)?,
        )?)
    }

    /// The roster entry of the account `email`, which the table `table` reads, keeping the
    /// `kept` folders.
    #[must_use]
    pub fn account_entry(table: &PluginName, email: &EmailAddress, kept: &[Kept]) -> MailAccount {
        let email = AccountEmail::folded(email);
        MailAccount {
            subdir: slug_of(email.as_str()),
            email,
            sync: Sync::Plugin(ByPlugin {
                plugin: table.to_string(),
                inbox_folders: Folders::inbox(),
                kept_folders: kept.to_vec(),
            }),
        }
    }

    /// The plugin's first table, pinned to the bundle `release` ships.
    ///
    /// # Errors
    /// [`Refused::NoBundle`] when the release ships none, and the refusal the file's table would
    /// get.
    pub fn manifest(&self, release: &Release) -> Result<Manifest, Refused> {
        let pin = release
            .pin(&self.plugin)
            .ok_or_else(|| Refused::NoBundle(self.plugin.to_string()))?;
        let origins: Vec<String> = self.origins.iter().map(ToString::to_string).collect();
        let origins: Vec<&str> = origins.iter().map(String::as_str).collect();
        Ok(Manifest::declare(
            self.plugin.as_str(),
            pin.clone(),
            &origins,
        )?)
    }
}

/// A template's name, as a stored act or line spells it: a catalog template's, or the name of the
/// bundle whose setup it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TemplateId {
    GitRemote,
    DriveCli,
    Gmail,
    Google,
    Proton,
    Model,
    Ntfy,
    Fcm,
    Bundle(PluginName),
}

impl TemplateId {
    /// Every catalog template, in [`super::CATALOG`]'s order.
    pub const CATALOG: [TemplateId; 8] = [
        TemplateId::GitRemote,
        TemplateId::DriveCli,
        TemplateId::Google,
        TemplateId::Gmail,
        TemplateId::Proton,
        TemplateId::Model,
        TemplateId::Ntfy,
        TemplateId::Fcm,
    ];

    /// The name a stored act spells.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            TemplateId::GitRemote => "git-remote",
            TemplateId::DriveCli => "drive-cli",
            TemplateId::Gmail => "lieer",
            TemplateId::Google => "google",
            TemplateId::Proton => "bridge",
            TemplateId::Model => "model",
            TemplateId::Ntfy => "ntfy",
            TemplateId::Fcm => "fcm",
            TemplateId::Bundle(name) => name.as_str(),
        }
    }

    /// A catalog template's name, else a bundle's by the plugin it names; whether the release
    /// ships that bundle is [`super::template`]'s question.
    pub fn parse(text: &str) -> Result<Self, Refused> {
        Self::CATALOG
            .into_iter()
            .find(|id| id.as_str() == text)
            .map_or_else(
                || {
                    PluginName::parse(text)
                        .map(TemplateId::Bundle)
                        .map_err(|_| Refused::Template(text.to_owned()))
                },
                Ok,
            )
    }

    /// The template where no release is in hand: the catalog's, or a bundle's
    /// [unshipped](Template::unshipped).
    #[must_use]
    pub fn template(&self) -> Template {
        super::catalog::of(self)
    }
}

impl Literal for TemplateId {
    fn to_value(&self) -> Value {
        Value::str(self.as_str())
    }

    fn from_value(value: &Value) -> Result<Self, ProdromeError> {
        Self::parse(&String::from_value(value)?)
            .map_err(|refused| ProdromeError::invalid(refused.to_string()))
    }
}

#[must_use]
pub fn channel_secrets(channel: crate::connect::Channel) -> Vec<&'static str> {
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
            | StepShape::Client { .. }
            | StepShape::Grant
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
