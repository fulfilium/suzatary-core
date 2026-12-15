//! The templates: the catalog's, which a deployment connects with no bundle, and those its
//! release's bundles declare.

use std::borrow::Cow;

use super::{Check, Group, Run, SecretName, StepShape, Table, Template, TemplateId};
use crate::settings::Words;
use suzatary_base::sender::Sender;
use suzatary_health::health::Refused;
use suzatary_services::plugin::{FCM, Manifest, Release};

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

const PROTON: Template = Template {
    id: TemplateId::Proton,
    group: Group::Mail,
    title: Cow::Borrowed("a Proton Mail account"),
    table: Table::Proton,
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

const FCM_SENDER: Template = Template {
    id: TemplateId::FcmSender,
    group: Group::Notifications,
    title: Cow::Borrowed("the Firebase sender the Android app registers with"),
    table: Table::Sender,
    steps: Cow::Borrowed(&[]),
    check: Check::Pushed,
};

/// Every catalog template, in [`TemplateId::CATALOG`]'s order, which Settings offers within a
/// group.
pub const CATALOG: [Template; 5] = [GIT_REMOTE, DRIVE_CLI, PROTON, MODEL, FCM_SENDER];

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
        | TemplateId::Proton
        | TemplateId::Model
        | TemplateId::FcmSender => Ok(of(id)),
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
/// then every one `release` ships. The Firebase sender is offered while `plugins` hold the sink
/// that wakes a phone through Firebase, since a sender without it wakes nobody, and until one is
/// declared, since a second is refused.
#[must_use]
pub fn offered(release: &Release, plugins: &[Manifest], sender: Option<&Sender>) -> Vec<Template> {
    let catalog = CATALOG
        .iter()
        .filter(|template| match template.table {
            Table::Link(_) | Table::Proton | Table::Plugin(..) | Table::Folder => true,
            Table::Sender => {
                sender.is_none() && plugins.iter().any(|plugin| plugin.name().as_str() == FCM)
            }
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
        TemplateId::Proton => PROTON,
        TemplateId::Model => MODEL,
        TemplateId::FcmSender => FCM_SENDER,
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
                | Table::Proton
                | Table::Plugin(..)
                | Table::Folder
                | Table::Sender => false,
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
                StepShape::Client { help, names } => {
                    names
                        .iter()
                        .zip(["id", "secret"])
                        .find_map(|(client, part)| {
                            (client.as_str() == name).then(|| help.of_client(part))
                        })
                }
                StepShape::Consent(_)
                | StepShape::Grant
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
