//! One thing a person does for a connection.

use super::{Checked, Params, Reach, Run, Seen, Standing};
use crate::settings::Words;
use suzatary_health::health::plugin::{CredentialName, PluginName};
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::slot::Slot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretName {
    Fixed(&'static str),
    /// The link its label names on the template's plugin: `PLUGIN_<PLUGIN>_<LABEL>`.
    Link,
}

/// A step as a template declares it, with blanks a connection's parameters fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepShape {
    /// A secret, with the template's words on it.
    Secret { name: SecretName, help: Words },
    /// The account's device-code consent for one slot, each a grant of its own.
    Consent(Slot),
    /// The client of the account's authorization-code grant, which the owner makes at the
    /// provider and pastes into its card; the bundle's words are on it.
    Client {
        help: Words,
        /// The client's id and secret, which a card asks for each.
        names: [CredentialName; 2],
    },
    /// The account's authorization-code sign-in, over the one grant its table declares.
    Grant,
    /// The model's sign-in.
    SignIn,
    /// A command at a terminal; `{email}` and `{subdir}` stand for the account's.
    Terminal {
        run: Run<&'static str>,
        why: &'static str,
    },
}

/// One thing the person does for a connection, filled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Paste a secret into a card's write-only field: the value travels only in the tap.
    Secret { name: String, help: Words },
    /// A device-code consent of the account's, for the slot.
    Consent { slot: Slot, account: EmailAddress },
    /// Make the client of the account's authorization-code grant, in the table of `bundle` that
    /// holds its sign-in, and paste it into its card.
    Client {
        account: EmailAddress,
        bundle: PluginName,
        help: Words,
    },
    /// The account's sign-in by authorization code, to the grant that table declares.
    Grant {
        account: EmailAddress,
        bundle: PluginName,
    },
    /// The model's sign-in.
    SignIn,
    /// Only the person can run a command at a terminal on the box.
    Terminal { run: Run<String>, why: &'static str },
}

impl StepShape {
    /// What the person does, before any parameter is chosen.
    #[must_use]
    pub fn sentence(&self) -> String {
        match self {
            StepShape::Secret { help, .. } => format!(
                "paste {} into the field of its card. {}",
                help.label.replace("{label} ", ""),
                help.text
            ),
            StepShape::Consent(slot) => slot.step_shape().to_owned(),
            StepShape::Client { help, .. } => format!(
                "make the account's client at its provider: {}. {}",
                help.label, help.text
            ),
            StepShape::Grant => {
                "tap the account's sign-in card: its provider asks you to let the box use the \
                 account, then sends you back here"
                    .to_owned()
            }
            StepShape::SignIn => "tap the model's sign-in card".to_owned(),
            StepShape::Terminal { why, .. } => {
                format!(
                    "run one command at a terminal on the box ({why}); its line in Settings shows \
                     the command"
                )
            }
        }
    }

    /// `None` where a blank names a parameter the shape lacks, which the catalog's law rules out.
    #[must_use]
    pub fn fill(&self, plugin: Option<&PluginName>, params: &Params) -> Option<Step> {
        let email = match params {
            Params::Address(email) | Params::Plugin { email, .. } => Some(email),
            Params::Nothing | Params::Label(_) | Params::Folder(_) | Params::Sender(_) => None,
        };
        Some(match self.clone() {
            StepShape::Secret {
                name: SecretName::Fixed(name),
                help,
            } => Step::Secret {
                name: name.to_owned(),
                help,
            },
            StepShape::Secret {
                name: SecretName::Link,
                help,
            } => match (plugin, params) {
                (Some(plugin), Params::Label(label)) => Step::Secret {
                    name: CredentialName::link(plugin, label).as_str().to_owned(),
                    help,
                },
                _ => return None,
            },
            StepShape::Consent(slot) => Step::Consent {
                slot,
                account: email?.clone(),
            },
            StepShape::Client { help, .. } => Step::Client {
                account: email?.clone(),
                bundle: plugin?.clone(),
                help,
            },
            StepShape::Grant => Step::Grant {
                account: email?.clone(),
                bundle: plugin?.clone(),
            },
            StepShape::SignIn => Step::SignIn,
            StepShape::Terminal { run, why } => {
                let text = run.text();
                let names = text.contains("{email}") || text.contains("{subdir}");
                // Each value is one shell word, so an address cannot inject into the command.
                let run = match email {
                    Some(email) => run.map(|text| {
                        text.replace("{email}", &super::reach::word(email.as_str()))
                            .replace(
                                "{subdir}",
                                &super::reach::word(&suzatary_mail::mail::account::slug_of(
                                    email.as_str(),
                                )),
                            )
                    }),
                    None if names => return None,
                    None => run.map(str::to_owned),
                };
                Step::Terminal { run, why }
            }
        })
    }
}

impl Step {
    /// What the person does, as a card lists it; a secret by its label, never its name.
    #[must_use]
    pub fn sentence(&self, reach: &Reach) -> String {
        match self {
            Step::Secret { name, help } => format!("set {} in its card's field", help.called(name)),
            Step::Consent { slot, account } => slot.step(account),
            Step::Client { help, .. } => {
                format!("make the account's client at its provider ({})", help.label)
            }
            Step::Grant { account, .. } => format!("sign {account} in from its card"),
            Step::SignIn => "sign the model in from its card".to_owned(),
            Step::Terminal { run, why } => {
                format!("at a terminal on the box: {} ({why})", run.shown(reach))
            }
        }
    }

    #[must_use]
    pub fn standing(&self, seen: &Seen<'_>) -> Standing {
        match (self, seen.checked) {
            (Step::Secret { name, help }, _) => {
                Standing::of_secret(help.called(name), (seen.secret)(name))
            }
            (Step::Consent { slot, account }, _) if (seen.grants)(None, account).holds(*slot) => {
                Standing::Kept
            }
            (Step::Consent { slot, .. }, _) => Standing::missing(slot.missing()),
            (
                Step::Client {
                    account,
                    bundle,
                    help,
                },
                _,
            ) => Standing::of_secret(
                help.label.to_string(),
                (seen.grants)(Some(bundle), account).account.client,
            ),
            (Step::Grant { account, bundle }, _)
                if (seen.grants)(Some(bundle), account).account.held =>
            {
                Standing::Kept
            }
            (Step::Grant { .. }, _) => Standing::missing("its sign-in"),
            (Step::SignIn | Step::Terminal { .. }, Checked::Once) => Standing::Kept,
            (Step::SignIn, Checked::Never) => Standing::missing("the model's sign-in"),
            (Step::Terminal { run, why }, Checked::Never) => Standing::ByHand {
                step: 0,
                command: run.shown(seen.reach),
                why: (*why).to_owned(),
            },
        }
    }
}
