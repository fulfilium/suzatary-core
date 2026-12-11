//! `suzatary notify`: push one of the core's [`Push`]es to the phone, from a notice and the day
//! or conversation it names, never a title or a message.

use std::path::Path;
use std::sync::Arc;

use super::plugin::mailboxes::Deployed;
use anyhow::bail;
use suzatary_base::conversation_id::ConversationId;
use suzatary_cards::notify::{Notify as _, Push};
use suzatary_io_chains::devices::Devices;
use suzatary_io_sources::notify::{Channels, Configured, Sinks, Waiting};
use suzatary_plugin::Dir;
use suzatary_signatures::devices::Device;
use suzatary_store::store::Log;

use crate::instance::Instance;

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Print what would be sent and send nothing.
    #[arg(long, global = true)]
    dry_run: bool,
    #[command(subcommand)]
    notice: Notice,
}

/// The notices a person's units send, each one [`Push`].
#[derive(Debug, Clone, PartialEq, Eq, clap::Subcommand)]
pub enum Notice {
    /// The briefing saved for this day, as a deep link into it.
    Briefing {
        /// The day, `YYYY-MM-DD`.
        day: chrono::NaiveDate,
    },
    /// A secretary conversation's brief, as a deep link into it (the id `secretary brief`
    /// prints).
    Brief {
        /// The conversation.
        conversation: String,
    },
    /// The morning brief was due and was not written.
    NoBrief,
}

impl Notice {
    pub fn push(&self) -> anyhow::Result<Push> {
        Ok(match self {
            Notice::Briefing { day } => Push::Brief { day: *day },
            Notice::Brief { conversation } => Push::Answered {
                conversation: ConversationId::new(conversation.as_str())?,
                brief: true,
            },
            Notice::NoBrief => Push::NoBrief,
        })
    }
}

pub fn run(path: &Path, args: &Args) -> anyhow::Result<()> {
    let instance = &Instance::open(path)?;
    let push = args.notice.push()?;
    if args.dry_run {
        let printed = push.printed(&instance.deployment.app_url);
        println!(
            "{}",
            serde_json::json!({
                "title": printed.title,
                "message": printed.body,
                "click": printed.click,
                "tag": printed.tag,
            })
        );
        return Ok(());
    }
    let delivered = deliver(instance, &push)?;
    println!("{}", serde_json::json!({ "delivered": delivered }));
    Ok(())
}

/// Push `push` through the deployment's channels; returns how many devices it reached.
pub fn deliver(instance: &Instance, push: &Push) -> anyhow::Result<usize> {
    let devices = Devices::open(instance.paths.devices.clone());
    let known = suzatary_signatures::devices::everyone(&devices)
        .map_err(|error| anyhow::anyhow!("notify: reading the registered devices: {error}"))?
        .len();
    let delivered = self::push(instance, "suzatary notify", devices)
        .push(push)
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    if delivered.devices() == 0 {
        bail!(
            "notify: nothing delivered ({known} actor(s) with devices on file) — no device \
             registered, and no ntfy table with a topic"
        );
    }
    Ok(delivered.devices())
}

/// The push effect of `instance`, through the sinks its `[[plugins]]` tables name `ntfy` and `fcm`;
/// a store that does not answer yet is asked again at each push.
pub(crate) fn push<D: Log<String, Device> + Clone>(
    instance: &Instance,
    reason: &str,
    devices: D,
) -> Configured<D> {
    let sinks: Arc<dyn Sinks> = Arc::new(Deployed::of(instance));
    let ledger = Dir::new(instance.paths.sinks.clone());
    let app = &instance.deployment.app_url;
    match Channels::configured(
        reason,
        (Arc::clone(&sinks), ledger.clone()),
        app,
        devices.clone(),
    ) {
        Ok(channels) => Configured::Push(Box::new(channels)),
        Err(unanswered) => {
            tracing::warn!("push waits for the secret store, asked again at a push: {unanswered}");
            Configured::Waiting(Box::new(Waiting::new(
                reason,
                (sinks, ledger),
                app,
                devices,
            )))
        }
    }
}
