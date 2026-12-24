//! A component that passed the host's check, whatever its world, and one call of it.

use std::sync::Arc;
use std::time::{Duration, Instant};

use suzatary_health::health::plugin::Said;
use suzatary_services::plugin::{Allowed, Reads};
use wasmtime::component::ResourceTable;
use wasmtime::{Engine, Store, Trap};
use wasmtime_wasi::p2::pipe::MemoryOutputPipe;
use wasmtime_wasi::{HostWallClock, WasiCtxBuilder};

use crate::budget::Limits;
use crate::call::{Call, Mail};
use crate::signing::Signing;
use crate::{Budget, Effects, Run, RunError, Wall};

/// The most bytes of standard error a call may write; past it the write traps the plugin.
const MAX_STDERR: usize = 64 * 1024;

/// The most standard-error lines kept per call.
const MAX_LINES: usize = 100;

/// `P` is the component linked in its world, ready to instantiate.
pub(crate) struct Loaded<P> {
    allowed: Arc<Allowed>,
    engine: Engine,
    pre: P,
    budget: Budget,
}

impl<P> Loaded<P> {
    pub(crate) fn new(allowed: Allowed, engine: Engine, pre: P, budget: Budget) -> Self {
        Self {
            allowed: Arc::new(allowed),
            engine,
            pre,
            budget,
        }
    }

    pub(crate) fn allowed(&self) -> &Allowed {
        &self.allowed
    }

    pub(crate) fn budget(&self) -> Budget {
        self.budget
    }

    /// Instantiate the component in a fresh store under the [`Budget`] and ask its one function.
    /// The answer is the call as the host saw it, and the mail it held.
    pub(crate) fn call<I, A>(
        &self,
        effects: &Effects,
        mail: Mail,
        instantiate: impl FnOnce(&P, &mut Store<Call>) -> wasmtime::Result<I>,
        ask: impl FnOnce(&I, &mut Store<Call>) -> wasmtime::Result<Result<A, String>>,
    ) -> (Run<A>, Mail) {
        let stderr = MemoryOutputPipe::new(MAX_STDERR);
        let mut store = self.store(effects, mail, stderr.clone());
        let result = instantiate(&self.pre, &mut store)
            .map_err(|e| stopped(&store, &e, RunError::Instantiate))
            .and_then(|instance| {
                ask(&instance, &mut store).map_err(|e| stopped(&store, &e, RunError::Trapped))
            })
            .and_then(|answer| {
                in_time(&store)?;
                answer.map_err(|said| RunError::Plugin(Said::clip(said)))
            });
        let said = String::from_utf8_lossy(&stderr.contents())
            .lines()
            .take(MAX_LINES)
            .map(Said::clip)
            .collect();
        let call = store.into_data();
        let run = Run {
            result,
            fetches: call.fetches,
            said,
        };
        (run, call.mail)
    }

    fn store(&self, effects: &Effects, mail: Mail, stderr: MemoryOutputPipe) -> Store<Call> {
        let mut wasi = WasiCtxBuilder::new();
        wasi.stderr(stderr);
        match effects.wall {
            Wall::System => &mut wasi,
            Wall::At(since_epoch) => wasi.wall_clock(Stopped(since_epoch)),
        };
        let started = Instant::now();
        let call = Call {
            allowed: Arc::clone(&self.allowed),
            effects: effects.clone(),
            wasi: wasi.build(),
            table: ResourceTable::new(),
            started,
            signing: Signing::until(started + self.budget.time),
            limits: Limits::new(self.budget),
            fetches: Vec::new(),
            mail,
        };
        let mut store = Store::new(&self.engine, call);
        store.limiter(|call| &mut call.limits);
        store.set_epoch_deadline(self.budget.ticks());
        store.epoch_deadline_trap();
        store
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
fn in_time(store: &Store<Call>) -> Result<(), RunError> {
    if Instant::now() >= store.data().signing.deadline() {
        return Err(RunError::Deadline);
    }
    Ok(())
}

/// Why a call into a component ended without an answer.
fn stopped(store: &Store<Call>, e: &wasmtime::Error, or: fn(Said) -> RunError) -> RunError {
    if store.data().limits.exceeded {
        RunError::Memory
    } else if e.downcast_ref::<Trap>() == Some(&Trap::Interrupt) {
        RunError::Deadline
    } else {
        or(Said::clip(format!("{e:#}")))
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
