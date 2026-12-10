//! One call's store: what the plugin is allowed, the effects lent to it, WASI with nothing in
//! it, and the fetches the host records.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::{CredentialName, MAX_FETCHES, Refusal};
use suzatary_io_access::http::Req;
use suzatary_services::plugin::{Admitted, Allowed, MAX_RESPONSE, Reads, Request, Target};
use wasmtime::component::{HasData, HasSelf, Linker, Resource, ResourceTable};
use wasmtime_wasi::p2::bindings::{cli, clocks, random, sync::io};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

use crate::budget::Limits;
use crate::imap::{Opens, Reading};
use crate::run::unanswered;
use crate::{Effects, Fetch, Received};

/// The oldest contract's `source` world, still linked.
pub(crate) mod v0_4 {
    wasmtime::component::bindgen!({
        path: "../wit/v0.4",
        world: "source",
    });
}

/// The `source` world of contract 0.5, still linked.
pub(crate) mod v0_5 {
    wasmtime::component::bindgen!({
        path: "../wit/v0.5",
        world: "source",
    });
}

/// The `source` world of contract 0.6, still linked.
pub(crate) mod v0_6 {
    wasmtime::component::bindgen!({
        path: "../wit/v0.6",
        world: "source",
    });
}

/// The `source` world of contract 0.7, still linked.
pub(crate) mod v0_7 {
    wasmtime::component::bindgen!({
        path: "../wit/v0.7",
        world: "source",
    });
}

/// The `mailbox` world of contract 0.5, which shares `fetch` with its `source`.
pub(crate) mod mailbox_v0_5 {
    wasmtime::component::bindgen!({
        path: "../wit/v0.5",
        world: "mailbox",
        with: {
            "suzatary:plugin/fetch@0.5.0": crate::call::v0_5::suzatary::plugin::fetch,
        },
    });
}

/// The `mailbox` world of contract 0.6, which shares `fetch` with its `source`.
pub(crate) mod mailbox_v0_6 {
    wasmtime::component::bindgen!({
        path: "../wit/v0.6",
        world: "mailbox",
        with: {
            "suzatary:plugin/fetch@0.6.0": crate::call::v0_6::suzatary::plugin::fetch,
        },
    });
}

/// The `mailbox` world of contract 0.7, which shares `fetch` with its `source`.
pub(crate) mod mailbox_v0_7 {
    wasmtime::component::bindgen!({
        path: "../wit/v0.7",
        world: "mailbox",
        with: {
            "suzatary:plugin/fetch@0.7.0": crate::call::v0_7::suzatary::plugin::fetch,
        },
    });
}

/// The `sink` world of contract 0.7, still linked.
pub(crate) mod sink_v0_7 {
    wasmtime::component::bindgen!({
        path: "../wit/v0.7",
        world: "sink",
    });
}

/// The current contract's `source` world.
pub(crate) mod v0_8 {
    wasmtime::component::bindgen!({
        path: "../wit",
        world: "source",
    });
}

/// The current contract's `mailbox` world, which shares `fetch` with its `source`.
pub(crate) mod mailbox_v0_8 {
    wasmtime::component::bindgen!({
        path: "../wit",
        world: "mailbox",
        with: {
            "suzatary:plugin/fetch@0.8.0": crate::call::v0_8::suzatary::plugin::fetch,
        },
    });
}

/// The current contract's `sink` world.
pub(crate) mod sink_v0_8 {
    wasmtime::component::bindgen!({
        path: "../wit",
        world: "sink",
    });
}

/// A session a plugin holds a handle on. The call's resource table holds it, and the guest's
/// handle names its place there.
pub(crate) struct Reader(pub(crate) Box<dyn Reading>);

/// What a call that lands mail holds beyond what a source's does.
pub(crate) struct Landing {
    pub(crate) opens: Arc<dyn Opens>,
    /// Every byte string the host handed the plugin, for the provenance law.
    pub(crate) received: Received,
}

impl Landing {
    pub(crate) fn new(opens: Arc<dyn Opens>) -> Self {
        Self {
            opens,
            received: Received::default(),
        }
    }
}

impl Mail {
    /// What the call received: nothing, for a call that holds no mailbox.
    pub(crate) fn into_received(self) -> Received {
        match self {
            Self::Closed => Received::default(),
            Self::Open(landing) => landing.received,
        }
    }
}

/// Whether a call has a mailbox: only a `mailbox` component's call does, and a `source`'s
/// imports are linked without `imap`.
pub(crate) enum Mail {
    Closed,
    Open(Landing),
}

/// What the imports of one call act on. Built fresh per call and dropped with its store.
pub(crate) struct Call {
    pub(crate) allowed: Arc<Allowed>,
    pub(crate) effects: Effects,
    pub(crate) wasi: WasiCtx,
    pub(crate) table: ResourceTable,
    /// When the call began, which its monotonic clock counts from.
    pub(crate) started: Instant,
    /// When the call's time is up, for a fetch's own timeout and every clock subscription.
    pub(crate) deadline: Instant,
    pub(crate) limits: Limits,
    pub(crate) fetches: Vec<Fetch>,
    /// The tokens this call has signed in for, by grant.
    pub(crate) bearers: BTreeMap<CredentialName, Secret>,
    pub(crate) mail: Mail,
}

impl WasiView for Call {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

/// The resource table, as WASI's stream and poll interfaces reach it.
struct Table;

impl HasData for Table {
    type Data<'a> = &'a mut ResourceTable;
}

/// Link the WASI interfaces a plugin built for wasm32-wasip2 imports, and only these: no
/// filesystem and no sockets exist to reach for.
pub(crate) fn wasi(linker: &mut Linker<Call>) -> wasmtime::Result<()> {
    use wasmtime_wasi::cli::WasiCli;
    use wasmtime_wasi::clocks::WasiClocks;
    use wasmtime_wasi::random::{WasiRandom, WasiRandomCtx};
    fn random(call: &mut Call) -> &mut WasiRandomCtx {
        call.wasi.random()
    }
    let cli = <Call as wasmtime_wasi::cli::WasiCliView>::cli;
    let clock = <Call as wasmtime_wasi::clocks::WasiClocksView>::clocks;
    clocks::wall_clock::add_to_linker::<Call, WasiClocks>(linker, clock)?;
    clocks::monotonic_clock::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    random::random::add_to_linker::<Call, WasiRandom>(linker, random)?;
    random::insecure::add_to_linker::<Call, WasiRandom>(linker, random)?;
    random::insecure_seed::add_to_linker::<Call, WasiRandom>(linker, random)?;
    cli::exit::add_to_linker::<Call, WasiCli>(linker, cli)?;
    cli::environment::add_to_linker::<Call, WasiCli>(linker, cli)?;
    cli::stdin::add_to_linker::<Call, WasiCli>(linker, cli)?;
    cli::stdout::add_to_linker::<Call, WasiCli>(linker, cli)?;
    cli::stderr::add_to_linker::<Call, WasiCli>(linker, cli)?;
    cli::terminal_input::add_to_linker::<Call, WasiCli>(linker, cli)?;
    cli::terminal_output::add_to_linker::<Call, WasiCli>(linker, cli)?;
    cli::terminal_stdin::add_to_linker::<Call, WasiCli>(linker, cli)?;
    cli::terminal_stdout::add_to_linker::<Call, WasiCli>(linker, cli)?;
    cli::terminal_stderr::add_to_linker::<Call, WasiCli>(linker, cli)?;
    io::error::add_to_linker::<Call, Table>(linker, |call| &mut call.table)?;
    io::poll::add_to_linker::<Call, Table>(linker, |call| &mut call.table)?;
    io::streams::add_to_linker::<Call, Table>(linker, |call| &mut call.table)
}

impl Call {
    fn send(&mut self, request: Request) -> Result<(u16, Vec<u8>), Refusal> {
        if self.fetches.len() >= MAX_FETCHES {
            return Err(Refusal::TooManyFetches);
        }
        let reason = format!("plugin {}: a declared credential", self.allowed.name());
        let secrets = &self.effects.secrets;
        let outgoing = request.admit(&self.allowed, |name| secrets.get(name.as_str(), &reason))?;
        let bearer = outgoing
            .grant()
            .map(|grant| self.bearer(grant))
            .transpose()?;
        let left = self.left()?;
        let mut req = Req::get(outgoing.url().to_string())
            .timeout(left)
            .limit(MAX_RESPONSE);
        for (name, value) in outgoing.headers().iter() {
            req = req.header(name, value);
        }
        if let Some(token) = &bearer {
            req = req.bearer(token);
        }
        let answered = self
            .effects
            .http
            .send(req)
            .map_err(|failed| unanswered(&failed))?;
        Ok((
            answered.status,
            outgoing.answer(answered.body, bearer.as_ref())?,
        ))
    }

    /// The time the call has left, refused once it has none.
    pub(crate) fn left(&self) -> Result<Duration, Refusal> {
        self.deadline
            .checked_duration_since(Instant::now())
            .ok_or(Refusal::TimedOut)
    }

    /// The token `grant` signs in for, minted once in a call.
    fn bearer(&mut self, grant: &Admitted<Reads>) -> Result<Secret, Refusal> {
        if let Some(token) = self.bearers.get(grant.name()) {
            return Ok(token.clone());
        }
        let left = self.left()?;
        let token = crate::bearer::mint(grant, &self.effects, left)?;
        self.bearers.insert(grant.name().clone(), token.clone());
        Ok(token)
    }
}

impl Call {
    /// One fetch as the host saw it, recorded whatever its outcome. A mailbox's call keeps what
    /// an answer carried for the provenance law.
    fn fetched(&mut self, request: Request) -> Result<(u16, Vec<u8>), String> {
        // The ledger keys a link by this name, so only a name the plugin declares is kept.
        let credential = match &request.target {
            Target::Credential(name) => self.allowed.declared(name).cloned(),
            Target::Url(_) | Target::Granted { .. } => None,
        };
        let sent = self.send(request);
        self.fetches.push(Fetch {
            credential,
            outcome: sent
                .as_ref()
                .map(|(status, _)| *status)
                .map_err(Clone::clone),
        });
        let (status, body) = sent.map_err(|refused| refused.to_string())?;
        if let Mail::Open(landing) = &mut self.mail {
            landing.received.fetched(&body);
        }
        Ok((status, body))
    }

    pub(crate) fn reader(&mut self, session: u32) -> Result<&mut Reader, String> {
        self.table
            .get_mut(&Resource::<Reader>::new_borrow(session))
            .map_err(|error| error.to_string())
    }
}

/// A version before 0.6 sends no header and names no grant, so its `fetch` is a target alone.
macro_rules! fetch_of_a_target {
    ($version:ident) => {
        impl $version::suzatary::plugin::fetch::Host for Call {
            fn fetch(
                &mut self,
                target: $version::suzatary::plugin::fetch::Target,
            ) -> Result<$version::suzatary::plugin::fetch::Response, String> {
                use $version::suzatary::plugin::fetch::{Response, Target as Wire};
                let (status, body) = self.fetched(Request {
                    target: match target {
                        Wire::Url(url) => Target::Url(url),
                        Wire::Credential(name) => Target::Credential(name),
                    },
                    headers: Vec::new(),
                })?;
                Ok(Response { status, body })
            }
        }
    };
}

/// From 0.6 a request holds a target and headers, and a target may name a grant.
macro_rules! fetch_of_a_request {
    ($version:ident) => {
        impl $version::suzatary::plugin::fetch::Host for Call {
            fn fetch(
                &mut self,
                request: $version::suzatary::plugin::fetch::Request,
            ) -> Result<$version::suzatary::plugin::fetch::Response, String> {
                use $version::suzatary::plugin::fetch::{Response, Target as Wire};
                let (status, body) = self.fetched(Request {
                    target: match request.target {
                        Wire::Url(url) => Target::Url(url),
                        Wire::Credential(name) => Target::Credential(name),
                        Wire::Granted(granted) => Target::Granted {
                            url: granted.url,
                            grant: granted.grant,
                        },
                    },
                    headers: request
                        .headers
                        .into_iter()
                        .map(|header| (header.name, header.value))
                        .collect(),
                })?;
                Ok(Response { status, body })
            }
        }
    };
}

fetch_of_a_target!(v0_4);
fetch_of_a_target!(v0_5);
fetch_of_a_request!(v0_6);
fetch_of_a_request!(v0_7);
fetch_of_a_request!(v0_8);

/// The imports a `source` of any contract version holds, and WASI.
pub(crate) fn sources(linker: &mut Linker<Call>) -> wasmtime::Result<()> {
    v0_4::suzatary::plugin::fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    v0_5::suzatary::plugin::fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    v0_6::suzatary::plugin::fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    v0_7::suzatary::plugin::fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    v0_8::suzatary::plugin::fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    wasi(linker)
}

/// The imports a `mailbox` of either version holds, and WASI. Its `fetch` is a `source`'s.
pub(crate) fn mailboxes(linker: &mut Linker<Call>) -> wasmtime::Result<()> {
    v0_5::suzatary::plugin::fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    v0_6::suzatary::plugin::fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    v0_7::suzatary::plugin::fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    v0_8::suzatary::plugin::fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    mailbox_v0_5::suzatary::plugin::imap::add_to_linker::<Call, HasSelf<Call>>(linker, |call| {
        call
    })?;
    mailbox_v0_6::suzatary::plugin::imap::add_to_linker::<Call, HasSelf<Call>>(linker, |call| {
        call
    })?;
    mailbox_v0_7::suzatary::plugin::imap::add_to_linker::<Call, HasSelf<Call>>(linker, |call| {
        call
    })?;
    mailbox_v0_8::suzatary::plugin::imap::add_to_linker::<Call, HasSelf<Call>>(linker, |call| {
        call
    })?;
    wasi(linker)
}

/// The imports a `sink` holds: WASI and nothing of ours, so what it renders is a function of the
/// object it is given.
pub(crate) fn sinks(linker: &mut Linker<Call>) -> wasmtime::Result<()> {
    wasi(linker)
}
