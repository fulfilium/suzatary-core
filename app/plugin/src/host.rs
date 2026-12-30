//! The host: one engine and one linker, and the check a component passes to be loaded.

use std::thread;

use prodrome_declared::{Declaration, Refusal};
use suzatary_services::plugin::{Allowed, Reaches, World};
use wasmtime::component::{Component, InstancePre, Linker};
use wasmtime::{Config, Engine};

use crate::budget::TICK;
use crate::call::{Call, Mail, mailbox, sink, source};
use crate::contract::{self, Built};
use crate::loaded::{Loaded, lent};
use crate::{Budget, Effects, Hosted, MailSource, Run, Sink, Synced};

/// One wasmtime engine, shared by every plugin, and the linker that holds its imports.
///
/// The engine counts epochs on a thread of its own, one tick every 10 ms; a call's deadline is a
/// number of ticks, so a plugin in a loop is interrupted without the host waiting on it. The
/// thread ends with the last value holding the engine.
pub struct Host {
    engine: Engine,
    /// What a `source` imports.
    sources: Linker<Call>,
    /// What a `mailbox` imports: a session of the host's own beside `fetch`, so no `source` can
    /// import one.
    mailboxes: Linker<Call>,
    /// What a `sink` imports: WASI and nothing of ours.
    sinks: Linker<Call>,
    budget: Budget,
}

/// Why the host could not start: its engine, its epoch clock or its imports.
#[derive(Debug, thiserror::Error)]
#[error("the plugin host could not start: {0}")]
pub struct HostError(String);

/// Why a component was not loaded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LoadError {
    /// Not a WebAssembly component this engine compiles.
    #[error("not a component: {0}")]
    NotAComponent(String),
    /// Built against a version of the contract that this host does not link.
    #[error(
        "built against the plugin contract {built}, and this host links {}",
        contract::VERSION
    )]
    Contract {
        /// The version the component's names carry.
        built: String,
    },
    /// It imports what the host does not link, or does not export its world's function, so it
    /// never runs.
    #[error("not a plugin this host runs: {0}")]
    NotASource(String),
    /// Its manifest says it reaches others, and only a sink can: a source or a mailbox sends no
    /// request that carries anything of the owner's.
    #[error("its manifest says `reaches = \"others\"`, and a {world} reaches no one but its owner")]
    Reaches {
        /// The world the component exports.
        world: &'static str,
    },
    /// Its declared schema breaks a law of admission, which the refusal names.
    #[error("its schema is {0}")]
    Schema(#[from] Refusal),
}

/// A `source` component that passed [`Host::load`], ready to instantiate.
pub struct Source {
    loaded: Loaded<source::SourcePre<Call>>,
    schema: Declaration,
}

impl Host {
    /// Start the engine and link the imports, once; every call gets `budget`.
    pub fn new(budget: Budget) -> Result<Self, HostError> {
        let mut config = Config::new();
        config.epoch_interruption(true);
        let engine = Engine::new(&config).map_err(|e| HostError(e.to_string()))?;
        let weak = engine.weak();
        thread::Builder::new()
            .name("plugin-epoch".to_owned())
            .spawn(move || {
                while let Some(engine) = weak.upgrade() {
                    engine.increment_epoch();
                    drop(engine);
                    thread::sleep(TICK);
                }
            })
            .map_err(|e| HostError(e.to_string()))?;
        let link = |imports: fn(&mut Linker<Call>) -> wasmtime::Result<()>| {
            let mut linker = Linker::new(&engine);
            imports(&mut linker)
                .map(|()| linker)
                .map_err(|e| HostError(e.to_string()))
        };
        let sources = link(crate::call::sources)?;
        let mailboxes = link(crate::call::mailboxes)?;
        let sinks = link(crate::call::sinks)?;
        Ok(Self {
            engine,
            sources,
            mailboxes,
            sinks,
            budget,
        })
    }

    /// Compile `component`, prepare it as a `source`, then admit `schema`, the plugin's declared
    /// schema.
    ///
    /// A component built against a contract version this host does not link is refused by its
    /// version before linking. One that imports anything else the linker does not hold is refused
    /// next, before anything of it runs: the linker's imports are the plugin's whole authority,
    /// and its schema the whole shape of what it may write.
    pub fn load(
        &self,
        allowed: Allowed,
        component: &[u8],
        schema: &str,
    ) -> Result<Source, LoadError> {
        let compiled = self.compile(component)?;
        self.prepare_source(&compiled, allowed, schema)
    }

    fn prepare_source(
        &self,
        compiled: &Component,
        allowed: Allowed,
        schema: &str,
    ) -> Result<Source, LoadError> {
        reaches_only_its_owner(&allowed, "source")?;
        let loaded = self.prepared(&self.sources, compiled, allowed, source::SourcePre::new)?;
        let schema = Declaration::admit(schema)?;
        Ok(Source { loaded, schema })
    }

    /// Compile `component`, prepare it as a `mailbox`.
    pub fn load_mailbox(
        &self,
        allowed: Allowed,
        component: &[u8],
    ) -> Result<MailSource, LoadError> {
        let compiled = self.compile(component)?;
        self.prepare_mailbox(&compiled, allowed)
    }

    /// Compile `component` once and prepare it in the world it exports: a `sync` is a `source`,
    /// a `pull` a `mailbox` and a `render` a `sink`. `schema` is admitted for a source and read by
    /// no mailbox or sink.
    pub fn load_hosted(
        &self,
        allowed: Allowed,
        component: &[u8],
        schema: &str,
    ) -> Result<Hosted, LoadError> {
        let compiled = self.compile(component)?;
        let names = named(component)?;
        match contract::world(names) {
            Some(World::Source) => self
                .prepare_source(&compiled, allowed, schema)
                .map(Hosted::Source),
            Some(World::Mailbox) => self
                .prepare_mailbox(&compiled, allowed)
                .map(Hosted::Mailbox),
            Some(World::Sink) => self.prepare_sink(&compiled, allowed).map(Hosted::Sink),
            None => Err(LoadError::NotASource(
                "it exports none of `sync`, `pull` and `render`".to_owned(),
            )),
        }
    }

    fn prepare_mailbox(
        &self,
        compiled: &Component,
        allowed: Allowed,
    ) -> Result<MailSource, LoadError> {
        reaches_only_its_owner(&allowed, "mailbox")?;
        self.prepared(&self.mailboxes, compiled, allowed, mailbox::MailboxPre::new)
            .map(MailSource::new)
    }

    fn prepare_sink(&self, compiled: &Component, allowed: Allowed) -> Result<Sink, LoadError> {
        self.prepared(&self.sinks, compiled, allowed, sink::SinkPre::new)
            .map(Sink::new)
    }

    /// Link `compiled` to the imports of its world, and find there the function it exports.
    fn prepared<P>(
        &self,
        imports: &Linker<Call>,
        compiled: &Component,
        allowed: Allowed,
        exports: fn(InstancePre<Call>) -> wasmtime::Result<P>,
    ) -> Result<Loaded<P>, LoadError> {
        let pre = imports
            .instantiate_pre(compiled)
            .and_then(exports)
            .map_err(|e| LoadError::NotASource(format!("{e:#}")))?;
        Ok(Loaded::new(allowed, self.engine.clone(), pre, self.budget))
    }

    fn compile(&self, component: &[u8]) -> Result<Component, LoadError> {
        let compiled = Component::from_binary(&self.engine, component)
            .map_err(|e| LoadError::NotAComponent(e.to_string()))?;
        match contract::built(named(component)?) {
            Built::Current => Ok(compiled),
            Built::Refused(built) => Err(LoadError::Contract { built }),
            Built::Unnamed => Err(LoadError::NotASource(
                "it names nothing of the plugin contract".to_owned(),
            )),
        }
    }
}

fn named(component: &[u8]) -> Result<Vec<&str>, LoadError> {
    contract::names(component).map_err(|e| LoadError::NotAComponent(e.to_string()))
}

/// A source and a mailbox reach no one but their owner, so a manifest that says otherwise is for
/// a plugin of another world.
fn reaches_only_its_owner(allowed: &Allowed, world: &'static str) -> Result<(), LoadError> {
    match allowed.reaches() {
        Reaches::Owner => Ok(()),
        Reaches::Others => Err(LoadError::Reaches { world }),
    }
}

impl Source {
    /// What the plugin is allowed.
    #[must_use]
    pub fn allowed(&self) -> &Allowed {
        self.loaded.allowed()
    }

    /// Its declared schema, admitted: what every item it emits must parse into.
    #[must_use]
    pub fn schema(&self) -> &Declaration {
        &self.schema
    }

    /// Read the outside world from `cursor`, lending the plugin the names of the credentials its
    /// plugin declares, in a fresh store under the host's [`Budget`].
    #[must_use]
    pub fn sync(&self, effects: &Effects, cursor: Option<&[u8]>) -> Run {
        let allowed = self.allowed();
        let (run, _) = self.loaded.call(
            effects,
            Mail::Closed,
            |pre, store| pre.instantiate(store),
            |instance, store| {
                instance.suzatary_plugin_sync().call_sync(
                    store,
                    cursor,
                    &lent(allowed),
                    allowed.name().as_str(),
                )
            },
        );
        run.map(|synced| Synced {
            items: synced.items,
            cursor: synced.cursor,
        })
    }
}
