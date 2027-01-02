//! The one place that chooses an interpreter for every capability, so a fixture is a
//! substitution the routes cannot tell apart.

use crate::instance::File;
use crate::instance::InstanceEdits;
use std::net::IpAddr;
use std::sync::Arc;
use suzatary_base::capability::{Datetime, Peer};
use suzatary_base::drive_path::DriveFailure;
use suzatary_base::drive_path::DrivePath;
use suzatary_connect::settings::Configuration;
use suzatary_conversations::secretary::model::Halt;
use suzatary_digest::model_name::ModelName;
use suzatary_health::health::Failure;
use suzatary_health::health::Limited;
use suzatary_held::for_model::ForModel;
use suzatary_io_local::attachments::AttachmentStore;
use suzatary_io_local::blobs::Blobs;
use suzatary_io_local::clock::SystemClock;
use suzatary_io_local::model_health::Answered;
use suzatary_io_local::upload_index::UploadIndexFiles;
use suzatary_io_mail::junk::JunkFolders;
use suzatary_io_mail::mail_sync::Timer;
use suzatary_io_mail::older::Notmuched;
use suzatary_io_mail::older::Servers;
use suzatary_io_model::model::Fence;
use suzatary_io_model::model::TokenSource;
use suzatary_io_model::model::search::{Hit, Searcher};
use suzatary_io_model::model::{Cache, ClaudeCli};
use suzatary_io_sources::drive::ProtonDrive;
use suzatary_io_sources::repos::Mirrors;
use suzatary_io_sources::web::{Fetcher, Pass};
use suzatary_mail::mail::mail_sync::{MailSync, SyncFailure, Synced};

use suzatary_base::capability::{Whois, WhoisError};
use suzatary_conversations::secretary::model::{
    Conversation, Model, ModelError, Pick, Picker, Plain, Reply,
};
use suzatary_digest::secretary::compact::Compact;
use suzatary_digest::secretary::compact_ask::Sharing;
use suzatary_io_access::secrets::Secretspec;
use suzatary_io_local::whois::Tailscaled;
use suzatary_services::drive::WritePort as _;

use crate::instance::Instance;
use suzatary_connect::secrets::{CodeGrant, MailGrants};
use suzatary_connect::settings::Settable;
use suzatary_digest::secretary::reserve::Reserve;
use suzatary_services::usage::Allowance;
use suzatary_services::web::{SearchQuery, WebFailure};

/// Who names a peer; the fixture arm, compiled out of the shipped build, exists because a
/// headless browser always arrives from loopback, which no daemon names.
pub enum Peers {
    Daemon(Tailscaled),
    /// Every address is this login; test only.
    #[cfg(feature = "fixture")]
    Fixture(suzatary_base::capability::Login),
}

impl Whois for Peers {
    fn peer(&self, address: IpAddr) -> Result<Peer, WhoisError> {
        match self {
            Peers::Daemon(daemon) => daemon.peer(address),
            // Every peer is the fixture's writer, so none is this box.
            #[cfg(feature = "fixture")]
            Peers::Fixture(login) => Ok(Peer::Known {
                login: login.clone(),
                node: suzatary_base::capability::NodeId::new("nFIXTURE").expect("letters"),
            }),
        }
    }
}

/// Where a mail sync is read and started: the timer's, or one that says every account was read now.
pub enum MailSyncs {
    Timer(Timer),
    /// Beside a recording postman, which sends nothing that a real sync could bring back.
    #[cfg(feature = "fixture")]
    ReadNow(crate::commands::fixture::ReadNow),
}

impl MailSync for MailSyncs {
    fn last(&self) -> Result<Option<Synced>, SyncFailure> {
        match self {
            MailSyncs::Timer(timer) => timer.last(),
            #[cfg(feature = "fixture")]
            MailSyncs::ReadNow(now) => now.last(),
        }
    }

    fn start(&self, since: Datetime) -> Result<Option<Synced>, SyncFailure> {
        match self {
            MailSyncs::Timer(timer) => timer.start(since),
            #[cfg(feature = "fixture")]
            MailSyncs::ReadNow(now) => now.start(since),
        }
    }
}

/// Which model answers a conversation; verbs are dispatched on this side of the trait, so any
/// arm can only answer text.
pub enum Brain {
    Cli(Box<Recorded>),
    /// A file of scripted replies; test only.
    #[cfg(feature = "fixture")]
    Scripted(crate::commands::fixture::Scripted),
}

impl Model for Brain {
    fn name(&self) -> String {
        match self {
            Brain::Cli(cli) => cli.name(),
            #[cfg(feature = "fixture")]
            Brain::Scripted(scripted) => scripted.name(),
        }
    }

    fn streamed(
        &self,
        conversation: &Conversation,
        tools: &serde_json::Value,
        on_delta: &dyn Fn(&str),
        halt: &Halt,
    ) -> Result<Reply, ModelError> {
        match self {
            Brain::Cli(cli) => cli.streamed(conversation, tools, on_delta, halt),
            #[cfg(feature = "fixture")]
            Brain::Scripted(scripted) => scripted.streamed(conversation, tools, on_delta, halt),
        }
    }

    fn limited(&self) -> Option<Limited> {
        match self {
            Brain::Cli(cli) => cli.limited(),
            #[cfg(feature = "fixture")]
            Brain::Scripted(scripted) => scripted.limited(),
        }
    }
}

impl Picker for Brain {
    fn pick(&self) -> Pick<'_> {
        Box::new(self)
    }
}

/// Whether each declared secret resolves and which mail grants are held, never a value.
pub struct Declared {
    pub secrets: Secretspec,
    /// The instance file, read at each question: a connection writes a plugin's table while the
    /// server runs.
    pub configuration: InstanceEdits,
    /// What a run of one of those tables reaches.
    pub effects: suzatary_plugin::Effects,
    /// The reason the store's audit records for each question.
    pub asking: &'static str,
}

impl suzatary_connect::secrets::Secrets for Declared {
    // The value is discarded in the expression that reads it: only presence crosses.
    fn secret_state(&self, settable: &Settable) -> suzatary_connect::secrets::SecretState {
        suzatary_io_access::secrets::state(&self.secrets.get(settable.name(), self.asking))
    }

    fn snapshot(&self, names: &[Settable]) -> suzatary_connect::secrets::Snapshot {
        self.secrets.snapshot(names, self.asking)
    }

    fn mail_grants(&self, account: &suzatary_mail::mail::account::MailAccount) -> MailGrants {
        use suzatary_mail::mail::account::Sync;
        use suzatary_mail::mail::slot::Slot;
        let Sync::Plugin(ref by) = account.sync else {
            return MailGrants::default();
        };
        let tables = match self.configuration.declared() {
            Ok(declared) => {
                suzatary_io_mail::tables::Tables::new(declared.plugins, self.effects.clone())
            }
            Err(failed) => {
                tracing::warn!("{}: the instance file: {failed}", self.asking);
                return MailGrants {
                    account: CodeGrant {
                        held: false,
                        client: suzatary_connect::secrets::SecretState::Failed,
                    },
                    ..MailGrants::default()
                };
            }
        };
        MailGrants {
            slots: Slot::ALL
                .into_iter()
                .filter(|slot| tables.holds(by, *slot))
                .collect(),
            account: CodeGrant {
                held: tables.holds_account(by),
                client: tables.client_of(by).map_or_else(Default::default, |names| {
                    suzatary_connect::secrets::SecretState::all(names.map(|name| {
                        suzatary_io_access::secrets::state(
                            &self.secrets.get(name.as_str(), self.asking),
                        )
                    }))
                }),
            },
        }
    }
}

/// One test call before the model's token is kept, with the value given, its result joined into
/// the model health.
pub enum Verifying {
    Real {
        instance: Arc<Instance>,
        answered: Answered,
    },
    /// No call leaves: the fixture's model is scripted.
    #[cfg(feature = "fixture")]
    Fixture {
        instance: Arc<Instance>,
        answered: Answered,
    },
}

fn probe(cli: &ClaudeCli) -> Result<(), ModelError> {
    let asked = Conversation {
        system: "This is a test that the model answers. Answer with the one word: ok.".to_owned(),
        context: suzatary_conversations::secretary::model::Context::default(),
        earlier: Vec::new(),
        turns: vec![suzatary_conversations::secretary::model::Turn::Person {
            text: "ok?".to_owned(),
            references: Vec::new(),
            attachments: Vec::new(),
        }],
    };
    cli.turn(&asked, &serde_json::json!([])).map(|_| ())
}

/// Join one call of `model` into `answered`. Only a refused credential and a limit (under the
/// shared [`suzatary_health::health::SUBSCRIPTION`]) are joined as failures; a register that
/// cannot be written is only logged.
pub fn answered_by(answered: &Answered, model: &str, failed: Option<&ModelError>) {
    use suzatary_base::capability::Clock as _;
    use suzatary_health::health::Outcome;
    let (entry, outcome) = match failed {
        None => (model, Outcome::Succeeded),
        Some(ModelError::Refused(_)) => (model, Outcome::Failed(Failure::KeyRefused)),
        Some(ModelError::Limited(limited)) => (
            suzatary_health::health::SUBSCRIPTION,
            Outcome::Failed(Failure::Limited(*limited)),
        ),
        Some(
            ModelError::Unreachable(_)
            | ModelError::Failed(_)
            | ModelError::Overloaded(_)
            | ModelError::TimedOut(_)
            | ModelError::TooLong(_)
            | ModelError::Halted,
        ) => return,
    };
    let at = prodrome_data::instant::instant_of(SystemClock.now());
    let words = failed.map(ToString::to_string).unwrap_or_default();
    if let Err(failed) = answered.record(entry, at, outcome, &words) {
        tracing::warn!("model health: {failed}");
    }
}

/// The limit standing now in `instance`'s model health, for callers outside a [`Door`].
#[must_use]
pub fn limited_now(instance: &Instance) -> Option<Limited> {
    limited_in(&instance.model_health())
}

/// `None` also when the register does not read.
fn limited_in(answered: &Answered) -> Option<Limited> {
    use suzatary_base::capability::Clock as _;
    use suzatary_health::health::Register as _;
    let now = prodrome_data::instant::instant_of(SystemClock.now());
    answered
        .healths()
        .inspect_err(|failed| tracing::warn!("model health: {failed}"))
        .ok()
        .and_then(|calls| Limited::standing(&calls, now))
}

/// The one way the box asks a model it records: nothing while a limit stands in the model health
/// ([`Limited::standing`]), and each call joined into it under `entry`.
#[derive(Clone)]
pub struct Door {
    answered: Answered,
    entry: String,
}

impl Door {
    #[must_use]
    pub fn new(answered: Answered, entry: String) -> Self {
        Self { answered, entry }
    }

    #[must_use]
    pub fn limited(&self) -> Option<Limited> {
        limited_in(&self.answered)
    }

    /// `call`, unless a limit stands, its result joined into the register ([`answered_by`]).
    pub fn ask<T>(&self, call: impl FnOnce() -> Result<T, ModelError>) -> Result<T, ModelError> {
        if let Some(limited) = self.limited() {
            return Err(ModelError::Limited(limited));
        }
        let result = call();
        answered_by(&self.answered, &self.entry, result.as_ref().err());
        result
    }
}

impl suzatary_connect::settings::Verify for Verifying {
    fn verify(
        &self,
        name: &Settable,
        value: &suzatary_base::capability::Secret,
    ) -> Result<(), String> {
        if name.name() != suzatary_io_model::model::TOKEN {
            return Ok(());
        }
        match self {
            Verifying::Real { instance, answered } => {
                let cli = cli_of(
                    instance,
                    instance.secretary.model.as_str(),
                    &instance.secrets(),
                )
                .with_token(TokenSource::fixed(value.clone()));
                let called = probe(&cli);
                answered_by(answered, &cli.name(), called.as_ref().err());
                called.map_err(|failed| format!("{}: {failed}", cli.name()))
            }
            #[cfg(feature = "fixture")]
            Verifying::Fixture { instance, answered } => {
                answered_by(
                    answered,
                    &suzatary_io_model::model::name_of(instance.secretary.model.as_str()),
                    None,
                );
                Ok(())
            }
        }
    }
}

/// Whether the subscription has room above the reserve. `RateLimited` and `Refused` are the
/// endpoint refusing, not the subscription full: either with no remembered reading is room.
fn subscription_has_room(allowance: &Allowance, reserve: Reserve) -> bool {
    let reserve = reserve.get();
    match allowance {
        Allowance::Reported(reported)
        | Allowance::RateLimited {
            last_reported: Some(reported),
            ..
        } => reported.utilization <= 1.0 - reserve,
        Allowance::RateLimited {
            last_reported: None,
            ..
        }
        | Allowance::Refused { .. }
        | Allowance::Unknown => true,
    }
}

/// The deny-all every call to the model's CLI is fenced by.
#[must_use]
pub fn fence(instance: &Instance) -> Fence {
    Fence::at(instance.secretary.settings.clone())
}

/// The `claude` CLI at `model`, fenced: the one spawner every caller shares.
#[must_use]
pub fn cli_of(
    instance: &Instance,
    model: &str,
    secrets: &suzatary_io_access::secrets::Secretspec,
) -> ClaudeCli {
    spawner(instance, model)
        .with_token(TokenSource::from_store(secrets.clone()))
        .with_uploads(upload_store(instance))
        .with_files(file_store(instance))
}

/// The CLI as the secretary runs it, before its token: where its sessions are.
#[must_use]
pub(crate) fn spawner(instance: &Instance, model: &str) -> ClaudeCli {
    ClaudeCli::new(model.to_owned(), fence(instance)).in_directory(instance.code().to_path_buf())
}

/// The web as the secretary may read it, by allow rules reread on every ask (none while the
/// instance file does not read).
#[derive(Clone)]
pub struct WebAccess {
    fetcher: Fetcher,
    searching: Searching,
    instance: std::path::PathBuf,
}

impl WebAccess {
    #[must_use]
    pub fn of(instance: &Instance) -> Self {
        Self {
            fetcher: Fetcher::new(std::time::Duration::from_secs(10)),
            searching: Searching::of(instance),
            instance: instance.path.clone(),
        }
    }
}

impl suzatary_services::web::Web for WebAccess {
    fn allow_rules(&self) -> Vec<suzatary_services::web::AllowRule> {
        File::read(&self.instance)
            .map(|file| file.secretary.web_allow)
            .unwrap_or_default()
    }

    fn perform(
        &self,
        request: &suzatary_services::web::WebRequest,
    ) -> Result<suzatary_services::web::WebAnswer, suzatary_services::web::WebFailure> {
        web_performed(
            &self.fetcher,
            &self.searching,
            request,
            Pass::Allowed(&self.allow_rules()),
        )
    }
}

/// The owner's Drive as the secretary may read it, by `[secretary] drive_allow` reread on every
/// ask (none while the instance file does not read).
#[derive(Debug, Clone)]
pub struct DriveAccess {
    drive: suzatary_io_sources::drive::ReadOnly,
    instance: std::path::PathBuf,
}

impl DriveAccess {
    #[must_use]
    pub fn of(instance: &Instance) -> Self {
        Self {
            drive: proton_drive(instance).read_only(),
            instance: instance.path.clone(),
        }
    }
}

/// The Drive CLI, downloading into the user's runtime directory (memory, private to the
/// user) when there is one.
#[must_use]
pub fn proton_drive(instance: &Instance) -> ProtonDrive {
    ProtonDrive::new(
        instance.paths.drive_cli.clone(),
        instance.paths.drive_scratch.clone(),
        instance.code().to_path_buf(),
    )
}

impl suzatary_services::drive::Drive for DriveAccess {
    fn allowed_folders(&self) -> Vec<DrivePath> {
        File::read(&self.instance)
            .map(|file| file.secretary.drive_allow)
            .unwrap_or_default()
    }

    fn port(&self) -> &dyn suzatary_services::drive::Port {
        &self.drive
    }

    fn read(&self, file: &DrivePath) -> Result<suzatary_held::file_read::FileRead, DriveFailure> {
        self.drive.read(file)
    }
}

/// The owner's Drive as the vault a private upload goes to.
pub struct DriveVault(ProtonDrive);

impl suzatary_held::vault::Vault for DriveVault {
    fn keep(&self, name: &str, bytes: &[u8]) -> Result<DrivePath, DriveFailure> {
        self.0.keep(&suzatary_held::vault::folder(), name, bytes)
    }
}

#[must_use]
pub fn drive_vault(instance: &Instance) -> DriveVault {
    DriveVault(proton_drive(instance))
}

pub type Junk = JunkFolders;

/// The Junk of the roster's plugin accounts, with `[mail.junk]`'s churn and the package's seed,
/// reread per digest.
#[must_use]
pub fn junk(instance: &Instance) -> Junk {
    JunkFolders::new(
        &instance.mail.accounts,
        (
            instance.mail.junk.clone(),
            crate::stamp::Package::running().junk_seed(),
        ),
        std::sync::Arc::new(crate::commands::plugin::mailboxes::Deployed::of(instance)),
    )
}

/// Every account's mail server, searched for mail older than the routine sync's window.
pub type Older = Servers<Notmuched>;

/// The mail servers an older search reaches: each account's mailbox plugin; leaves under the mail
/// root, indexed as a sync does.
#[must_use]
pub fn older(instance: &Instance) -> Older {
    Servers::new(
        instance.mail.accounts.clone(),
        (
            instance.mail.root.clone(),
            instance.paths.imap_state.clone(),
        ),
        Notmuched::new(
            crate::commands::mail::syncer(instance),
            crate::commands::mail::notmuch(instance),
        ),
        std::sync::Arc::new(crate::commands::plugin::mailboxes::Deployed::of(instance)),
    )
}

/// The timer's own mail sync, whose report is the state directory's `last-sync.json`.
#[must_use]
pub fn mail_sync(instance: &Instance) -> MailSyncs {
    MailSyncs::Timer(Timer::new(instance.paths.last_sync.clone()))
}

/// The owner's uploads, skipped by the conversations' listing.
#[must_use]
pub fn upload_store(instance: &Instance) -> AttachmentStore {
    AttachmentStore::new(
        instance.secretary.uploads(),
        suzatary_io_local::pdftotext::Pdftotext::new(instance.code()),
    )
}

/// The uploads as a post and an erasure reach them.
#[must_use]
pub fn uploads(instance: &Instance) -> suzatary_io_chains::uploads::Uploads {
    suzatary_io_chains::uploads::Uploads {
        sent: upload_store(instance),
        copies: file_store(instance),
    }
}

/// The upload index, `upload-index/` inside the conversations directory: box-local,
/// git-ignored with the uploads, never pushed.
#[must_use]
pub fn upload_index(instance: &Instance) -> UploadIndexFiles {
    UploadIndexFiles::new(
        instance.secretary.conversations.join("upload-index"),
        upload_store(instance),
    )
}

/// The files verbs hand the model.
#[must_use]
pub fn file_store(instance: &Instance) -> Blobs {
    Blobs::open(instance.secretary.kept())
}

/// The `claude` CLI at `[secretary] model`, each call joined into `answered`.
#[must_use]
pub fn brain(instance: &Instance, answered: Answered) -> Brain {
    if !fence(instance).stands() {
        tracing::warn!(
            "the model's tool fence {} is not there — every call to the model's CLI is refused \
             until it is",
            instance.secretary.settings.display()
        );
    }
    let cli = cli_of(
        instance,
        instance.secretary.model.as_str(),
        &instance.secrets(),
    );
    let door = Door::new(answered, cli.name());
    Brain::Cli(Box::new(Recorded { cli, door }))
}

/// The `claude` subprocess behind its [`Door`].
pub struct Recorded {
    cli: ClaudeCli,
    door: Door,
}

impl Model for Recorded {
    fn name(&self) -> String {
        self.cli.name()
    }

    fn streamed(
        &self,
        conversation: &Conversation,
        tools: &serde_json::Value,
        on_delta: &dyn Fn(&str),
        halt: &Halt,
    ) -> Result<Reply, ModelError> {
        self.door
            .ask(|| self.cli.streamed(conversation, tools, on_delta, halt))
    }

    fn limited(&self) -> Option<Limited> {
        self.door.limited()
    }
}

fn five_hour(allowance: &suzatary_io_model::usage::Allowance) -> Allowance {
    allowance
        .allowance()
        .into_iter()
        .find_map(|(window, sum)| {
            (window == suzatary_services::usage::Window::FiveHour).then_some(sum)
        })
        .unwrap_or(Allowance::Unknown)
}

/// `name` on the `claude` CLI, from an empty directory and configuration.
fn alone(instance: &Instance, name: &ModelName) -> ClaudeCli {
    let (empty, config) = (&instance.paths.compactor, &instance.paths.compactor_config);
    for directory in [empty, config] {
        if let Err(failed) = std::fs::create_dir_all(directory) {
            tracing::warn!(
                "a model call: {} could not be made: {failed}",
                directory.display()
            );
        }
    }
    ClaudeCli::new(name.as_str(), fence(instance))
        .in_directory(empty.clone())
        .with_config_dir(config.clone())
        .with_token(TokenSource::from_store(instance.secrets()))
}

/// The box's web search: the first of `[secretary] compactors`, asked with its search tool, each
/// result joined into the source health.
#[derive(Clone)]
pub struct Searching {
    asked: Searcher,
    door: Door,
    health: suzatary_io_local::source_health::Health,
}

impl Searching {
    #[must_use]
    pub fn of(instance: &Instance) -> Self {
        Self::over(
            alone(instance, instance.secretary.compactors.first()),
            &instance.mail.heartbeat,
        )
    }

    /// The search of `asked`, its results recorded beside `heartbeat`.
    #[must_use]
    pub fn over(asked: ClaudeCli, heartbeat: &std::path::Path) -> Self {
        Self {
            door: Door::new(
                suzatary_io_local::model_health::beside(heartbeat),
                asked.name(),
            ),
            asked: Searcher::new(asked),
            health: suzatary_io_local::source_health::beside(heartbeat),
        }
    }

    /// The pages found, as the text a model reads.
    ///
    /// # Errors
    /// [`WebFailure::Search`] with the model's reason.
    pub fn search(&self, query: &SearchQuery) -> Result<String, WebFailure> {
        let found = self.door.ask(|| self.asked.search(query));
        self.record(found.as_ref().err());
        found
            .map(|hits| listed(&hits))
            .map_err(|failed| WebFailure::Search(failed.to_string()))
    }

    fn record(&self, failed: Option<&ModelError>) {
        use suzatary_base::capability::Clock as _;
        use suzatary_health::health::{Healths, Outcome, SourceKey};
        let outcome = match failed {
            None => Outcome::Succeeded,
            Some(ModelError::Refused(_)) => Outcome::Failed(Failure::KeyRefused),
            Some(ModelError::Limited(limited)) => Outcome::Failed(Failure::Limited(*limited)),
            Some(ModelError::Unreachable(_)) => Outcome::Failed(Failure::Unreachable),
            Some(
                ModelError::Failed(_)
                | ModelError::Overloaded(_)
                | ModelError::TimedOut(_)
                | ModelError::TooLong(_)
                | ModelError::Halted,
            ) => Outcome::Failed(Failure::Unclassified),
        };
        let at = prodrome_data::instant::instant_of(SystemClock.now());
        let words = failed.map(ToString::to_string).unwrap_or_default();
        let result = Healths::one(SourceKey::Search, at, outcome, &words);
        if let Err(failed) = self.health.join(&result) {
            tracing::warn!("web search: its result was not recorded: {failed}");
        }
    }
}

fn listed(hits: &[Hit]) -> String {
    if hits.is_empty() {
        return "no results".to_owned();
    }
    hits.iter()
        .enumerate()
        .map(|(n, hit)| format!("{}. {}\n{}", n + 1, hit.title, hit.url))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// One model of `[secretary] compactors` on the `claude` CLI's plain path (no tools),
/// from an empty directory and configuration, only while the subscription has room above the
/// reserve.
pub struct CompactorModel {
    asked: ClaudeCli,
    door: Door,
    name: ModelName,
    allowance: suzatary_io_model::usage::Allowance,
    reserve: Reserve,
}

impl CompactorModel {
    #[must_use]
    pub fn new(instance: &Instance, name: ModelName) -> Self {
        let asked = alone(instance, &name);
        Self {
            door: Door::new(instance.model_health(), asked.name()),
            asked,
            name,
            allowance: suzatary_io_model::usage::Allowance::new(
                instance.secrets(),
                "the compactor: whether the subscription has room above the reserve",
                &instance.paths.usage_cache,
            ),
            reserve: instance.secretary.reserve,
        }
    }
}

impl CompactorModel {
    fn within_room<T>(
        &self,
        call: impl FnOnce() -> Result<T, ModelError>,
    ) -> Result<T, ModelError> {
        if !subscription_has_room(&five_hour(&self.allowance), self.reserve) {
            return Err(ModelError::Unreachable(
                "the subscription is down to the reserve automated jobs never take".to_owned(),
            ));
        }
        self.door.ask(call)
    }
}

impl Compact for CompactorModel {
    fn model(&self) -> &ModelName {
        &self.name
    }

    fn compact(
        &self,
        ask: &suzatary_digest::secretary::compact_ask::Ask,
    ) -> Result<Plain, ModelError> {
        let cache = match ask.sharing() {
            Sharing::Shared => Cache::Keep,
            Sharing::Alone => Cache::Off,
        };
        let (system, opening, own) = (
            ForModel::of(ask.prompt()),
            ForModel::of(&ask.opening()),
            ForModel::of(&ask.own()),
        );
        self.within_room(|| self.asked.plain_after(&system, &opening, &own, cache))
    }
}

#[must_use]
pub fn mirrors(instance: &Instance) -> std::sync::Arc<Mirrors> {
    std::sync::Arc::new(Mirrors::new(
        instance.paths.repos.clone(),
        suzatary_io_sources::repos::Source::GitHub,
        instance.repos.clone(),
        Box::new(instance.secrets()),
    ))
}

/// One web request: a search asks the model, a fetch reads the page.
///
/// # Errors
/// The failure of the page or of the search.
pub(crate) fn web_performed(
    fetcher: &Fetcher,
    searching: &Searching,
    request: &suzatary_services::web::WebRequest,
    pass: Pass<'_>,
) -> Result<suzatary_services::web::WebAnswer, WebFailure> {
    use suzatary_services::web::{WebAnswer, WebRequest};
    match request {
        WebRequest::Fetch { url } => fetcher.page(url, pass),
        WebRequest::Search { query } => Ok(WebAnswer {
            url: request.sentence(),
            status: 200,
            text: searching.search(query)?,
        }),
    }
}

#[cfg(test)]
mod subscription_tests {
    use chrono::Utc;

    use super::*;

    fn reported(utilization: f64) -> suzatary_services::usage::Allowance {
        suzatary_services::usage::Allowance::Reported(suzatary_services::usage::Reported {
            utilization,
            resets_at: None,
            as_of: Utc::now(),
        })
    }

    fn rate_limited(last: Option<f64>) -> suzatary_services::usage::Allowance {
        suzatary_services::usage::Allowance::RateLimited {
            since: Utc::now(),
            retry_after_seconds: 30,
            last_reported: last.map(|utilization| suzatary_services::usage::Reported {
                utilization,
                resets_at: None,
                as_of: Utc::now(),
            }),
        }
    }

    #[test]
    fn the_subscription_has_room_until_a_reading_crosses_the_reserve() {
        let reserve = Reserve::parse(0.30).expect("a share");
        for (allowance, room) in [
            (reported(0.69), true),
            (reported(0.71), false),
            (rate_limited(None), true),
            (rate_limited(Some(0.2)), true),
            (rate_limited(Some(0.9)), false),
            (suzatary_services::usage::Allowance::Unknown, true),
        ] {
            assert_eq!(
                subscription_has_room(&allowance, reserve),
                room,
                "{allowance:?}"
            );
        }
    }
}

#[cfg(test)]
mod search_tests {
    use suzatary_health::health::{Reading, Register as _, SourceKey};

    use super::*;

    /// A search that fails stands in the source health with its reason until one works.
    #[test]
    fn a_failed_search_stands_in_the_health_until_a_search_works() {
        let dir = suzatary_testkit::scratch("search-health");
        let heartbeat = dir.path().join("heartbeat");
        let answering = |results: &serde_json::Value| {
            let found = serde_json::json!({ "tool_use_result": { "results": results } });
            let done = serde_json::json!({
                "type": "result", "subtype": "success", "is_error": false, "num_turns": 2,
                "duration_ms": 5, "session_id": "00000000-0000-4000-8000-000000000001",
                "result": "",
            });
            let script = suzatary_testkit::fake_program(
                dir.path(),
                "claude",
                &format!("#!/bin/sh\ncat > /dev/null\ncat <<'END'\n{found}\n{done}\nEND\n"),
            );
            let cli = ClaudeCli::new("a-model", Fence::at("/nonexistent/fence.json"))
                .with_binary(script.display().to_string());
            Searching::over(cli, &heartbeat)
        };
        let query = SearchQuery::try_from("deposit rules".to_owned()).expect("a query");
        let standing = || {
            suzatary_io_local::source_health::beside(&heartbeat)
                .healths()
                .expect("the register reads")
                .reading(&SourceKey::Search)
        };

        let failed = answering(&serde_json::json!(["Web search error: unavailable"]));
        failed.search(&query).expect_err("no search ran");
        let Some(Reading::Failing { words, .. }) = standing() else {
            panic!("the failure stands");
        };
        assert!(words.contains("Web search error: unavailable"), "{words}");

        let works = answering(&serde_json::json!([{ "content": [] }]));
        assert_eq!(works.search(&query).expect("a search"), "no results");
        assert!(matches!(standing(), Some(Reading::Ok { .. })));
    }
}

#[cfg(test)]
mod grant_tests {
    use suzatary_base::capability::Secret;
    use suzatary_connect::secrets::Secrets as _;
    use suzatary_io_access::secrets::{Resolves, SecretError};
    use suzatary_mail::mail::account::MailAccount;

    use super::*;

    struct Held;

    impl suzatary_plugin::Keeps for Held {
        fn keep(&self, _: suzatary_plugin::Rotated) -> Result<(), SecretError> {
            Ok(())
        }
    }

    impl Resolves for Held {
        fn get(&self, _: &str, _: &str) -> Result<Option<Secret>, SecretError> {
            Ok(Some(Secret::new("a grant".to_owned())))
        }
    }

    /// A connection writes a plugin's table while the server runs, and the grant is read from it.
    #[test]
    fn a_table_written_while_the_server_runs_is_read() {
        let dir = suzatary_testkit::scratch("live-tables");
        let path = dir.path().join("instance.toml");
        std::fs::write(&path, format!("{INSTANCE}[[mail.accounts]]\n{ACCOUNT}"))
            .expect("an instance file");
        let reads = Declared {
            secrets: suzatary_io_access::secrets::Secretspec::new(dir.path().join("spec.toml")),
            configuration: InstanceEdits::new(
                path.clone(),
                suzatary_services::plugin::Release::default(),
            ),
            effects: suzatary_plugin::Effects {
                http: Arc::new(suzatary_io_access::http::Scripted::answering(Vec::new())),
                secrets: Arc::new(Held),
                wall: suzatary_plugin::Wall::System,
            },
            asking: "a test",
        };
        let account: MailAccount = toml::from_str(ACCOUNT).expect("an account");
        assert!(!reads.mail_grants(&account).account.held);

        std::fs::write(
            &path,
            format!("{INSTANCE}[[mail.accounts]]\n{ACCOUNT}{GMAIL}"),
        )
        .expect("the table");

        assert!(reads.mail_grants(&account).account.held);
    }

    const INSTANCE: &str = r#"# Ada's box, a scratch copy.
repo = "/tmp/suzatary-live-tables"
data = "/tmp/suzatary-live-tables"

[signatures]
root = "836884e1723c7b17f8b87e76a0272f012de6cff08f134eb9dcdb2670695b1818"

[[chains]]
name = "life"
events = "events"
untrusted = []
actors = ["ada", "triage"]
owner = "ada"

[web]
viewers = ["ada@example.com"]
app_url = "https://example.test"

[web.act_as]
"ada@example.com" = "ada"

[web.serving]
host = "127.0.0.1"
port = 8787
tls_dir = "/var/lib/suzatary/tls"
dist = "web/dist"
briefings = "briefings"

[mail]
root = "Mail"
state = "state.json"
notmuch = "notmuch"
mbsyncrc = "mbsyncrc"
last_sync = "/tmp/suzatary-live-tables-last-sync.json"
heartbeat = ".local/state/triage-heartbeat"

"#;

    const ACCOUNT: &str = r#"email = "ada@example.test"
subdir = "ada"
sync = "plugin"
plugin = "gmail"
inbox_folders = ["INBOX"]
"#;

    const GMAIL: &str = r#"
[[plugins]]
name = "gmail"
from = "data:plugins/gmail"
component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
origins = ["https://gmail.googleapis.com"]

[[plugins.grants]]
name = "PLUGIN_GMAIL_ACCOUNT"
purpose = ["read"]
parts = ["mail"]
origin = "https://gmail.googleapis.com"
paths = ["/gmail/v1/"]
[plugins.grants.flow]
kind = "auth-code"
authorize = "https://auth.example.test/authorize"
token = "https://auth.example.test/token"
client-id = "PLUGIN_GMAIL_CLIENT_ID"
client-secret = "PLUGIN_GMAIL_CLIENT_SECRET"
parts = [{ name = "mail", sentence = "its mail", scopes = ["mail.read"] }]
"#;
}
