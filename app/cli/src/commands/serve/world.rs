//! The interpreters `suzatary serve` holds, and the one place they become records.

use suzatary_io_chains::devices::Devices;
use suzatary_io_sources::notify::Configured;
use suzatary_server::server::Server;

use crate::instance::Instance;
use crate::interpreters::{Brain, MailSyncs, Peers};
use crate::wiring::{Opened, Stores};
use suzatary_signatures::signatures::Signers;

/// [`Opened`] plus what only a server holds (peers, push, devices), and one [`Stores`] per
/// chain.
pub struct World {
    opened: Opened,
    peers: Peers,
    push: Configured<Devices>,
    devices: Devices,
    brain: Brain,
    /// Each chain's stores, in the instance file's order.
    pub chains: Vec<Stores>,
    /// What the box signs with; missing keys leave every write refusing and every read as it was.
    pub signers: Signers,
}

impl World {
    #[must_use]
    pub fn assemble(
        instance: &Instance,
        signers: Signers,
        peers: Peers,
        brain: Brain,
        sync: MailSyncs,
    ) -> Self {
        let devices = Devices::open(instance.paths.devices.clone());
        let chains: Vec<Stores> = instance
            .chains
            .iter()
            .map(|chain| Stores::of(chain, &signers))
            .collect();
        Self {
            opened: Opened::of(
                instance,
                "the settings page: checking whether a declared secret resolves",
                chains.iter(),
                sync,
            ),
            peers,
            push: crate::commands::notify::push(instance, "the web app's watcher", devices.clone()),
            devices,
            brain,
            chains,
            signers,
        }
    }

    /// Every store a tab writes begun (the topic stores, the lines and the Inbox), so a tab's first write
    /// has a prodrome to rest on: a tab may not begin one.
    pub fn begin_written(&self) -> Result<(), suzatary_store::store::StoreError> {
        self.opened.topics.begin()?;
        self.opened.remembering.inbox.begin()?;
        self.opened.remembering.conversations.lines.begin()
    }

    #[must_use]
    pub fn acting_stores(&'static self) -> crate::commands::secretary::ActingStores {
        crate::commands::secretary::ActingStores {
            conversations: &self.opened.remembering.conversations,
            inbox: &self.opened.remembering.inbox,
        }
    }

    #[must_use]
    pub fn server<'a>(&'a self, stores: &'a Stores) -> Server<'a> {
        Server {
            secretary: self.opened.secretary(stores, &self.brain),
            whois: &self.peers,
            notify: &self.push,
            answers: &*self.opened.answers,
            devices: &self.devices,
            models: &self.brain,
        }
    }
}
