//! The box's interpreters, opened once from the instance; each effect's is built here alone.

use crate::commands::mail;
use crate::declared_health::DeclaredHealth;
use crate::instance::InstanceEdits;
use std::collections::BTreeSet;
use std::sync::Arc;
use suzatary_io_access::repository::Checkout;
use suzatary_io_chains::calendar::Clocked;
use suzatary_io_chains::watches::Watches;
use suzatary_io_local::clock::SystemClock;
use suzatary_io_local::manuals::Handbook;
use suzatary_io_local::pdftotext::Pdftotext;
use suzatary_io_mail::corpus::Operator;
use suzatary_io_mail::mailbox::Notmuch;
use suzatary_io_sources::briefings::BriefingFiles;
use suzatary_io_typeset::render::Typst;
use suzatary_io_typeset::typeset::Closed;

use prodrome_data::event::Actor;
use suzatary_base::chains::ChainPolicy;
use suzatary_conversations::secretary::model::Model;
use suzatary_digest::secretary::compacting::Compacting;
use suzatary_digest::secretary::digest_event::DigestEvent;
use suzatary_digest::secretary::digest_line::Line;
use suzatary_digest::secretary::digests::{Digests, ReadDigests};
use suzatary_digest::secretary::memories::{Memories, ReadMemories};
use suzatary_digest::secretary::recollection::Recollection;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_io_chains::conversations::ConversationStores;
use suzatary_io_chains::objects::Objects;
use suzatary_io_local::texts::Texts;
use suzatary_io_typeset::unrendered::Unrendered;
use suzatary_memory::secretary::memory::Fact;
use suzatary_memory::secretary::memory_event::MemoryEvent;
use suzatary_memory::secretary::render_cache::RenderCache;
use suzatary_record::record::ChainEvent;
use suzatary_secretary::agent::Agent;
use suzatary_secretary::secretary::Secretary;
use suzatary_signatures::signatures::Signers;
use suzatary_store::store::{Only, Reads, Signing};
use suzatary_todo::decisions::{DecisionEvent, Decisions};

use crate::instance::{ChainDir, Instance};
use crate::interpreters::{Declared, DriveAccess, Junk, WebAccess};

/// What every record reads through, the triage agent's included: its six effects beside a chain.
pub struct Grounds {
    pub(crate) corpus: Operator,
    pub(crate) repository: Checkout,
    pub(crate) manuals: Handbook,
    pub(crate) mail: Notmuch,
    pub(crate) render: Typst,
    pub(crate) clock: SystemClock,
}

impl Grounds {
    #[must_use]
    pub fn of(instance: &Instance) -> Self {
        let ledger = mail::ledger(instance);
        let code = instance.code().to_path_buf();
        Self {
            corpus: mail::operator_by(instance, ledger.clone()),
            repository: Checkout::new(instance.data().to_path_buf()),
            manuals: Handbook::new(code, instance.persona.clone()),
            mail: mail::notmuch_by(instance, ledger),
            render: Typst::new(instance.paths.markup_cache.clone(), Closed::this_binary()),
            clock: SystemClock,
        }
    }

    #[must_use]
    pub fn agent<'a>(
        &'a self,
        chain: &'a dyn Reads<ChainEvent>,
        memory: Recollection<'a>,
    ) -> Agent<'a> {
        Agent {
            chain,
            corpus: &self.corpus,
            mail: &self.mail,
            repository: &self.repository,
            manuals: &self.manuals,
            render: &self.render,
            clock: &self.clock,
            memory,
        }
    }
}

/// The secretary's memory and every store it reads: what the secretary's record writes and the
/// triage agent's reads through a [`Recollection`].
pub struct Remembering {
    pub(crate) conversations: ConversationStores,
    pub(crate) memory: Objects<MemoryEvent>,
    pub(crate) memory_texts: Texts<Fact>,
    pub(crate) digests: Objects<DigestEvent>,
    pub(crate) digest_texts: Texts<Line>,
    /// Whose retraction or erasure the digest believes.
    pub(crate) owners: BTreeSet<Actor>,
    pub(crate) compacting: Compacting,
    // One store for every chain: a proposal is the box's question, not a chain's.
    pub(crate) inbox: Objects<InboxEvent>,
}

impl Remembering {
    /// The memory's stores; `renders` is the answers' cache an erasure empties.
    #[must_use]
    pub fn of(instance: &Instance, renders: Arc<dyn RenderCache + Send + Sync>) -> Self {
        Self {
            conversations: instance.secretary.conversation_stores(
                instance.data(),
                renders,
                crate::interpreters::uploads(instance),
            ),
            memory: instance.memory_store(),
            memory_texts: Texts::open(instance.secretary.memory_texts()),
            digests: instance.digest_store(),
            digest_texts: Texts::open(instance.secretary.digest_texts()),
            owners: instance.deployment.writers(),
            compacting: instance.secretary.compacting(),
            inbox: instance.inbox_store(),
        }
    }

    /// The memory's stores without the answers' cache, which sweeps its directory when opened.
    #[must_use]
    pub fn reader(instance: &Instance) -> Self {
        Self::of(instance, Arc::new(Unrendered))
    }

    /// The memory and the digest, as one record reads and erases them.
    #[must_use]
    pub fn memories(&self) -> Memories<'_> {
        Memories {
            history: &self.memory,
            texts: &self.memory_texts,
            cards: &self.inbox,
            entropy: &suzatary_io_local::texts::SystemEntropy,
            digests: Digests {
                history: &self.digests,
                texts: &self.digest_texts,
                lines: self.conversations.conversations(),
                owners: &self.owners,
                compacting: &self.compacting,
            },
        }
    }
}

/// The secretary's memory as the triage agent's process opens it: memory and digest inside
/// [`Only`], so no write handle exists in the process, while the conversations and the inbox
/// stay writable for the agent's cards.
pub(crate) struct Recalling {
    pub(crate) conversations: ConversationStores,
    memory: Only<Objects<MemoryEvent>>,
    memory_texts: Only<Texts<Fact>>,
    digests: Only<Objects<DigestEvent>>,
    digest_texts: Only<Texts<Line>>,
    owners: BTreeSet<Actor>,
    compacting: Compacting,
    pub(crate) inbox: Objects<InboxEvent>,
}

impl Recalling {
    #[must_use]
    pub fn of(instance: &Instance) -> Self {
        Remembering::reader(instance).into()
    }

    /// The memory, read within `budget` bytes.
    #[must_use]
    pub fn memory(&self, budget: usize) -> Recollection<'_> {
        Recollection::of(
            ReadMemories {
                history: &self.memory,
                texts: &self.memory_texts,
                digests: ReadDigests {
                    history: &self.digests,
                    texts: &self.digest_texts,
                    lines: self.conversations.conversations().reads(),
                    owners: &self.owners,
                    compacting: &self.compacting,
                },
            },
            budget,
        )
    }
}

impl From<Remembering> for Recalling {
    fn from(opened: Remembering) -> Self {
        Self {
            conversations: opened.conversations,
            memory: Only::new(opened.memory),
            memory_texts: Only::new(opened.memory_texts),
            digests: Only::new(opened.digests),
            digest_texts: Only::new(opened.digest_texts),
            owners: opened.owners,
            compacting: opened.compacting,
            inbox: opened.inbox,
        }
    }
}

/// [`Grounds`] and every store and effect a secretary's record adds, one for all chains: a
/// second chain is a second [`Stores`], never a second inbox, cache or mail handle.
pub struct Opened {
    pub(crate) grounds: Grounds,
    /// The answers' cache of typst blocks, opened once: the pages draw through the same cache
    /// an erasure empties.
    pub(crate) answers: Arc<Typst>,
    pub(crate) remembering: Remembering,
    pub(crate) decisions: Objects<DecisionEvent>,
    /// The topics, box-local and never pushed.
    pub(crate) topics: suzatary_io_chains::topics::Topics,
    pub(crate) briefings: BriefingFiles,
    pub(crate) weather: suzatary_io_chains::weather::Stored,
    pub(crate) calendar: Clocked,
    pub(crate) secrets: Declared,
    pub(crate) web: WebAccess,
    pub(crate) drive: DriveAccess,
    pub(crate) junk: Junk,
    pub(crate) sync: crate::interpreters::MailSyncs,
    pub(crate) health: DeclaredHealth,
    pub(crate) older: crate::interpreters::Older,
    pub(crate) uploads: suzatary_io_local::attachments::AttachmentStore,
    pub(crate) upload_index: suzatary_io_local::upload_index::UploadIndexFiles,
    pub(crate) kept: suzatary_io_local::blobs::Blobs,
    pub(crate) pdf: Pdftotext,
    pub(crate) print: Closed,
    pub(crate) tapped: suzatary_io_local::docs::Docs<
        suzatary_held::held_value::HeldFile,
        suzatary_held::secretary::attached::Attached,
    >,
    pub(crate) configuration: InstanceEdits,
    pub(crate) watches: Watches,
    pub(crate) repos: Arc<suzatary_io_sources::repos::Mirrors>,
}

impl Opened {
    /// Every interpreter the instance file chooses, the secret store's audit saying `asking`.
    #[must_use]
    pub fn of<'a>(
        instance: &Instance,
        asking: &'static str,
        chains: impl Iterator<Item = &'a Stores>,
        sync: crate::interpreters::MailSyncs,
    ) -> Self {
        use crate::interpreters as chosen;
        let answers = Arc::new(instance.answers());
        Self {
            grounds: Grounds::of(instance),
            remembering: Remembering::of(instance, Arc::clone(&answers) as _),
            answers,
            decisions: Objects::open(instance.decisions()),
            topics: instance.secretary.topics.open(),
            briefings: BriefingFiles::new(instance.serving.briefings.clone()),
            weather: instance.weather(),
            calendar: Clocked::new(instance.plugins.stores(), instance.persona.zone),
            secrets: Declared {
                secrets: instance.secrets(),
                configuration: InstanceEdits::of(instance),
                effects: crate::commands::plugin::effects(instance),
                asking,
            },
            web: WebAccess::of(instance),
            drive: DriveAccess::of(instance),
            junk: chosen::junk(instance),
            sync,
            health: DeclaredHealth::of(instance, InstanceEdits::of(instance), chains),
            older: chosen::older(instance),
            uploads: chosen::upload_store(instance),
            upload_index: chosen::upload_index(instance),
            kept: chosen::file_store(instance),
            pdf: Pdftotext::new(instance.code()),
            print: Closed::this_binary(),
            tapped: suzatary_io_local::tapped::beside(&chosen::file_store(instance)),
            configuration: InstanceEdits::of(instance),
            watches: Watches::open(instance.local.watches()),
            repos: chosen::mirrors(instance),
        }
    }

    #[must_use]
    pub fn memories(&self) -> Memories<'_> {
        self.remembering.memories()
    }

    #[must_use]
    pub fn decisions(&self) -> Decisions<'_> {
        Decisions {
            store: &self.decisions,
        }
    }

    /// The secretary's record over one chain's `stores`, answered by `model`.
    #[must_use]
    pub fn secretary<'a>(&'a self, stores: &'a Stores, model: &'a dyn Model) -> Secretary<'a> {
        let grounds = &self.grounds;
        Secretary {
            chain: &*stores.chain,
            corpus: &grounds.corpus,
            mail: &grounds.mail,
            repository: &grounds.repository,
            manuals: &grounds.manuals,
            render: &grounds.render,
            clock: &grounds.clock,
            model,
            journal: &suzatary_base::call_log::Tracing,
            conversations: self.remembering.conversations.conversations(),
            inbox: &self.remembering.inbox,
            memories: self.memories(),
            decisions: self.decisions(),
            topics: self.topics.stores(),
            briefings: &self.briefings,
            weather: &self.weather,
            calendar: &self.calendar,
            secrets: &self.secrets,
            web: &self.web,
            repositories: self.repos.as_ref(),
            drive: &self.drive,
            junk: &self.junk,
            sync: &self.sync,
            health: &self.health,
            older: &self.older,
            uploads: &self.uploads,
            upload_index: &self.upload_index,
            kept: &self.kept,
            pdf: &self.pdf,
            print: &self.print,
            tapped: &self.tapped,
            configuration: &self.configuration,
            watches: &self.watches,
        }
    }
}

pub struct Stores {
    pub policy: ChainPolicy,
    /// Every append the box makes is signed.
    pub(crate) chain: Arc<Signing<Objects<ChainEvent>>>,
}

impl Stores {
    /// One chain's stores under its own trust rule, written as its owner.
    #[must_use]
    pub fn of(chain: &ChainDir, signers: &Signers) -> Self {
        Self {
            policy: chain.policy.clone(),
            chain: Arc::new(Instance::writer_of(
                chain,
                signers,
                &chain.owner,
                crate::commands::door::Opened::ByTheBox,
            )),
        }
    }
}
