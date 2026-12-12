//! The host: one engine and one linker, and the check a component passes to be loaded.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use prodrome_declared::{Declaration, Refusal};
use suzatary_health::health::plugin::Said;
use suzatary_services::plugin::{Allowed, Reaches, Reads};
use wasmtime::component::{Component, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store, Trap};
use wasmtime_wasi::p2::pipe::MemoryOutputPipe;
use wasmtime_wasi::{HostWallClock, WasiCtxBuilder};

use crate::budget::{Limits, TICK};
use crate::call::{
    Call, Mail, mailbox_v0_5, mailbox_v0_6, mailbox_v0_7, mailbox_v0_8, sink_v0_7, sink_v0_8, v0_4,
    v0_5, v0_6, v0_7, v0_8,
};
use crate::contract::{self, Built, Contract};
use crate::mail_source::Pre as MailPre;
use crate::sink::Pre as SinkPre;
use crate::{Budget, Effects, Hosted, MailSource, Run, RunError, Sink, Synced, Wall};
use suzatary_services::plugin::World;

/// The most bytes of standard error a call may write; past it the write traps the plugin.
const MAX_STDERR: usize = 64 * 1024;

/// The most standard-error lines kept per call.
const MAX_LINES: usize = 100;

/// One wasmtime engine, shared by every plugin, and the linker that holds its imports.
///
/// The engine counts epochs on a thread of its own, one tick every 10 ms; a call's deadline is a
/// number of ticks, so a plugin in a loop is interrupted without the host waiting on it. The
/// thread ends with the last value holding the engine.
pub struct Host {
    engine: Engine,
    /// What a `source` imports, of every contract version.
    sources: Linker<Call>,
    /// What a `mailbox` imports, of every version that has one: a session of the host's own beside `fetch`, so
    /// no `source` can import one.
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
    #[error("built against the plugin contract {built}, and this host links {}", hosts.join(", "))]
    Contract {
        /// The version the component's names carry.
        built: String,
        /// The versions this host links.
        hosts: &'static [&'static str],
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
    allowed: Arc<Allowed>,
    schema: Declaration,
    pre: Pre,
    budget: Budget,
}

/// The component prepared at the contract version it was built against.
enum Pre {
    V0_4(v0_4::SourcePre<Call>),
    V0_5(v0_5::SourcePre<Call>),
    V0_6(v0_6::SourcePre<Call>),
    V0_7(v0_7::SourcePre<Call>),
    V0_8(v0_8::SourcePre<Call>),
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
        let (compiled, contract) = self.compile(component)?;
        self.prepare_source(&compiled, contract, allowed, schema)
    }

    fn prepare_source(
        &self,
        compiled: &Component,
        contract: Contract,
        allowed: Allowed,
        schema: &str,
    ) -> Result<Source, LoadError> {
        reaches_only_its_owner(&allowed, "source")?;
        let prepared = self
            .sources
            .instantiate_pre(compiled)
            .map_err(|e| LoadError::NotASource(format!("{e:#}")))?;
        let pre = match contract {
            Contract::V0_4 => v0_4::SourcePre::new(prepared).map(Pre::V0_4),
            Contract::V0_5 => v0_5::SourcePre::new(prepared).map(Pre::V0_5),
            Contract::V0_6 => v0_6::SourcePre::new(prepared).map(Pre::V0_6),
            Contract::V0_7 => v0_7::SourcePre::new(prepared).map(Pre::V0_7),
            Contract::V0_8 => v0_8::SourcePre::new(prepared).map(Pre::V0_8),
        }
        .map_err(|e| LoadError::NotASource(format!("{e:#}")))?;
        let schema = Declaration::admit(schema)?;
        Ok(Source {
            allowed: Arc::new(allowed),
            schema,
            pre,
            budget: self.budget,
        })
    }

    /// Compile `component`, prepare it as a `mailbox`, which every contract from 0.5 has.
    pub fn load_mailbox(
        &self,
        allowed: Allowed,
        component: &[u8],
    ) -> Result<MailSource, LoadError> {
        let (compiled, contract) = self.compile(component)?;
        self.prepare_mailbox(&compiled, contract, allowed)
    }

    /// Compile `component` once and prepare it in the world it exports: a `sync` is a `source`,
    /// a `pull` a `mailbox` and a `render` a `sink`. `schema` is admitted for a source and read
    /// by no mailbox or sink.
    pub fn load_hosted(
        &self,
        allowed: Allowed,
        component: &[u8],
        schema: &str,
    ) -> Result<Hosted, LoadError> {
        let (compiled, contract) = self.compile(component)?;
        let names = contract::names(&self.engine, &compiled);
        match contract::world(names.iter().map(String::as_str)) {
            Some(World::Source) => self
                .prepare_source(&compiled, contract, allowed, schema)
                .map(Hosted::Source),
            Some(World::Mailbox) => self
                .prepare_mailbox(&compiled, contract, allowed)
                .map(Hosted::Mailbox),
            Some(World::Sink) => self
                .prepare_sink(&compiled, contract, allowed)
                .map(Hosted::Sink),
            None => Err(LoadError::NotASource(
                "it exports none of `sync`, `pull` and `render`".to_owned(),
            )),
        }
    }

    fn prepare_mailbox(
        &self,
        compiled: &Component,
        contract: Contract,
        allowed: Allowed,
    ) -> Result<MailSource, LoadError> {
        reaches_only_its_owner(&allowed, "mailbox")?;
        let unprepared = |e: wasmtime::Error| LoadError::NotASource(format!("{e:#}"));
        let prepared = self
            .mailboxes
            .instantiate_pre(compiled)
            .map_err(unprepared)?;
        let pre = match contract {
            Contract::V0_4 => {
                return Err(LoadError::NotASource(format!(
                    "contract {contract} has no mailbox world"
                )));
            }
            Contract::V0_5 => mailbox_v0_5::MailboxPre::new(prepared).map(MailPre::V0_5),
            Contract::V0_6 => mailbox_v0_6::MailboxPre::new(prepared).map(MailPre::V0_6),
            Contract::V0_7 => mailbox_v0_7::MailboxPre::new(prepared).map(MailPre::V0_7),
            Contract::V0_8 => mailbox_v0_8::MailboxPre::new(prepared).map(MailPre::V0_8),
        }
        .map_err(unprepared)?;
        Ok(MailSource::new(Arc::new(allowed), pre, self.budget))
    }

    fn prepare_sink(
        &self,
        compiled: &Component,
        contract: Contract,
        allowed: Allowed,
    ) -> Result<Sink, LoadError> {
        let unprepared = |e: wasmtime::Error| LoadError::NotASource(format!("{e:#}"));
        let prepared = self.sinks.instantiate_pre(compiled).map_err(unprepared)?;
        match contract {
            Contract::V0_4 | Contract::V0_5 | Contract::V0_6 => Err(LoadError::NotASource(
                format!("contract {contract} has no sink world"),
            )),
            Contract::V0_7 => sink_v0_7::SinkPre::new(prepared)
                .map(|pre| Sink::new(allowed, SinkPre::V0_7(pre), self.budget))
                .map_err(unprepared),
            Contract::V0_8 => sink_v0_8::SinkPre::new(prepared)
                .map(|pre| Sink::new(allowed, SinkPre::V0_8(pre), self.budget))
                .map_err(unprepared),
        }
    }

    fn compile(&self, component: &[u8]) -> Result<(Component, Contract), LoadError> {
        let compiled = Component::from_binary(&self.engine, component)
            .map_err(|e| LoadError::NotAComponent(e.to_string()))?;
        let names = contract::names(&self.engine, &compiled);
        match contract::built(names.iter().map(String::as_str)) {
            Built::At(contract) => Ok((compiled, contract)),
            Built::Refused(built) => Err(LoadError::Contract {
                built,
                hosts: contract::HOSTED,
            }),
            Built::Unnamed => Err(LoadError::NotASource(
                "it names nothing of the plugin contract".to_owned(),
            )),
        }
    }
}

/// A source and a mailbox reach no one but their owner, so a manifest that says otherwise is for
/// a plugin of another world.
fn reaches_only_its_owner(allowed: &Allowed, world: &'static str) -> Result<(), LoadError> {
    match allowed.reaches() {
        Reaches::Owner => Ok(()),
        Reaches::Others => Err(LoadError::Reaches { world }),
    }
}

/// A fixed wall clock, for a run replayed at one instant.
struct Stopped(Duration);

impl HostWallClock for Stopped {
    fn resolution(&self) -> Duration {
        Duration::from_nanos(1)
    }

    fn now(&self) -> Duration {
        self.0
    }
}

/// Instantiate `pre` in `store`, call its `sync` and read what it answers. Each version's
/// bindings are their own types, so the one call is written once and expanded for each.
macro_rules! synced {
    ($pre:expr, $store:expr, $cursor:expr, $lent:expr $(, $table:expr)?) => {{
        let instance = $pre
            .instantiate(&mut *$store)
            .map_err(|e| stopped($store, &e, RunError::Instantiate))?;
        instance
            .suzatary_plugin_sync()
            .call_sync(&mut *$store, $cursor, &$lent $(, $table)?)
            .map_err(|e| stopped($store, &e, RunError::Trapped))?
            .map(|synced| Synced {
                items: synced.items,
                cursor: synced.cursor,
            })
    }};
}
impl Source {
    /// What the plugin is allowed.
    #[must_use]
    pub fn allowed(&self) -> &Allowed {
        &self.allowed
    }

    /// Its declared schema, admitted: what every item it emits must parse into.
    #[must_use]
    pub fn schema(&self) -> &Declaration {
        &self.schema
    }

    /// The version of the contract it is linked at.
    #[must_use]
    pub fn contract(&self) -> &'static str {
        match self.pre {
            Pre::V0_4(_) => Contract::V0_4,
            Pre::V0_5(_) => Contract::V0_5,
            Pre::V0_6(_) => Contract::V0_6,
            Pre::V0_7(_) => Contract::V0_7,
            Pre::V0_8(_) => Contract::V0_8,
        }
        .version()
    }

    /// Read the outside world from `cursor`, lending the plugin the names of the credentials its
    /// plugin declares, in a fresh store under the host's [`Budget`].
    #[must_use]
    pub fn sync(&self, effects: &Effects, cursor: Option<&[u8]>) -> Run {
        let mut call = Fresh::new(
            self.engine(),
            &self.allowed,
            effects,
            self.budget,
            Mail::Closed,
        );
        let result = self.call(&mut call.store, cursor);
        call.end(result).0
    }

    fn engine(&self) -> &Engine {
        match &self.pre {
            Pre::V0_4(pre) => pre.engine(),
            Pre::V0_5(pre) => pre.engine(),
            Pre::V0_6(pre) => pre.engine(),
            Pre::V0_7(pre) => pre.engine(),
            Pre::V0_8(pre) => pre.engine(),
        }
    }

    fn call(&self, store: &mut Store<Call>, cursor: Option<&[u8]>) -> Result<Synced, RunError> {
        let lent = lent(&self.allowed);
        let answer = match &self.pre {
            Pre::V0_4(pre) => synced!(pre, store, cursor, lent),
            Pre::V0_5(pre) => synced!(pre, store, cursor, lent),
            Pre::V0_6(pre) => synced!(pre, store, cursor, lent),
            Pre::V0_7(pre) => synced!(pre, store, cursor, lent),
            Pre::V0_8(pre) => synced!(pre, store, cursor, lent, self.allowed.name().as_str()),
        };
        in_time(store)?;
        answer.map_err(|said| RunError::Plugin(Said::clip(said)))
    }
}

/// The names a call lends a plugin: its links, then the grants that read. A grant that only sends
/// is the host's, for a submission.
pub(crate) fn lent(allowed: &Allowed) -> Vec<String> {
    let links = allowed.credentials().map(ToString::to_string);
    let grants = allowed
        .grants()
        .filter(|grant| grant.purpose().admits::<Reads>())
        .map(|grant| grant.name().to_string());
    links.chain(grants).collect()
}

/// An answer after the deadline came from time past the budget, as a clock wait can end there and
/// return before the epoch next stops the plugin.
pub(crate) fn in_time(store: &Store<Call>) -> Result<(), RunError> {
    if Instant::now() >= store.data().deadline {
        return Err(RunError::Deadline);
    }
    Ok(())
}

/// Why a call into a component ended without an answer.
pub(crate) fn stopped(
    store: &Store<Call>,
    e: &wasmtime::Error,
    or: fn(Said) -> RunError,
) -> RunError {
    if store.data().limits.exceeded {
        RunError::Memory
    } else if e.downcast_ref::<Trap>() == Some(&Trap::Interrupt) {
        RunError::Deadline
    } else {
        or(Said::clip(format!("{e:#}")))
    }
}

/// One call's store, with its standard error held for the record.
pub(crate) struct Fresh {
    pub(crate) store: Store<Call>,
    stderr: MemoryOutputPipe,
}

impl Fresh {
    pub(crate) fn new(
        engine: &Engine,
        allowed: &Arc<Allowed>,
        effects: &Effects,
        budget: Budget,
        mail: Mail,
    ) -> Self {
        let stderr = MemoryOutputPipe::new(MAX_STDERR);
        let mut wasi = WasiCtxBuilder::new();
        wasi.stderr(stderr.clone());
        match effects.wall {
            Wall::System => &mut wasi,
            Wall::At(since_epoch) => wasi.wall_clock(Stopped(since_epoch)),
        };
        let wasi = wasi.build();
        let call = Call {
            allowed: Arc::clone(allowed),
            effects: effects.clone(),
            wasi,
            table: ResourceTable::new(),
            started: Instant::now(),
            deadline: Instant::now() + budget.time,
            limits: Limits::new(budget),
            fetches: Vec::new(),
            bearers: BTreeMap::new(),
            mail,
        };
        let mut store = Store::new(engine, call);
        store.limiter(|call| &mut call.limits);
        store.set_epoch_deadline(budget.ticks());
        store.epoch_deadline_trap();
        Self { store, stderr }
    }

    /// The call as the host saw it, and the mail it held.
    pub(crate) fn end<T>(self, result: Result<T, RunError>) -> (Run<T>, Mail) {
        let said = String::from_utf8_lossy(&self.stderr.contents())
            .lines()
            .take(MAX_LINES)
            .map(Said::clip)
            .collect();
        let call = self.store.into_data();
        (
            Run {
                result,
                fetches: call.fetches,
                said,
            },
            call.mail,
        )
    }
}

#[cfg(test)]
mod tests {
    use suzatary_grant::Flow;
    use suzatary_health::health::plugin::Server;
    use suzatary_services::plugin::Places;

    use super::*;

    /// A table with a read grant and a send-only grant lends a pull the read grant alone.
    #[test]
    fn a_pull_is_lent_the_grants_that_read_and_not_the_one_that_sends() {
        let server = "imap.example.test:993";
        let grant = |allowed: Allowed, name: &str, purpose: &str| {
            let places = Places::Server(Server::parse(server).expect("a server"));
            allowed
                .with_grant(name, Flow::Password, &[purpose.to_owned()], &[], places)
                .expect("a grant")
        };
        let allowed = Allowed::new("mailbox", &[])
            .and_then(|allowed| allowed.with_server(server))
            .expect("a manifest");
        let allowed = grant(allowed, "PLUGIN_MAILBOX_IMAP", "read");
        let allowed = grant(allowed, "PLUGIN_MAILBOX_SMTP", "send");
        assert_eq!(lent(&allowed), ["PLUGIN_MAILBOX_IMAP"]);
    }
}
