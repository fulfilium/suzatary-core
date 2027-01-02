//! One connection: a template applied to what a person chose.

use std::fmt;

use prodrome_data::literal::{ProdromeError, Value};
use serde::{Deserialize, Serialize};

use super::{Declared, Group, Params, Seen, Standing, Step, Table, Template, TemplateId};
use prodrome_data::literal::codec::{Constructor, Fields, Literal, record};
use suzatary_health::health::Refused;
use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::CredentialName;
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_services::plugin::{Entry, Release};

const MODEL_KEY: &str = "model";

/// A template applied to parameters of its shape; [`Connection::new`] is its only constructor.
/// It is the same connection whatever words its template was read with, so it compares by the
/// template's name and the parameters.
#[derive(Debug, Clone)]
pub struct Connection {
    template: Template,
    params: Params,
}

impl Connection {
    fn named(&self) -> (&TemplateId, &Params) {
        (&self.template.id, &self.params)
    }
}

impl PartialEq for Connection {
    fn eq(&self, other: &Self) -> bool {
        self.named() == other.named()
    }
}

impl Eq for Connection {}

impl PartialOrd for Connection {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Connection {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.named().cmp(&other.named())
    }
}

impl std::hash::Hash for Connection {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.named().hash(state);
    }
}

/// A connection's identity: a mail account is one key by its address, whatever syncs it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    pub group: Group,
    /// An address, a label, a folder, the model or a channel.
    pub name: String,
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.group.as_str(), self.name)
    }
}

impl Connection {
    pub fn new(template: Template, params: Params) -> Result<Self, Refused> {
        let shape = template.shape();
        if params.shape() != shape {
            return Err(Refused::Params {
                template: template.id.as_str().to_owned(),
                wanted: shape.wanted(),
            });
        }
        Ok(Self { template, params })
    }

    /// A connection from the template's name and its parameters' texts, read where no release
    /// is in hand: a bundle's template is unshipped until
    /// [`Connection::shipped`].
    pub fn parse(template: &str, params: &[String]) -> Result<Self, Refused> {
        let id = TemplateId::parse(template)?;
        let template = id.template();
        // A bundle's shape is its setup's, which only the release knows; two texts are an account
        // with a choice, and one text that is an address (no label holds an `@`) is an account
        // without one.
        let shape = match (&id, params) {
            (TemplateId::Bundle(_), [_, _]) => super::Shape::Plugin,
            (TemplateId::Bundle(_), [one]) if one.contains('@') => super::Shape::Address,
            _ => template.shape(),
        };
        let params = Params::parse(shape, template.id.as_str(), params)?;
        if params.shape() == shape && shape != template.shape() {
            return Ok(Self { template, params });
        }
        Self::new(template, params)
    }

    /// This connection with its template's words from `release`.
    ///
    /// # Errors
    /// [`Refused::Template`] for a bundle the release ships with no setup, or not at all.
    pub fn shipped(self, release: &Release) -> Result<Self, Refused> {
        Self::new(super::template(release, &self.template.id)?, self.params)
    }

    /// This connection with its template's words from `release`, or as it is where the release
    /// offers no template of that name.
    #[must_use]
    pub fn worded(&self, release: &Release) -> Self {
        self.clone()
            .shipped(release)
            .unwrap_or_else(|_| self.clone())
    }

    #[must_use]
    pub const fn id(&self) -> &TemplateId {
        &self.template.id
    }

    #[must_use]
    pub const fn template(&self) -> &Template {
        &self.template
    }

    #[must_use]
    pub const fn params(&self) -> &Params {
        &self.params
    }

    #[must_use]
    pub fn key(&self) -> Key {
        let template = self.template();
        let name = match (&template.table, &self.params) {
            (Table::Always, _) => "data".to_owned(),
            (Table::Model, _) => MODEL_KEY.to_owned(),
            (_, Params::Label(label)) => label.as_str().to_owned(),
            (_, Params::Address(email) | Params::Plugin { email, .. }) => email.as_str().to_owned(),
            (_, Params::Folder(folder)) => folder.to_string(),
            (_, Params::Nothing | Params::Sender(_)) => template.id.as_str().to_owned(),
        };
        Key {
            group: template.group,
            name,
        }
    }

    /// The address of the mail account it writes, and so of the mail that can go with it. A
    /// sign-in with no mail writes none, though the address may have mail by another connection.
    #[must_use]
    pub fn mail_address(&self) -> Option<&str> {
        match (&self.template.table, &self.params) {
            (Table::Proton, Params::Address(email)) => Some(email.as_str()),
            (Table::Plugin(_, setup), Params::Address(email) | Params::Plugin { email, .. }) => {
                match setup.entry {
                    Entry::Mail { .. } => Some(email.as_str()),
                    Entry::Alone => None,
                }
            }
            (
                Table::Proton | Table::Plugin(..),
                Params::Nothing | Params::Label(_) | Params::Folder(_) | Params::Sender(_),
            )
            | (Table::Proton, Params::Plugin { .. })
            | (Table::Link(_) | Table::Folder | Table::Always | Table::Model | Table::Sender, _) => {
                None
            }
        }
    }

    /// The register its health is read from, in the use the tables of `declared` make of it; none
    /// for what the box records no use of.
    #[must_use]
    pub fn source(&self, declared: &Declared) -> Option<SourceKey> {
        match (&self.template.table, &self.params) {
            (Table::Proton, Params::Address(email)) => {
                Some(SourceKey::Mail(AccountEmail::folded(email)))
            }
            (
                Table::Plugin(fragment, setup),
                Params::Address(email) | Params::Plugin { email, .. },
            ) => match setup.entry {
                Entry::Mail { .. } => Some(SourceKey::Mail(AccountEmail::folded(email))),
                Entry::Alone => {
                    let table = declared.signed_in(&fragment.plugin, email)?;
                    declared.running(table.name())?.1.key(table.name())
                }
            },
            (Table::Link(fragment), Params::Label(label)) => {
                let (table, role) = declared.running(&fragment.plugin)?;
                let credential = CredentialName::link(&fragment.plugin, label);
                role.key_of(table.allowed(), &credential)
            }
            (Table::Folder, _) => Some(SourceKey::Drive),
            (
                Table::Link(_),
                Params::Nothing
                | Params::Address(_)
                | Params::Plugin { .. }
                | Params::Folder(_)
                | Params::Sender(_),
            )
            | (
                Table::Plugin(..) | Table::Proton | Table::Always | Table::Model | Table::Sender,
                _,
            ) => None,
        }
    }

    /// What the owner calls it at the start of a sentence (`your Work calendar`).
    #[must_use]
    pub fn called(&self) -> String {
        let template = self.template();
        match (&template.table, &self.params) {
            (Table::Link(_), Params::Label(label)) if template.group == Group::Calendar => {
                format!("your {} calendar", label.shown())
            }
            (Table::Link(_), Params::Label(label)) => format!("the {} link", label.shown()),
            (Table::Plugin(_, setup), Params::Address(email) | Params::Plugin { email, .. })
                if setup.entry == Entry::Alone && template.group == Group::Calendar =>
            {
                format!("{email}'s calendar")
            }
            (_, Params::Address(email) | Params::Plugin { email, .. }) => email.to_string(),
            (_, Params::Folder(folder)) => format!("the Drive folder {folder}"),
            (_, Params::Sender(sender)) => format!("the Firebase sender {}", sender.as_str()),
            (Table::Always, _) => "the data repository".to_owned(),
            (
                Table::Model
                | Table::Link(_)
                | Table::Proton
                | Table::Plugin(..)
                | Table::Folder
                | Table::Sender,
                _,
            ) => template.title.clone().into_owned(),
        }
    }

    /// The place in the instance file it writes; no table holds a secret's value.
    #[must_use]
    pub fn writes(&self) -> String {
        match (&self.template.table, &self.params) {
            (Table::Link(fragment), _) => format!(
                "one link for {}",
                super::catalog::grouped(self.template.group, fragment.plugin.as_str())
            ),
            (Table::Proton, _) => format!("a [[mail.accounts]] entry for {}", self.key().name),
            (Table::Plugin(fragment, setup), _) => match setup.entry {
                Entry::Mail { .. } => format!(
                    "a [[plugins]] table for {} and a [[mail.accounts]] entry for {}",
                    fragment.plugin,
                    self.key().name
                ),
                Entry::Alone => format!("a sign-in for {}, with no mail,", self.key().name),
            },
            (Table::Folder, _) => format!("{} in [secretary] drive_allow", self.key().name),
            (Table::Sender, _) => "fcm_sender in [notify]".to_owned(),
            (Table::Always, _) => "nothing: every deployment has one".to_owned(),
            (Table::Model, _) => "nothing: every deployment runs its model".to_owned(),
        }
    }

    #[must_use]
    pub fn steps(&self) -> Vec<Step> {
        let template = self.template();
        let plugin = match &template.table {
            Table::Link(fragment) | Table::Plugin(fragment, _) => Some(&fragment.plugin),
            Table::Always | Table::Model | Table::Proton | Table::Folder | Table::Sender => None,
        };
        template
            .steps
            .iter()
            .filter_map(|shape| shape.fill(plugin, &self.params))
            .collect()
    }

    /// The secret-store names its steps ask for, which go with it when it is removed.
    #[must_use]
    pub fn secrets(&self) -> Vec<String> {
        self.steps()
            .into_iter()
            .filter_map(|step| match step {
                Step::Secret { name, .. } => Some(name),
                Step::Consent { .. }
                | Step::Client { .. }
                | Step::Grant { .. }
                | Step::SignIn
                | Step::Terminal { .. } => None,
            })
            .collect()
    }

    /// Its steps' standing, joined; the reader joins its check's results.
    #[must_use]
    pub fn standing(&self, seen: &Seen<'_>) -> Standing {
        self.steps()
            .iter()
            .enumerate()
            .map(|(at, step)| step.standing(seen).at_step(at))
            .fold(Standing::Kept, Standing::join)
    }

    #[must_use]
    pub fn unmet(&self, seen: &Seen<'_>) -> Vec<Step> {
        self.steps()
            .into_iter()
            .filter(|step| step.standing(seen) != Standing::Kept)
            .collect()
    }
}

const CONNECTION: Constructor = ("Connection", &["template", "params"]);

// By hand: its reads refuse as `Fields` does.
impl Literal for Connection {
    const CONSTRUCTORS: &'static [Constructor] = &[CONNECTION];

    fn to_value(&self) -> Value {
        record(
            CONNECTION,
            vec![
                Value::str(self.template.id.as_str()),
                self.params.texts().to_value(),
            ],
        )
    }

    fn from_value(value: Value) -> Result<Self, ProdromeError> {
        let mut fields = Fields::of(value, CONNECTION)?;
        Self::parse(
            &fields.get::<String>("template")?,
            &fields.get::<Vec<String>>("params")?,
        )
        .map_err(|refused| ProdromeError::invalid(refused.to_string()))
    }
}

#[derive(Serialize, Deserialize)]
struct Spelled {
    template: String,
    params: Vec<String>,
}

impl Serialize for Connection {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Spelled {
            template: self.template.id.as_str().to_owned(),
            params: self.params.texts(),
        }
        .serialize(serializer)
    }
}

// Read through `parse`, so a stored act names only a connection the constructor admits.
impl<'de> Deserialize<'de> for Connection {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let spelled = Spelled::deserialize(deserializer)?;
        Self::parse(&spelled.template, &spelled.params).map_err(serde::de::Error::custom)
    }
}
