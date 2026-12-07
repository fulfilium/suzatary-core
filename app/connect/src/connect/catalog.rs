//! The templates: the catalog's, which a deployment connects with no bundle, and those its
//! release's bundles declare.

use std::borrow::Cow;

use super::{
    AccountKind, Channel, Check, Group, Run, SecretName, StepShape, Table, Template, TemplateId,
};
use crate::settings::{Page, Words};
use suzatary_health::health::Refused;
use suzatary_mail::mail::slot::Slot;
use suzatary_services::plugin::Release;

const GIT_REMOTE: Template = Template {
    id: TemplateId::GitRemote,
    group: Group::Storage,
    title: Cow::Borrowed("the data repository, pushed to its remote"),
    table: Table::Always,
    steps: Cow::Borrowed(&[StepShape::Terminal {
        run: Run::Shell(
            "git -C \"$(dirname \"$SUZATARY_INSTANCE\")\" remote add origin <the remote's URL>",
        ),
        why: "the box pushes what it writes to the data repository's remote; with none, \
              nothing leaves this box",
    }]),
    check: Check::Pushed,
};

const DRIVE_CLI: Template = Template {
    id: TemplateId::DriveCli,
    group: Group::Drive,
    title: Cow::Borrowed("a Proton Drive folder the secretary may read"),
    table: Table::Folder,
    steps: Cow::Borrowed(&[StepShape::Terminal {
        run: Run::Shell("~/bin/proton-drive auth login"),
        why: "the Drive's command line signs in at a terminal, and again whenever its \
              session expires",
    }]),
    check: Check::Listed,
};

const GMAIL: Template = Template {
    id: TemplateId::Gmail,
    group: Group::Mail,
    title: Cow::Borrowed("a Gmail account"),
    table: Table::Account(AccountKind::Gmail),
    steps: Cow::Borrowed(&[StepShape::Terminal {
        run: Run::Script("mkdir -p Mail/{subdir} && cd Mail/{subdir} && gmi init {email}"),
        why: "lieer's sign-in, in a browser",
    }]),
    check: Check::MailSynced,
};

/// One sign-in with Google grants the account's mail and calendars (view and edit).
const GOOGLE: Template = Template {
    id: TemplateId::Google,
    group: Group::Mail,
    title: Cow::Borrowed("a Google account (its mail and calendars)"),
    table: Table::Account(AccountKind::Google),
    steps: Cow::Borrowed(&[StepShape::GoogleClient, StepShape::AuthCode]),
    check: Check::MailSynced,
};

/// Sending is a second device-code grant, kept separate from reading's. A third, for the
/// account's calendars, is the owner's choice and no step of the template.
const MS_IMAP: Template = Template {
    id: TemplateId::MsImap,
    group: Group::Mail,
    title: Cow::Borrowed("a Microsoft 365 or Outlook account"),
    table: Table::Account(AccountKind::Microsoft),
    steps: Cow::Borrowed(&[
        StepShape::Consent(Slot::Imap),
        StepShape::Consent(Slot::Smtp),
    ]),
    check: Check::MailSynced,
};

const PROTON: Template = Template {
    id: TemplateId::Proton,
    group: Group::Mail,
    title: Cow::Borrowed("a Proton Mail account"),
    table: Table::Account(AccountKind::Proton),
    steps: Cow::Borrowed(&[
        StepShape::Terminal {
            run: Run::Tool("protonmail-bridge --cli"),
            why: "`login`, then `info` for the Bridge password",
        },
        StepShape::Terminal {
            run: Run::Secret("PROTON_BRIDGE_PASSWORD"),
            // A mail transport's secret is set at a terminal, never from a card.
            why: "that password, typed at the prompt",
        },
        StepShape::Terminal {
            run: Run::Shell("$EDITOR mbsyncrc"),
            why: "a `proton` group pulling Inbox",
        },
    ]),
    check: Check::MailSynced,
};

const MODEL: Template = Template {
    id: TemplateId::Model,
    group: Group::Models,
    title: Cow::Borrowed("the model"),
    table: Table::Model,
    steps: Cow::Borrowed(&[StepShape::SignIn]),
    check: Check::Answered,
};

const NTFY: Template = Template {
    id: TemplateId::Ntfy,
    group: Group::Notifications,
    title: Cow::Borrowed("notifications through ntfy"),
    table: Table::Channel(Channel::Ntfy),
    steps: Cow::Borrowed(&[StepShape::Secret {
        name: SecretName::Fixed("NTFY_TOPIC"),
        help: Words {
            label: Cow::Borrowed("your notifications topic"),
            text: Cow::Borrowed(
                "Choose a topic name only you know, and subscribe to it in the ntfy app.",
            ),
            page: Page::At("https://docs.ntfy.sh/subscribe/phone/"),
        },
    }]),
    check: Check::Delivered,
};

const FCM: Template = Template {
    id: TemplateId::Fcm,
    group: Group::Notifications,
    title: Cow::Borrowed("notifications through Firebase"),
    table: Table::Channel(Channel::Fcm),
    steps: Cow::Borrowed(&[StepShape::Secret {
        name: SecretName::Fixed("FCM_SERVICE_ACCOUNT_B64"),
        help: Words {
            label: Cow::Borrowed("the Firebase service account"),
            text: Cow::Borrowed(
                "In the Firebase console, project settings, Service accounts: generate a \
                       private key, and paste the file base64-encoded.",
            ),
            page: Page::At("https://console.firebase.google.com/"),
        },
    }]),
    check: Check::Delivered,
};

/// Every catalog template, in [`TemplateId::CATALOG`]'s order, which Settings offers within a
/// group.
pub const CATALOG: [Template; 9] = [
    GIT_REMOTE, DRIVE_CLI, GOOGLE, GMAIL, MS_IMAP, PROTON, MODEL, NTFY, FCM,
];

/// The template `id` names: the catalog's, or the one a bundle `release` ships declares.
///
/// # Errors
/// [`Refused::Template`] for a bundle the release ships with no setup, or not at all.
pub fn template(release: &Release, id: &TemplateId) -> Result<Template, Refused> {
    match id {
        TemplateId::Bundle(name) => bundles(release)
            .find(|template| template.id == *id)
            .ok_or_else(|| Refused::Template(name.to_string())),
        TemplateId::GitRemote
        | TemplateId::DriveCli
        | TemplateId::Gmail
        | TemplateId::Google
        | TemplateId::MsImap
        | TemplateId::Proton
        | TemplateId::Model
        | TemplateId::Ntfy
        | TemplateId::Fcm => Ok(of(id)),
    }
}

/// The template of each bundle `release` ships with a setup, except one whose name a catalog
/// template spells, which the catalog's keeps.
fn bundles(release: &Release) -> impl Iterator<Item = Template> + '_ {
    release
        .setups()
        .filter(|(name, _)| {
            TemplateId::CATALOG
                .iter()
                .all(|id| id.as_str() != name.as_str())
        })
        .map(|(name, setup)| Template::of_setup(name, setup))
}

/// The templates a person may add, by group: every catalog template whose table the box writes,
/// except a channel `held` already names, then every one `release` ships.
#[must_use]
pub fn offered(release: &Release, held: &[Channel]) -> Vec<Template> {
    let catalog = CATALOG
        .iter()
        .filter(|template| match template.table {
            Table::Link(_) | Table::Account(_) | Table::Plugin(..) | Table::Folder => true,
            Table::Channel(channel) => !held.contains(&channel),
            Table::Always | Table::Model => false,
        })
        .cloned();
    let all: Vec<Template> = catalog.chain(bundles(release)).collect();
    Group::ALL
        .into_iter()
        .flat_map(|group| {
            all.iter()
                .filter(move |template| template.group == group)
                .cloned()
        })
        .collect()
}

/// The catalog template `id` names; a bundle's is [`Template::unshipped`], its setup not in hand.
pub(super) fn of(id: &TemplateId) -> Template {
    match id {
        TemplateId::GitRemote => GIT_REMOTE,
        TemplateId::DriveCli => DRIVE_CLI,
        TemplateId::Gmail => GMAIL,
        TemplateId::Google => GOOGLE,
        TemplateId::MsImap => MS_IMAP,
        TemplateId::Proton => PROTON,
        TemplateId::Model => MODEL,
        TemplateId::Ntfy => NTFY,
        TemplateId::Fcm => FCM,
        TemplateId::Bundle(name) => Template::unshipped(name),
    }
}

/// The words of the secret `name`: a catalog template's fixed name, or a link of a bundle
/// `release` ships.
#[must_use]
pub(crate) fn secret_words(name: &str, release: &Release) -> Option<Words> {
    CATALOG
        .into_iter()
        .chain(bundles(release))
        .find_map(|template| {
            let link = match &template.table {
                Table::Link(fragment) => name
                    .strip_prefix(&fragment.plugin.credential_prefix())
                    .is_some_and(|label| !label.is_empty()),
                Table::Always
                | Table::Model
                | Table::Account(_)
                | Table::Plugin(..)
                | Table::Folder
                | Table::Channel(_) => false,
            };
            template.steps.iter().find_map(|step| match step {
                StepShape::Secret {
                    name: SecretName::Fixed(fixed),
                    help,
                } => (*fixed == name).then(|| help.clone()),
                StepShape::Secret {
                    name: SecretName::Link,
                    help,
                } => link.then(|| help.clone()),
                StepShape::Consent(_)
                | StepShape::GoogleClient
                | StepShape::AuthCode
                | StepShape::SignIn
                | StepShape::Terminal { .. } => None,
            })
        })
}

/// What the owner calls the plugin `plugin`, such as "the calendar", by the group its bundle's
/// setup puts it in.
#[must_use]
pub fn plugin_called(plugin: &str, release: &Release) -> String {
    bundles(release)
        .find(|template| {
            matches!(&template.table, Table::Link(fragment) if fragment.plugin.as_str() == plugin)
        })
        .map_or_else(
            || format!("the {plugin} plugin"),
            |template| grouped(template.group, plugin),
        )
}

/// What the owner calls the plugin `plugin` of a template in `group`.
pub(super) fn grouped(group: Group, plugin: &str) -> String {
    match group {
        Group::Calendar => "the calendar".to_owned(),
        Group::Storage
        | Group::Mail
        | Group::Drive
        | Group::Models
        | Group::Notifications
        | Group::Coding
        | Group::Plugins
        | Group::Box => format!("the {plugin} plugin"),
    }
}
