//! One call's store: what the plugin is allowed, the effects lent to it, WASI with nothing in
//! it, and the fetches the host records.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use suzatary_health::health::plugin::{MAX_FETCHES, Refusal};
use suzatary_io_access::http::{HttpError, Req};
use suzatary_mail::mail::idle::Wake;
use suzatary_mail::mail::imap::{Criteria, Key, Quoted};
use suzatary_services::plugin::{Allowed, MAX_RESPONSE, Target};
use wasmtime::component::{HasData, HasSelf, Linker, Resource, ResourceTable};
use wasmtime_wasi::p2::bindings::{cli, clocks, random, sync::io};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

use crate::budget::Limits;
use crate::imap::{Opens, Reading};
use crate::{Effects, Fetch, Received};

/// The previous contract's `source` world, still linked.
pub(crate) mod v0_4 {
    wasmtime::component::bindgen!({
        path: "../wit/v0.4",
        world: "source",
    });
}

/// The current contract's `source` world.
pub(crate) mod v0_5 {
    wasmtime::component::bindgen!({
        path: "../wit",
        world: "source",
    });
}

/// The current contract's `mailbox` world, which shares `fetch` with its `source`.
pub(crate) mod mailbox {
    wasmtime::component::bindgen!({
        path: "../wit",
        world: "mailbox",
        with: {
            "suzatary:plugin/fetch@0.5.0": crate::call::v0_5::suzatary::plugin::fetch,
        },
    });
}

use mailbox::suzatary::plugin::imap as wit;

/// A session a plugin holds a handle on. The call's resource table holds it, and the guest's
/// handle names its place there.
pub(crate) struct Reader(Box<dyn Reading>);

type Handle = Resource<wit::Session>;

/// What a call that lands mail holds beyond what a source's does.
pub(crate) struct Landing {
    opens: Arc<dyn Opens>,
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
    fn send(&mut self, target: Target) -> Result<(u16, Vec<u8>), Refusal> {
        if self.fetches.len() >= MAX_FETCHES {
            return Err(Refusal::TooManyFetches);
        }
        let reason = format!("plugin {}: a declared credential", self.allowed.name());
        let secrets = &self.effects.secrets;
        let outgoing = target.admit(&self.allowed, |name| secrets.get(name.as_str(), &reason))?;
        let left = self
            .deadline
            .checked_duration_since(Instant::now())
            .ok_or(Refusal::TimedOut)?;
        let answered = self
            .effects
            .http
            .send(
                Req::get(outgoing.url().to_string())
                    .timeout(left)
                    .limit(MAX_RESPONSE),
            )
            .map_err(|failed| match failed {
                HttpError::NotSent(_) | HttpError::Private { .. } => Refusal::Unreachable,
                HttpError::TimedOut(_) => Refusal::TimedOut,
                HttpError::Lost(_) => Refusal::Lost,
            })?;
        Ok((answered.status, outgoing.answer(answered.body)?))
    }
}

impl Call {
    /// One fetch as the host saw it, recorded whatever its outcome. A mailbox's call keeps what
    /// an answer carried for the provenance law.
    fn fetched(&mut self, target: Target) -> Result<fetch::Response, String> {
        // The ledger keys a link by this name, so only a name the plugin declares is kept.
        let credential = match &target {
            Target::Credential(name) => self.allowed.declared(name).cloned(),
            Target::Url(_) => None,
        };
        let sent = self.send(target);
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
        Ok(fetch::Response { status, body })
    }

    fn reader(&mut self, session: &Handle) -> Result<&mut Reader, String> {
        self.table
            .get_mut(&Resource::<Reader>::new_borrow(session.rep()))
            .map_err(|error| error.to_string())
    }
}

use v0_5::suzatary::plugin::fetch;

impl fetch::Host for Call {
    fn fetch(&mut self, target: fetch::Target) -> Result<fetch::Response, String> {
        self.fetched(match target {
            fetch::Target::Url(url) => Target::Url(url),
            fetch::Target::Credential(name) => Target::Credential(name),
        })
    }
}

impl v0_4::suzatary::plugin::fetch::Host for Call {
    fn fetch(
        &mut self,
        target: v0_4::suzatary::plugin::fetch::Target,
    ) -> Result<v0_4::suzatary::plugin::fetch::Response, String> {
        use v0_4::suzatary::plugin::fetch::{Response, Target as Wire};
        let fetch::Response { status, body } = self.fetched(match target {
            Wire::Url(url) => Target::Url(url),
            Wire::Credential(name) => Target::Credential(name),
        })?;
        Ok(Response { status, body })
    }
}

impl wit::Host for Call {
    fn open(&mut self, grant: String) -> Result<Handle, String> {
        let Mail::Open(landing) = &self.mail else {
            return Err("this call holds no mailbox".to_owned());
        };
        let declared = self
            .allowed
            .grants()
            .find(|declared| declared.name().as_str() == grant)
            .ok_or_else(|| format!("no grant {grant} is declared"))?;
        let session = landing
            .opens
            .open(declared)
            .map_err(|error| error.to_string())?;
        let placed = self
            .table
            .push(Reader(session))
            .map_err(|error| error.to_string())?;
        Ok(Handle::new_own(placed.rep()))
    }
}

impl wit::HostSession for Call {
    fn list_folders(&mut self, session: Handle) -> Result<Vec<wit::Folder>, String> {
        let listed = self
            .reader(&session)?
            .0
            .list()
            .map_err(|error| error.to_string())?;
        Ok(listed
            .into_iter()
            .map(|listed| wit::Folder {
                name: listed.name,
                junk: listed.junk,
            })
            .collect())
    }

    fn examine(&mut self, session: Handle, folder: String) -> Result<wit::Selected, String> {
        let selected = self
            .reader(&session)?
            .0
            .examine(&folder)
            .map_err(|error| error.to_string())?;
        Ok(wit::Selected {
            uidvalidity: selected.uidvalidity,
        })
    }

    fn search(&mut self, session: Handle, criteria: Vec<wit::Key>) -> Result<Vec<u32>, String> {
        let criteria = Criteria::of(
            criteria
                .into_iter()
                .map(key)
                .collect::<Result<Vec<_>, _>>()?,
        );
        self.reader(&session)?
            .0
            .search(&criteria)
            .map_err(|error| error.to_string())
    }

    fn fetch_peek(&mut self, session: Handle, uids: Vec<u32>) -> Result<Vec<wit::Fetched>, String> {
        let reader = self
            .table
            .get_mut(&Resource::<Reader>::new_borrow(session.rep()))
            .map_err(|error| error.to_string())?;
        let peeked = reader
            .0
            .fetch_peek(&uids)
            .map_err(|error| error.to_string())?;
        if let Mail::Open(landing) = &mut self.mail {
            landing.received.extend(reader.0.received());
        }
        Ok(peeked
            .into_iter()
            .map(|peeked| wit::Fetched {
                uid: peeked.uid,
                bytes: peeked.bytes,
            })
            .collect())
    }

    fn idle(&mut self, session: Handle, renew_after: u32) -> Result<wit::Wake, String> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        let renew = Duration::from_secs(u64::from(renew_after)).min(left);
        let woke = self
            .reader(&session)?
            .0
            .idle(renew)
            .map_err(|error| error.to_string())?;
        Ok(match woke {
            Wake::Changed => wit::Wake::Changed,
            Wake::TimedOut => wit::Wake::TimedOut,
        })
    }

    fn drop(&mut self, session: Handle) -> wasmtime::Result<()> {
        self.table
            .delete(Resource::<Reader>::new_own(session.rep()))?;
        Ok(())
    }
}

/// One search key, its text refused where an IMAP quoted string cannot carry it.
fn key(key: wit::Key) -> Result<Key, String> {
    let quoted = |text: String| {
        Quoted::new(&text).ok_or_else(|| {
            "a search text may hold only printable ASCII, no quote and no backslash".to_owned()
        })
    };
    let day = |date: wit::Date| {
        NaiveDate::from_ymd_opt(date.year, date.month, date.day)
            .ok_or_else(|| format!("{}-{}-{} is no date", date.year, date.month, date.day))
    };
    Ok(match key {
        wit::Key::Since(date) => Key::Since(day(date)?),
        wit::Key::Before(date) => Key::Before(day(date)?),
        wit::Key::Sender(text) => Key::From(quoted(text)?),
        wit::Key::Recipient(text) => Key::To(quoted(text)?),
        wit::Key::Subject(text) => Key::Subject(quoted(text)?),
        wit::Key::Body(text) => Key::Body(quoted(text)?),
    })
}

/// The imports a `source` of either contract version holds, and WASI.
pub(crate) fn sources(linker: &mut Linker<Call>) -> wasmtime::Result<()> {
    v0_4::suzatary::plugin::fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    wasi(linker)
}

/// The imports a `mailbox` holds, and WASI.
pub(crate) fn mailboxes(linker: &mut Linker<Call>) -> wasmtime::Result<()> {
    fetch::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    wit::add_to_linker::<Call, HasSelf<Call>>(linker, |call| call)?;
    wasi(linker)
}
