//! What is connected, by group: the Settings page's one reading.
//!
//! A join-semilattice on (group, line) ([`Overview::join`] is union); a line's secret names
//! become labels ([`Help::label`]) and its cards references, so a key name reaches no reader.

use std::collections::{BTreeMap, BTreeSet};
use suzatary_health::health::Label;
use suzatary_health::health::Reading;
use suzatary_health::health::Remedy;
use suzatary_inbox::secretary::slot_consent::SlotConsent;
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_mail::mail::address::EmailAddress;

use crate::wire::cards as wire;
use suzatary_connect::connect::{self, Checked, Connection, Group, Key, Standing};
use suzatary_connect::deployment::Deployment;
use suzatary_connect::secrets::{MailCredential, MailGrants, SecretState};
use suzatary_connect::settings::Help;
use suzatary_connect::settings::Settables;
use suzatary_connect::settings::remote::Pushed;
use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::{CredentialName, PluginName};
use suzatary_health::health::{Health, Healths};
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_mail::mail::account::Roster;
use suzatary_mail::mail::slot::Slot as MailSlot;
use suzatary_services::plugin::FCM;
use suzatary_services::plugin::Release;
use suzatary_services::plugin::{Does, Manifest, Role};

/// What an open card asks.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Need {
    /// An account's authorization-code sign-in, by its grant and its address: one address may
    /// sign in to its mail and to its calendar. No draft stands in for it.
    AccountSignIn(String, String),
    /// A Microsoft account's consent for one slot, each a grant of its own.
    Consent(MailSlot, String),
    /// A secret, by its stored name, which never leaves.
    Secret(String),
    /// The subscription model's sign-in.
    SignIn,
    /// The code an open sign-in waits for.
    SignInCode,
    Removal(Key),
    /// Letting a plugin reach its link's origin.
    Grant(PluginName),
}

/// One open Inbox card.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Asking {
    pub need: Need,
    /// First asked, ISO 8601 UTC; the earliest per need is drawn.
    pub at: String,
    /// Its `proposal:<conversation>/<n>`.
    pub card: String,
}

impl Asking {
    /// The waiting connection cards, a removal keyed as `release` words its connection.
    #[must_use]
    pub fn open(inbox: &suzatary_inbox::secretary::inbox::Fold, release: &Release) -> Vec<Self> {
        inbox
            .objects()
            .filter(|object| object.reading.open())
            .filter_map(|object| {
                let need = match &object.asked.proposal {
                    Proposal::Act(Act::Consent(SlotConsent { slot, account })) => {
                        Need::Consent(*slot, account.to_string())
                    }
                    Proposal::Act(Act::AuthCode { grant, account }) => {
                        Need::AccountSignIn(grant.clone(), account.to_string())
                    }
                    Proposal::Act(Act::Secret { name, .. }) => Need::Secret(name.clone()),
                    Proposal::Act(Act::SignIn { .. }) => Need::SignIn,
                    Proposal::Act(Act::SignInCode { .. }) => Need::SignInCode,
                    Proposal::Act(Act::Disconnect { connection }) => {
                        Need::Removal(connection.worded(release).key())
                    }
                    Proposal::Act(Act::Grant { plugin, .. }) => Need::Grant(plugin.clone()),
                    // No line draws these.
                    Proposal::Act(
                        Act::Connect { .. }
                        | Act::UnlockStore { .. }
                        | Act::Web { .. }
                        | Act::Patch { .. }
                        | Act::DriveRead { .. }
                        | Act::CodingSession { .. }
                        | Act::Device(_)
                        | Act::Erase { .. }
                        | Act::Retract { .. }
                        | Act::Afresh { .. }
                        | Act::CalendarEvent(_)
                        | Act::Noise { .. }
                        | Act::Restore { .. },
                    )
                    | Proposal::Email(_)
                    | Proposal::Forward(_)
                    | Proposal::Changes(_)
                    | Proposal::Remember { .. }
                    | Proposal::Decide(_) => return None,
                };
                Some(Self {
                    need,
                    at: object.at.isoformat(),
                    card: object.asked.asked.to_string(),
                })
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
    Repository,
    Account(String),
    Credential(PluginName, String),
    Plugin(PluginName),
    Drive,
    Search,
    Sender,
    Job(String),
    Routine,
    Build,
    /// A device that holds answers it could not hand over, by its key.
    Device(String),
    /// A device whose phone app said why it gets no notifications, by its key.
    Phone(String),
    /// A stored secret no other line reads, by its handle.
    Secret(String),
}

impl Slot {
    /// Its print, unique in its group and never a secret's name.
    fn key(&self) -> String {
        match self {
            Self::Repository => "repository".to_owned(),
            Self::Account(email) => format!("account:{email}"),
            Self::Credential(plugin, label) => {
                format!("{}{plugin}/{label}", wire::OverviewLine::CREDENTIAL)
            }
            Self::Plugin(plugin) => format!("plugin:{plugin}"),
            Self::Drive => "drive".to_owned(),
            Self::Search => "search".to_owned(),
            Self::Sender => "sender".to_owned(),
            Self::Job(label) => format!("job:{label}"),
            Self::Routine => "routine".to_owned(),
            Self::Build => "build".to_owned(),
            Self::Device(key) => format!("device:{key}"),
            Self::Phone(key) => format!("{}{key}", wire::OverviewLine::PHONE),
            Self::Secret(handle) => format!("secret:{handle}"),
        }
    }
}

/// A plugin's cache-tier store.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Store {
    /// The calendar's schema.
    Calendar,
    /// Not begun, or a schema the page says nothing of.
    #[default]
    Other,
    Unreadable(String),
}

/// Where the data is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Storage {
    /// The data repository.
    pub root: String,
    pub pushed: Pushed,
}

/// What the instance declares.
#[derive(Clone, Copy)]
pub struct Declared<'a> {
    /// The chains and `[coding]`.
    pub deployment: &'a Deployment,
    pub settables: &'a Settables,
    pub accounts: &'a Roster,
    /// Each model job, in page order.
    pub jobs: &'a [ModelJob],
    /// `[[plugins]]`.
    pub plugins: &'a [Manifest],
    /// `[secretary] drive_allow`.
    pub drive: &'a [suzatary_base::drive_path::DrivePath],
    /// `[notify] fcm_sender`.
    pub sender: Option<&'a suzatary_base::sender::Sender>,
    pub storage: &'a Storage,
    pub build: &'a Build,
    /// How a command is spelled at a terminal.
    pub reach: &'a connect::Reach,
    /// The bundles the release ships, whose setups name their secrets.
    pub release: &'a Release,
}

/// `GET /api/about` without prices, so a function of the chain alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    /// The version, or `dev`.
    pub version: String,
    /// The build's revision, or `dev`.
    pub revision: String,
    /// Each completed todo's title, or its id.
    pub completed: Vec<String>,
}

impl Build {
    #[must_use]
    pub fn of(about: &wire::AboutPayload) -> Self {
        Self {
            version: about.version.clone(),
            revision: about.build.clone(),
            completed: about
                .completes
                .iter()
                .map(|c| c.held.as_ref().map_or(&c.todo, |held| &held.title).clone())
                .collect(),
        }
    }
}

/// One job the deployment runs a model for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelJob {
    /// The owner's name for the job.
    pub label: String,
    /// What it runs.
    pub detail: String,
    pub calls: Calls,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Calls {
    /// Calls are recorded under `key`.
    Recorded {
        /// The model's name, as [`suzatary_conversations::secretary::model::Model::name`] spells it.
        key: String,
        credential: String,
    },
    Unrecorded,
}

/// The secret store's answers, asked once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    secrets: BTreeMap<String, SecretState>,
    grants: BTreeMap<String, MailGrants>,
}

impl Asked {
    /// Asks the store once per name and grant; a locked one is waited on once.
    #[must_use]
    pub fn of(
        secrets: &dyn suzatary_connect::secrets::Secrets,
        settables: &Settables,
        accounts: &Roster,
        plugins: &[Manifest],
    ) -> Self {
        let snapshot = suzatary_connect::secrets::Snapshot::read(secrets, settables.iter());
        Self {
            secrets: settables
                .iter()
                .map(|settable| (settable.name().to_owned(), snapshot.state(&settable)))
                .collect(),
            grants: (accounts.accounts().iter())
                .map(|account| (account.email.to_string(), secrets.mail_grants(account)))
                .chain(plugins.iter().filter_map(|table| {
                    let email = table.account()?.address();
                    let signs = connect::Fragment::account_entry(table.name(), email, &[]);
                    Some((own_grants(table, email), secrets.mail_grants(&signs)))
                }))
                .collect(),
        }
    }

    #[must_use]
    pub fn observed<'a>(&'a self, registers: Registers<'a>) -> Observed<'a> {
        Observed {
            secrets: &self.secrets,
            grants: &self.grants,
            registers,
        }
    }
}

/// The key of the grants of `table`, which is signed in to `email` and reads no mail.
fn own_grants(table: &Manifest, email: &EmailAddress) -> String {
    format!("{email} {}", table.name())
}

/// What the stores say now; an unknown name is never stored.
#[derive(Debug, Clone, Copy)]
pub struct Observed<'a> {
    pub secrets: &'a BTreeMap<String, SecretState>,
    /// Each account's grants, by address, and by `own_grants` for a table with its own account.
    pub grants: &'a BTreeMap<String, MailGrants>,
    pub registers: Registers<'a>,
}

impl Observed<'_> {
    /// What the last use of `source` came to.
    fn read(&self, source: &SourceKey) -> (Checked, Standing) {
        let health = self.registers.health.health(source);
        (
            Checked::of(health),
            Standing::of_use(source, health.map(Health::reading)),
        )
    }

    fn secret(&self, name: &str, release: &Release) -> Standing {
        Standing::of_secret(
            Help::label(name, release),
            self.secrets
                .get(name)
                .copied()
                .unwrap_or(SecretState::Missing),
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Registers<'a> {
    pub health: &'a Healths<SourceKey>,
    /// Each model's calls, by its name.
    pub answered: &'a Healths<String>,
    pub plugins: &'a BTreeMap<PluginName, Store>,
    /// The data repository's pushes, if it has an upstream.
    pub pushes: Option<&'a suzatary_health::health::Health>,
    /// Every registered phone.
    pub phones: &'a [wire::Phone],
    /// What each device's phone app last said, by the device's key.
    pub words: &'a BTreeMap<String, wire::PhoneWord>,
}

/// The tables' connections, as observed.
struct Connected<'a> {
    declared: &'a connect::Declared,
    connections: &'a BTreeMap<Key, Connection>,
    observed: &'a Observed<'a>,
    reach: &'a connect::Reach,
}

impl Connected<'_> {
    fn connection(&self, group: Group, name: &str) -> Option<&Connection> {
        self.connections.get(&Key {
            group,
            name: name.to_owned(),
        })
    }

    fn of(&self, connection: &Connection, checked: Checked) -> Standing {
        let secret = |name: &str| {
            self.observed
                .secrets
                .get(name)
                .copied()
                .unwrap_or(SecretState::Missing)
        };
        let grants = |bundle: Option<&PluginName>, email: &EmailAddress| {
            let alone = bundle
                .and_then(|bundle| self.declared.signed_in(bundle, email))
                .filter(|table| table.account().is_some());
            let key = alone.map_or_else(|| email.to_string(), |table| own_grants(table, email));
            self.observed.grants.get(&key).cloned().unwrap_or_default()
        };
        connection.standing(&connect::Seen {
            secret: &secret,
            grants: &grants,
            checked,
            reach: self.reach,
        })
    }

    /// Where a connection stands, in place if the tables hold none.
    fn standing(&self, group: Group, name: &str, checked: Checked) -> Standing {
        self.connection(group, name)
            .map_or(Standing::Kept, |connection| self.of(connection, checked))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Line {
    label: String,
    detail: Option<String>,
    standing: Standing,
    needs: BTreeSet<Need>,
    /// Replaceable stored secrets: label and handle.
    replaces: BTreeSet<(String, String)>,
}

/// What is connected: the free join-semilattice on (group, line).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overview(BTreeMap<(Group, Slot), Line>);

impl Overview {
    fn line(group: Group, slot: Slot, line: Line) -> Self {
        Self(BTreeMap::from([((group, slot), line)]))
    }

    /// The union, the greater of a shared line, so the join is commutative.
    #[must_use]
    pub fn join(mut self, other: Self) -> Self {
        for (at, line) in other.0 {
            match self.0.entry(at) {
                std::collections::btree_map::Entry::Vacant(vacant) => {
                    vacant.insert(line);
                }
                std::collections::btree_map::Entry::Occupied(mut held) => {
                    if line > *held.get() {
                        held.insert(line);
                    }
                }
            }
        }
        self
    }

    /// One card per need, the earliest asked.
    fn drawn(asking: &[Asking]) -> BTreeMap<&Need, &str> {
        let mut earliest: BTreeMap<&Need, &Asking> = BTreeMap::new();
        for card in asking {
            earliest
                .entry(&card.need)
                .and_modify(|held| *held = (*held).min(card))
                .or_insert(card);
        }
        earliest
            .into_iter()
            .map(|(need, card)| (need, card.card.as_str()))
            .collect()
    }

    /// Every group, names in words; each need's card on its first line, a partition.
    #[must_use]
    pub fn wire(
        self,
        names: &[&str],
        release: &Release,
        asking: &[Asking],
        ask: String,
        offers: Vec<wire::Offer>,
        push: wire::Push,
    ) -> wire::Overview {
        let worded = Words::of(names, release);
        let mut cards = Self::drawn(asking);
        let mut lines: BTreeMap<Group, Vec<wire::OverviewLine>> = BTreeMap::new();
        for ((group, slot), line) in self.0 {
            let placed = line
                .needs
                .iter()
                .filter_map(|need| cards.remove(need).map(str::to_owned))
                .collect();
            lines
                .entry(group)
                .or_default()
                .push(worded.line(slot.key(), line, placed));
        }
        wire::Overview {
            groups: Group::ALL
                .into_iter()
                .map(|group| wire::OverviewGroup {
                    group,
                    lines: lines.remove(&group).unwrap_or_default(),
                })
                .collect(),
            ask,
            offers,
            push,
        }
    }
}

/// Secret names with labels, longest first so none is replaced inside a longer one.
struct Words(Vec<(String, String)>);

impl Words {
    fn of(names: &[&str], release: &Release) -> Self {
        let mut pairs: Vec<(String, String)> = names
            .iter()
            .map(|name| ((*name).to_owned(), Help::label(name, release)))
            .collect();
        pairs.sort_by(|(a, _), (b, _)| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        Self(pairs)
    }

    fn say(&self, text: &str) -> String {
        self.0.iter().fold(text.to_owned(), |text, (name, label)| {
            text.replace(name, label)
        })
    }

    fn line(&self, key: String, line: Line, cards: Vec<String>) -> wire::OverviewLine {
        wire::OverviewLine {
            key,
            label: self.say(&line.label),
            detail: line.detail.map(|detail| self.say(&detail)),
            standing: match line.standing {
                Standing::Failing {
                    since,
                    class,
                    words,
                    at,
                } => Standing::Failing {
                    since,
                    class,
                    words: self.say(&words),
                    at,
                },
                Standing::Unreadable { words } => Standing::Unreadable {
                    words: self.say(&words),
                },
                Standing::Missing { what } => Standing::Missing {
                    what: what.iter().map(|what| self.say(what)).collect(),
                },
                other => other,
            },
            cards,
            replaces: line
                .replaces
                .into_iter()
                .map(|(label, handle)| wire::Replace { label, handle })
                .collect(),
        }
    }
}

#[must_use]
pub fn overview(declared: &Declared<'_>, observed: &Observed<'_>) -> Overview {
    let tables = connect::Declared {
        accounts: declared.accounts.clone(),
        plugins: declared.plugins.to_vec(),
        drive: declared.drive.to_vec(),
        sender: declared.sender.cloned(),
        release: declared.release.clone(),
    };
    let connections = tables.connections();
    let connected = Connected {
        declared: &tables,
        connections: &connections,
        observed,
        reach: declared.reach,
    };
    [
        storage(declared, observed, &connected),
        mail(declared, observed, &connected),
        plugins(declared, observed, &connected),
        drive(declared, observed, &connected),
        notifications(declared),
        models(declared, observed),
        coding(declared, observed),
        this_box(declared),
        troubles(observed),
        unnotified(declared, observed),
    ]
    .into_iter()
    .fold(Overview::default(), Overview::join)
    .replacing(declared, observed)
}

impl Overview {
    /// Places each Secret-card secret on the lines reading it, else alone.
    fn replacing(mut self, declared: &Declared<'_>, observed: &Observed<'_>) -> Self {
        let carded: Vec<suzatary_connect::settings::Settable> = declared
            .settables
            .declarations()
            .filter(|(_, by)| {
                by.iter()
                    .any(|by| by.by_a_secret_card() && by.in_use(&declared.storage.pushed))
            })
            .map(|(name, _)| name)
            .collect();
        let read: BTreeSet<&str> = self
            .0
            .values()
            .flat_map(|line| &line.needs)
            .filter_map(|need| match need {
                Need::Secret(name) => Some(name.as_str()),
                Need::AccountSignIn(..)
                | Need::Consent(..)
                | Need::SignIn
                | Need::SignInCode
                | Need::Removal(_)
                | Need::Grant(_) => None,
            })
            .collect();
        let alone: Vec<Overview> = carded
            .iter()
            .filter(|name| !read.contains(name.name()))
            .map(|name| {
                Overview::line(
                    Group::Box,
                    Slot::Secret(name.handle()),
                    needing(
                        line(
                            suzatary_base::spelling::capitalised(&Help::label(
                                name.name(),
                                declared.release,
                            )),
                            None,
                            observed.secret(name.name(), declared.release),
                        ),
                        [secret(name.name())],
                    ),
                )
            })
            .collect();
        self = alone.into_iter().fold(self, Overview::join);
        for line in self.0.values_mut() {
            line.replaces = carded
                .iter()
                .filter(|name| line.needs.contains(&secret(name.name())))
                .filter(|name| observed.secrets.get(name.name()) == Some(&SecretState::Set))
                .map(|name| (Help::label(name.name(), declared.release), name.handle()))
                .collect();
        }
        self
    }
}

fn line(label: impl Into<String>, detail: Option<String>, standing: Standing) -> Line {
    Line {
        label: label.into(),
        detail,
        standing,
        needs: BTreeSet::new(),
        replaces: BTreeSet::new(),
    }
}

fn needing(mut line: Line, needs: impl IntoIterator<Item = Need>) -> Line {
    line.needs.extend(needs);
    line
}

fn removal(group: Group, name: &str) -> Need {
    Need::Removal(Key {
        group,
        name: name.to_owned(),
    })
}

fn secret(name: &str) -> Need {
    Need::Secret(name.to_owned())
}

fn storage(
    declared: &Declared<'_>,
    observed: &Observed<'_>,
    connected: &Connected<'_>,
) -> Overview {
    let storage = declared.storage;
    let chains = declared.deployment.chains.names();
    let as_read = || {
        Standing::of_health(
            observed
                .registers
                .pushes
                .map(suzatary_health::health::Health::reading),
        )
    };
    let (pushed, standing) = match &storage.pushed {
        Pushed::To(remote) => (format!(" and pushed to {}", remote.as_str()), as_read()),
        Pushed::Folder(_) => (" and pushed to a folder on this box".to_owned(), as_read()),
        Pushed::Nowhere => (
            " and pushed nowhere".to_owned(),
            connected.standing(
                Group::Storage,
                "data",
                Checked::of(observed.registers.pushes),
            ),
        ),
        Pushed::Unread(why) => (
            String::new(),
            Standing::Unreadable {
                words: format!("where it is pushed could not be read: {why}"),
            },
        ),
    };
    Overview::line(
        Group::Storage,
        Slot::Repository,
        line(
            "Data repository",
            Some(format!(
                "Kept on this box{pushed}; it holds the {} {}.",
                suzatary_base::spelling::plural(chains.len(), "chain", "chains"),
                suzatary_base::spelling::listed(&chains)
            )),
            standing,
        ),
    )
}

fn mail(declared: &Declared<'_>, observed: &Observed<'_>, connected: &Connected<'_>) -> Overview {
    (declared.accounts.accounts().iter())
        .map(|account| {
            let detail = match MailCredential::of(account) {
                MailCredential::Bridge => "Proton, through the local Bridge.".to_owned(),
                MailCredential::Plugin => "Read with the account's own sign-in.".to_owned(),
            };
            let (checked, read) = observed.read(&SourceKey::Mail(account.email.clone()));
            Overview::line(
                Group::Mail,
                Slot::Account(account.email.to_string()),
                needing(
                    line(
                        account.email.as_str(),
                        Some(detail),
                        connected
                            .standing(Group::Mail, account.email.as_str(), checked)
                            .join(read),
                    ),
                    (account.plugin())
                        .and_then(|by| {
                            let table = declared.plugins.iter();
                            let mut table = table.filter(|t| t.name().as_str() == by.plugin);
                            table.find_map(|t| sign_in(t, account.email.as_str()))
                        })
                        .into_iter()
                        .chain(
                            MailSlot::ALL
                                .map(|slot| Need::Consent(slot, account.email.to_string())),
                        )
                        .chain([removal(Group::Mail, account.email.as_str())]),
                ),
            )
        })
        .fold(Overview::default(), Overview::join)
}

/// One line to draw of a `[[plugins]]` table: of one credential, or of the table itself where it
/// has none.
struct Drawn<'a> {
    table: &'a Manifest,
    role: Role,
    /// Its bundle's own words, `None` where they are not in hand.
    does: Option<&'a Does>,
    /// The mail account whose grant it uses.
    account: Option<AccountEmail>,
    credential: Option<&'a CredentialName>,
}

impl<'a> Drawn<'a> {
    /// The lines of `table`. The Mail group draws a reader's account, and its health is the
    /// account's, so a reader has a line per credential alone.
    fn of(table: &'a Manifest, declared: &Declared<'a>) -> Vec<Self> {
        let role = Role::of(table, declared.accounts, declared.release);
        let account = table.account().cloned().or_else(|| {
            (declared.plugins.iter())
                .filter(|mail| mail.allowed().shares_a_grant(table.allowed()))
                .find_map(
                    |mail| match Role::reading(mail.name(), declared.accounts)? {
                        Role::Reader(email) => Some(email),
                        Role::Source | Role::Sink | Role::Unread => None,
                    },
                )
        });
        let mut credentials: Vec<_> = table.allowed().credentials().map(Some).collect();
        if credentials.is_empty() {
            match role {
                Role::Reader(_) => {}
                Role::Source | Role::Sink | Role::Unread => credentials.push(None),
            }
        }
        credentials
            .into_iter()
            .map(|credential| Self {
                table,
                role: role.clone(),
                does: declared.release.does(table.pin()),
                account: account.clone(),
                credential,
            })
            .collect()
    }

    /// What it does for the person, in its bundle's words. Its label stands where they ask for it,
    /// and after them where the table has several lines, uses an account's grant or has another
    /// name than its bundle, since another table may then have the same words.
    fn called(&self) -> String {
        let several = self.table.allowed().credentials().count() > 1;
        let credential = (self.credential).map(|credential| Label::read(credential.label()));
        let Some(does) = self.does else {
            let used = self.by_use();
            return match credential.filter(|_| several) {
                Some(label) => format!("{used} ({label})"),
                None => used,
            };
        };
        let table = self.table.name().as_str();
        let renamed = table != self.table.pin().from.bundle().as_str();
        let account = self.account.as_ref().map(ToString::to_string);
        let label = match (credential, account) {
            (Some(label), _) if renamed => Some(format!("{label}, {table}")),
            (Some(label), _) => Some(label),
            (None, Some(account)) => Some(account),
            (None, None) => renamed.then(|| table.to_owned()),
        };
        match (label, does.alone()) {
            (Some(_), Some(words)) if self.credential.is_some() && !several && !renamed => {
                words.to_owned()
            }
            (Some(label), _) => does.labelled(&label),
            (None, Some(words)) => words.to_owned(),
            (None, None) => self.by_use(),
        }
    }

    /// How it is used, and its table's name.
    fn by_use(&self) -> String {
        let table = self.table.name();
        match self.role {
            Role::Sink => format!("Sending through {table}"),
            Role::Reader(_) | Role::Source | Role::Unread => format!("Reading from {table}"),
        }
    }
}

/// Lines per plugin credential; an unreadable store says so on each.
fn plugins(
    declared: &Declared<'_>,
    observed: &Observed<'_>,
    connected: &Connected<'_>,
) -> Overview {
    (declared.plugins.iter())
        .flat_map(|table| Drawn::of(table, declared))
        .map(|line| match line.table.account() {
            Some(account) => own_sign_in(&line, account.as_str(), observed, connected),
            None => plugin(&line, declared, observed),
        })
        .fold(Overview::default(), Overview::join)
}

/// The sign-in of `account` to the authorization-code grant `table` declares, if it declares one.
fn sign_in(table: &Manifest, account: &str) -> Option<Need> {
    let (grant, _) = table.allowed().auth_code_grant()?;
    Some(Need::AccountSignIn(
        grant.name().to_string(),
        account.to_owned(),
    ))
}

/// The line of a table signed in to its own `account`: its sign-in and its removal are on it.
fn own_sign_in(
    drawn: &Drawn<'_>,
    account: &str,
    observed: &Observed<'_>,
    connected: &Connected<'_>,
) -> Overview {
    let name = drawn.table.name();
    let (checked, read) = (drawn.role.key(name)).map_or_else(
        || (Checked::Never, Standing::Unobserved),
        |source| observed.read(&source),
    );
    Overview::line(
        Group::Calendar,
        Slot::Plugin(name.clone()),
        needing(
            line(
                drawn.called(),
                None,
                connected
                    .standing(Group::Calendar, account, checked)
                    .join(read),
            ),
            (sign_in(drawn.table, account).into_iter()).chain([removal(Group::Calendar, account)]),
        ),
    )
}

fn plugin(drawn: &Drawn<'_>, declared: &Declared<'_>, observed: &Observed<'_>) -> Overview {
    let called = drawn.called();
    let name = drawn.table.name();
    let (group, store) = match (observed.registers.plugins.get(name).cloned()).unwrap_or_default() {
        Store::Calendar => (Group::Calendar, Standing::Kept),
        Store::Other => (Group::Plugins, Standing::Kept),
        Store::Unreadable(why) => (
            Group::Plugins,
            Standing::Unreadable {
                words: format!("its store could not be read: {why}"),
            },
        ),
    };
    let standing_of = |source: Option<SourceKey>| {
        source.map_or(Standing::Unobserved, |source| observed.read(&source).1)
    };
    let Some(credential) = drawn.credential else {
        let standing = standing_of(drawn.role.key(name)).join(store);
        return Overview::line(
            group,
            Slot::Plugin(name.clone()),
            line(called, None, standing),
        );
    };
    let standing = observed
        .secret(credential.as_str(), declared.release)
        .join(standing_of(
            drawn.role.key_of(drawn.table.allowed(), credential),
        ))
        .join(store);
    // Only a link not yet stored was refused for its origin.
    let grant = (observed.secrets.get(credential.as_str()) != Some(&SecretState::Set))
        .then(|| Need::Grant(name.clone()));
    let removed = Label::of_suffix(credential.label())
        .map(|label| removal(Group::Calendar, label.as_str()))
        .ok();
    Overview::line(
        group,
        Slot::Credential(name.clone(), credential.label().to_lowercase()),
        needing(
            line(called, None, standing),
            [secret(credential.as_str())]
                .into_iter()
                .chain(grant)
                .chain(removed),
        ),
    )
}

/// The Drive's line; a failure no sign-in mends replaces the step.
fn drive(declared: &Declared<'_>, observed: &Observed<'_>, connected: &Connected<'_>) -> Overview {
    if declared.drive.is_empty() {
        return Overview::default();
    }
    let probed = observed.registers.health.health(&SourceKey::Drive);
    let reading = probed.map(suzatary_health::health::Health::reading);
    // A lapsed sign-in is the terminal step again.
    let steps = match &reading {
        None | Some(Reading::Ok { .. }) => Some(Checked::of(probed)),
        Some(Reading::Failing { class, .. }) => match class.remedy() {
            Remedy::Auth => Some(Checked::Never),
            Remedy::Secret | Remedy::Retry | Remedy::Administrator => None,
        },
    };
    let as_probed = Standing::of_health(reading);
    let standing = match steps {
        Some(checked) => declared
            .drive
            .iter()
            .map(|folder| connected.standing(Group::Drive, &folder.to_string(), checked))
            .fold(as_probed, Standing::join),
        None => as_probed,
    };
    let folders = declared
        .drive
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    Overview::line(
        Group::Drive,
        Slot::Drive,
        line(
            "Proton Drive",
            Some(format!("The secretary may read {folders}.")),
            standing,
        ),
    )
}

/// The `fcm` plugin, the sender and the plugin's key, in the order a person sets them up.
#[must_use]
pub fn push(declared: &Declared<'_>, observed: &Observed<'_>) -> wire::Push {
    let Some(fcm) = declared
        .plugins
        .iter()
        .find(|manifest| manifest.name().as_str() == FCM)
    else {
        return wire::Push::NoPlugin;
    };
    if declared.sender.is_none() {
        return wire::Push::NoSender;
    }
    let keyed = fcm
        .allowed()
        .credentials()
        .all(|key| observed.secrets.get(key.as_str()) == Some(&SecretState::Set));
    if !keyed {
        return wire::Push::NoKey;
    }
    wire::Push::Sends {
        phones: observed.registers.phones.to_vec(),
    }
}

/// The Firebase sender's line. Nothing is read from it, so it stands as kept.
fn notifications(declared: &Declared<'_>) -> Overview {
    declared.sender.map_or_else(Overview::default, |sender| {
        Overview::line(
            Group::Notifications,
            Slot::Sender,
            line(
                "Firebase sender",
                Some(format!(
                    "The Android app registers with project {}.",
                    sender.as_str()
                )),
                Standing::Kept,
            ),
        )
    })
}

fn models(declared: &Declared<'_>, observed: &Observed<'_>) -> Overview {
    declared
        .jobs
        .iter()
        .map(|job| {
            let (standing, needs) = match &job.calls {
                // Calls outrank the key: the model may hold its own sign-in.
                Calls::Recorded { key, credential } => (
                    match suzatary_health::health::reading_of(observed.registers.answered, key) {
                        Some(reading) => Standing::of_calls(Some(reading)),
                        None => observed
                            .secret(credential, declared.release)
                            .join(Standing::Unobserved),
                    },
                    vec![secret(credential), Need::SignIn, Need::SignInCode],
                ),
                Calls::Unrecorded => (Standing::Kept, Vec::new()),
            };
            Overview::line(
                Group::Models,
                Slot::Job(job.label.clone()),
                needing(
                    line(job.label.clone(), Some(job.detail.clone()), standing),
                    needs,
                ),
            )
        })
        .fold(Overview::default(), Overview::join)
}
fn coding(declared: &Declared<'_>, observed: &Observed<'_>) -> Overview {
    declared
        .deployment
        .coding
        .as_ref()
        .map_or_else(Overview::default, |coding| {
            let token = suzatary_connect::connect::ROUTINE_TOKEN;
            Overview::line(
                Group::Coding,
                Slot::Routine,
                needing(
                    line(
                        "Coding sessions",
                        Some(format!(
                            "A tapped session fires the routine on {}.",
                            coding.repo
                        )),
                        observed.secret(token, declared.release),
                    ),
                    [secret(token)],
                ),
            )
        })
}

/// One line for a web search that fails, and one for each device whose last report says it holds
/// answers it could not hand over. Neither has a line while nothing is wrong.
fn troubles(observed: &Observed<'_>) -> Overview {
    observed
        .registers
        .health
        .readings()
        .filter_map(|(source, reading)| {
            let (slot, name) = match source {
                SourceKey::Device(key) => (
                    Slot::Device(key.as_str().to_owned()),
                    device_name(key.as_str()),
                ),
                SourceKey::Search => (Slot::Search, "Web search".to_owned()),
                SourceKey::Mail(_)
                | SourceKey::Plugin(_)
                | SourceKey::Link { .. }
                | SourceKey::Delivery(_)
                | SourceKey::Drive => return None,
            };
            match reading {
                Reading::Failing { .. } => Some(Overview::line(
                    Group::Box,
                    slot,
                    line(name, None, Standing::of_health(Some(reading))),
                )),
                Reading::Ok { .. } => None,
            }
        })
        .fold(Overview::default(), Overview::join)
}

fn device_name(key: &str) -> String {
    format!("Device {}…", key.get(..8).unwrap_or(key))
}

/// One line for each device whose phone app last said why it gets no notifications, while the box
/// sends any. A phone that gets them has no line.
fn unnotified(declared: &Declared<'_>, observed: &Observed<'_>) -> Overview {
    let wire::Push::Sends { phones } = push(declared, observed) else {
        return Overview::default();
    };
    observed
        .registers
        .words
        .iter()
        .filter_map(|(key, word)| {
            let wire::Notified::Lacks(lack) = word.app.reading(Some(key), &phones) else {
                return None;
            };
            let app = match &word.app {
                wire::PhoneApp::Spoke {
                    version: Some(version),
                    ..
                } => format!("version {version}"),
                wire::PhoneApp::Spoke { version: None, .. } => {
                    "its app is too old to say its version".to_owned()
                }
                wire::PhoneApp::Outdated | wire::PhoneApp::Browser | wire::PhoneApp::Unheard => {
                    "its app speaks another way than this box reads".to_owned()
                }
            };
            Some(Overview::line(
                Group::Notifications,
                Slot::Phone(key.clone()),
                line(
                    device_name(key),
                    Some(format!(
                        "No notifications, first said {} UTC, {app}.",
                        suzatary_base::day::instant_text(word.at)
                    )),
                    Standing::Missing {
                        what: vec![remedy(lack)],
                    },
                ),
            ))
        })
        .fold(Overview::default(), Overview::join)
}

/// What a person does about it, as it ends "Needs …".
fn remedy(lack: wire::Lack<'_>) -> String {
    match lack {
        wire::Lack::Update => "an updated app on that phone".to_owned(),
        wire::Lack::Refused => "notifications allowed in that phone's settings".to_owned(),
        wire::Lack::Awaited => {
            "the app opened again on that phone, since Google has not given it an address"
                .to_owned()
        }
        wire::Lack::Denied(e) => format!(
            "the app closed and opened again on that phone, since Google gave it no address ({e})"
        ),
        wire::Lack::Unsent(_) => {
            "its address registered: open Settings on that phone and register it".to_owned()
        }
    }
}

fn this_box(declared: &Declared<'_>) -> Overview {
    let build = declared.build;
    Overview::line(
        Group::Box,
        Slot::Build,
        line(
            format!("Suzatary {}", build.version),
            Some(format!(
                "{}{}",
                if build.revision == "dev" {
                    "A development build outside the flake.".to_owned()
                } else {
                    format!("Built from revision {}.", build.revision)
                },
                completed(&build.completed)
            )),
            Standing::Kept,
        ),
    )
}

fn completed(titles: &[String]) -> String {
    match titles {
        [] => String::new(),
        some => format!(" It completed {}.", suzatary_base::spelling::listed(some)),
    }
}

/// A calendar of two links, `PLUGIN_ICS_HOME` and `PLUGIN_ICS_WORK`: test support.
#[cfg(any(test, feature = "nothing"))]
#[must_use]
pub fn calendar() -> Manifest {
    Manifest::of_nothing("ics", &["PLUGIN_ICS_HOME", "PLUGIN_ICS_WORK"])
}

#[cfg(any(test, feature = "nothing"))]
#[path = "../../tests/support/overview_world.rs"]
pub mod world;

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeMap;

    use proptest::prelude::*;

    use super::world::{World, account, roster};
    use super::*;
    use suzatary_health::health::{Failure, Outcome};
    use suzatary_services::plugin::{
        Answer, Came, LastRun, Pin, Whence, World as Exports, delivered,
    };

    fn manifest(name: &str, links: &[&str]) -> Manifest {
        let credentials: Vec<String> = links
            .iter()
            .map(|link| format!("PLUGIN_{}_{link}", name.to_uppercase()))
            .collect();
        let credentials: Vec<&str> = credentials.iter().map(String::as_str).collect();
        Manifest::of_nothing(name, &credentials)
    }

    fn state() -> impl Strategy<Value = SecretState> {
        prop_oneof![
            Just(SecretState::Set),
            Just(SecretState::Missing),
            Just(SecretState::Locked),
            Just(SecretState::Failed),
        ]
    }

    /// The jobs a deployment may run a model for: one whose calls are recorded, one not.
    fn jobs() -> Vec<ModelJob> {
        vec![
            ModelJob {
                label: "Chat".to_owned(),
                detail: "It runs a-model.".to_owned(),
                calls: Calls::Recorded {
                    key: "a-model".to_owned(),
                    credential: suzatary_connect::settings::MODEL_TOKEN.to_owned(),
                },
            },
            ModelJob {
                label: "Compactor".to_owned(),
                detail: "Off.".to_owned(),
                calls: Calls::Unrecorded,
            },
        ]
    }

    fn exports() -> impl Strategy<Value = Exports> {
        proptest::sample::select(vec![Exports::Source, Exports::Mailbox, Exports::Sink])
    }

    /// Up to two tables, each with its links and what its store holds, by its name.
    fn tables() -> impl Strategy<Value = BTreeMap<&'static str, (Vec<&'static str>, u8, Option<u8>)>>
    {
        proptest::collection::btree_map(
            proptest::sample::select(vec!["ics", "due", "rota"]),
            (
                proptest::sample::subsequence(vec!["HOME", "WORK", "TOKEN"], 0..=3),
                0u8..4,
                proptest::option::of(0u8..4),
            ),
            0..3,
        )
    }

    fn world() -> impl Strategy<Value = World> {
        let jobs = proptest::sample::subsequence(jobs(), 0..=2);
        let accounts =
            proptest::collection::btree_map("ada(\\+[a-c])?@example\\.test", 0u8..2, 0..4);
        (
            jobs,
            accounts,
            tables(),
            any::<bool>(),
            any::<bool>(),
            proptest::collection::vec(state(), 16),
            proptest::collection::vec(any::<(bool, bool, bool, bool)>(), 4),
            proptest::collection::vec((0u8..4, 0usize..8, 1u8..10), 0..6),
            proptest::collection::vec(exports(), 3),
        )
            .prop_map(
                |(jobs, accounts, plugins, coding, drive, states, flags, cards, exports)| {
                    let manifests: Vec<Manifest> = plugins
                        .iter()
                        .map(|(name, (links, _, _))| manifest(name, links))
                        .collect();
                    let mut world = World {
                        jobs,
                        accounts: roster(
                            (accounts.iter().map(|(email, kind)| account(email, *kind))).collect(),
                        ),
                        exports: (manifests.iter().map(|table| table.name().clone()))
                            .zip(exports)
                            .collect(),
                        plugins: manifests,
                        coding,
                        drive: if drive {
                            vec!["/my-files/Docs".parse().expect("a path")]
                        } else {
                            Vec::new()
                        },
                        secrets: BTreeMap::new(),
                        grants: BTreeMap::new(),
                        failing: Vec::new(),
                        seen: BTreeMap::new(),
                        asking: Vec::new(),
                        pushed: Pushed::Nowhere,
                        links: Healths::default(),
                        pushes: None,
                        ..World::empty()
                    };
                    for plugin in world.accounts.plugins() {
                        world.plugins.push(manifest(plugin, &[]));
                    }
                    let names: Vec<String> = world
                        .settables()
                        .names()
                        .into_iter()
                        .map(str::to_owned)
                        .collect();
                    world.secrets = names
                        .iter()
                        .zip(states.iter().cycle())
                        .map(|(name, state)| (name.clone(), *state))
                        .collect();
                    for ((account, _), (imap, smtp, calendar, failing)) in
                        accounts.iter().zip(&flags)
                    {
                        world.grants.insert(
                            account.clone(),
                            MailGrants {
                                slots: [
                                    (MailSlot::Imap, *imap),
                                    (MailSlot::Smtp, *smtp),
                                    (MailSlot::Calendar, *calendar),
                                ]
                                .into_iter()
                                .filter_map(|(slot, held)| held.then_some(slot))
                                .collect(),
                                ..MailGrants::default()
                            },
                        );
                        if *failing {
                            // The words a sync says may name a secret; the page must not.
                            let said = names.first().cloned().unwrap_or_default();
                            world
                                .failing
                                .push((account.clone(), format!("{said} was refused")));
                        }
                    }
                    for (name, (links, store, said)) in plugins {
                        let (plugin, seen, fetched) = seen(name, &links, store, said);
                        world.seen.insert(plugin, seen);
                        world.links = world.links.join(&fetched);
                    }
                    let emails: Vec<String> = accounts.keys().cloned().collect();
                    world.asking = asking(&cards, &names, &emails);
                    world
                },
            )
    }

    /// The open cards `cards` picks: each a secret of `names`, an account of `emails` or the
    /// sign-in, asked on its day.
    fn asking(cards: &[(u8, usize, u8)], names: &[String], emails: &[String]) -> Vec<Asking> {
        cards
            .iter()
            .enumerate()
            .filter_map(|(n, (kind, pick, day))| {
                let need = match kind {
                    0 => Need::Secret(names.get(pick % names.len().max(1))?.clone()),
                    1 => {
                        let email = emails.get(pick % emails.len().max(1))?.clone();
                        Need::AccountSignIn("PLUGIN_MAIL_ACCOUNT".to_owned(), email)
                    }
                    2 => Need::SignIn,
                    _ => Need::SignInCode,
                };
                Some(Asking {
                    need,
                    at: format!("2026-10-0{day}T09:00:00"),
                    card: format!("proposal:c/{n}"),
                })
            })
            .collect()
    }

    /// A plugin's store and its links' health: every link last fetched as `said` picks (never,
    /// 200, 401, a refusal naming the link).
    fn seen(
        name: &str,
        links: &[&str],
        store: u8,
        said: Option<u8>,
    ) -> (PluginName, Store, Healths<SourceKey>) {
        let plugin = PluginName::parse(name).expect("a name");
        let mut fetched = Healths::default();
        for link in links {
            let credential = format!("{}{link}", plugin.credential_prefix());
            let answer = match said {
                None => continue,
                Some(0) => suzatary_services::plugin::Answer::Status(200),
                Some(1) => suzatary_services::plugin::Answer::Status(401),
                Some(2) => suzatary_services::plugin::Answer::Refused(
                    suzatary_health::health::plugin::Refusal::CredentialUnset(
                        suzatary_health::health::plugin::CredentialName::parse(
                            &plugin,
                            &credential,
                        )
                        .expect("a name"),
                    ),
                ),
                Some(_) => break,
            };
            let tried = chrono::NaiveDate::from_ymd_opt(2026, 10, 5)
                .and_then(|day| day.and_hms_opt(10, 0, 0))
                .expect("an instant");
            let run = suzatary_services::plugin::LastRun {
                at: tried,
                came: suzatary_services::plugin::Came::Learnt,
            };
            let credential =
                suzatary_health::health::plugin::CredentialName::parse(&plugin, &credential)
                    .expect("a name");
            fetched =
                fetched.join(&run.health(manifest(name, links).allowed(), &[(credential, answer)]));
        }
        let store = match store {
            0 => Store::Other,
            1 => Store::Calendar,
            _ => Store::Unreadable(format!("{} holds no schema", plugin.credential_prefix())),
        };
        (plugin, store, fetched)
    }

    fn noon() -> suzatary_health::health::Instant {
        chrono::NaiveDate::from_ymd_opt(2026, 10, 5)
            .and_then(|day| day.and_hms_opt(12, 0, 0))
            .expect("an instant")
    }

    /// `key`'s failure, in words that name it.
    fn failed(key: SourceKey) -> Healths<SourceKey> {
        let words = key.to_string();
        Healths::one(key, noon(), Outcome::Failed(Failure::Unclassified), &words)
    }

    /// A run of `table` as a source that failed, and so did each fetch of its links.
    fn read(table: &Manifest) -> Healths<SourceKey> {
        let run = LastRun {
            at: noon(),
            came: Came::Failed {
                why: "not read".to_owned(),
            },
        };
        let fetches: Vec<_> = (table.allowed().credentials())
            .map(|credential| (credential.clone(), Answer::Status(500)))
            .collect();
        run.health(table.allowed(), &fetches)
    }

    fn standing() -> impl Strategy<Value = Standing> {
        prop_oneof![
            Just(Standing::Kept),
            "2026-10-0[1-3]".prop_map(|at| Standing::Synced { at }),
            "2026-10-0[1-3]".prop_map(|at| Standing::Answered { at }),
            "2026-10-0[1-3]".prop_map(|at| Standing::Used { at }),
            Just(Standing::Unobserved),
            Just(Standing::Ready),
            Just(Standing::Locked),
            Just(Standing::StoreFailed),
            "[a-c]{1,3}".prop_map(|words| Standing::Unreadable { words }),
            (0usize..3, "[a-c]{1,3}", "[a-c]{1,3}")
                .prop_map(|(step, command, why)| { Standing::ByHand { step, command, why } }),
            (
                "2026-10-0[1-3]",
                proptest::sample::select(suzatary_health::health::Failure::ALL.to_vec()),
                "[a-c]{1,3}"
            )
                .prop_map(|(since, class, words)| Standing::Failing {
                    at: since.clone(),
                    since,
                    class,
                    words,
                }),
            proptest::collection::btree_set("[a-c]", 1..3).prop_map(|what| Standing::Missing {
                what: what.into_iter().collect()
            }),
        ]
    }

    fn lines(overview: &wire::Overview, group: Group) -> usize {
        overview
            .groups
            .iter()
            .find(|held| held.group == group)
            .map_or(0, |held| held.lines.len())
    }

    proptest! {
        /// A line's parts join as a semilattice whose identity is `Kept`.
        #[test]
        fn standing_joins_as_a_semilattice(a in standing(), b in standing(), c in standing()) {
            prop_assert_eq!(a.clone().join(b.clone()), b.clone().join(a.clone()));
            prop_assert_eq!(
                a.clone().join(b.clone()).join(c.clone()),
                a.clone().join(b.clone().join(c))
            );
            prop_assert_eq!(a.clone().join(a.clone()), a.clone());
            prop_assert_eq!(a.clone().join(Standing::Kept), a);
        }

        /// The overview is a function of the set of declarations: writing the tables in another
        /// order reads the same.
        #[test]
        fn the_overview_is_a_function_of_the_instance_and_stores(world in world(), seed in any::<u64>()) {
            let mut shuffled = world.clone();
            let turn = |n: usize| usize::try_from(seed % 7).unwrap_or(0) % n.max(1);
            let by = turn(shuffled.jobs.len());
            shuffled.jobs.rotate_left(by);
            let mut accounts = Vec::from(world.accounts.clone());
            let by = turn(accounts.len());
            accounts.rotate_left(by);
            shuffled.accounts = roster(accounts);
            shuffled.plugins.reverse();
            shuffled.asking.reverse();
            prop_assert_eq!(world.read().0, shuffled.read().0);
            prop_assert_eq!(world.wire().0, shuffled.wire().0);
        }

        /// The tables of two halves of a deployment read as the join of what each reads.
        #[test]
        fn reading_is_a_homomorphism_over_the_tables(world in world(), cut in 0usize..4) {
            let half = |keep: &dyn Fn(usize) -> bool| {
                let mut half = world.clone();
                half.accounts = roster(world.accounts.accounts().iter().enumerate().filter(|(i, _)| keep(*i)).map(|(_, a)| a.clone()).collect());
                half.plugins = world.plugins.iter().enumerate().filter(|(i, table)| match Role::reading(table.name(), &world.accounts) {
                    Some(Role::Reader(email)) => world.accounts.accounts().iter().position(|account| account.email == email).is_some_and(keep),
                    _ => keep(*i),
                }).map(|(_, p)| p.clone()).collect();
                half
            };
            let left = half(&|i| i < cut);
            let right = half(&|i| i >= cut);
            prop_assert_eq!(world.read().0, left.read().0.join(right.read().0));
        }

        /// A group nothing is connected to lists nothing, and one something is connected to
        /// lists it.
        #[test]
        fn a_group_with_nothing_connected_lists_nothing(world in world()) {
            let (page, _) = world.wire();
            let calendars = world.plugins.iter().filter(|m| world.seen.get(m.name()) == Some(&Store::Calendar)).count();
            prop_assert_eq!(lines(&page, Group::Mail), world.accounts.accounts().len());
            prop_assert_eq!(lines(&page, Group::Models), world.jobs.len());
            prop_assert_eq!(lines(&page, Group::Coding) > 0, world.coding);
            prop_assert_eq!(lines(&page, Group::Drive) > 0, !world.drive.is_empty());
            prop_assert_eq!(lines(&page, Group::Calendar) > 0, calendars > 0);
            let readers = world.plugins.iter().filter(|m| Role::reading(m.name(), &world.accounts).is_some()).count();
            prop_assert_eq!(lines(&page, Group::Plugins) > 0, world.plugins.len() > calendars + readers);
            prop_assert_eq!(lines(&page, Group::Storage), 1);
            prop_assert_eq!(lines(&page, Group::Box), 1);
        }

        /// No secret's stored name is on the wire, whatever a sync, a fetch or a store said.
        #[test]
        fn no_key_name_is_on_the_wire(world in world()) {
            let (page, names) = world.wire();
            let json = serde_json::to_string(&page).expect("serialises");
            for name in &names {
                prop_assert!(!json.contains(name.as_str()), "{} is on the wire: {}", name, json);
            }
        }

        /// A table's line says what the last use of its bundle's own kind came to, recorded as a
        /// run of the timer and as a delivery record it: a failure of the other kind is not in
        /// it, and a sink with no delivery recorded is ready.
        #[test]
        fn a_tables_line_reads_the_register_of_its_present_use(world in world(), used in any::<bool>()) {
            let mut world = world.clone();
            world.links = Healths::default();
            for state in world.secrets.values_mut() {
                *state = SecretState::Set;
            }
            world.seen.retain(|_, store| !matches!(store, Store::Unreadable(_)));
            let readers: Vec<String> = world.accounts.plugins().map(str::to_owned).collect();
            let tables: Vec<(Manifest, Exports)> = world.plugins.iter()
                .filter(|table| !readers.iter().any(|reader| reader == table.name().as_str()))
                .map(|table| (table.clone(), world.exports[table.name()]))
                .collect();
            for (table, exports) in &tables {
                if used || *exports != Exports::Source {
                    world.links = world.links.join(&read(table));
                }
                if used || *exports != Exports::Sink {
                    world.links = world.links.join(&delivered(table.name(), noon(), Err("not delivered")));
                }
            }
            let (overview, _) = world.read();
            for (table, exports) in &tables {
                let lines = overview.0.iter().filter(|((_, slot), _)| match slot {
                    Slot::Plugin(name) | Slot::Credential(name, _) => name == table.name(),
                    _ => false,
                });
                for (_, line) in lines {
                    let says = match &line.standing {
                        Standing::Failing { words, .. } if words == "not delivered" => "delivery",
                        Standing::Failing { .. } => "run",
                        Standing::Ready => "ready",
                        Standing::Unobserved => "unobserved",
                        other => return Err(TestCaseError::fail(format!("{other:?}"))),
                    };
                    let expected = match (exports, used) {
                        (Exports::Sink, true) => "delivery",
                        (Exports::Sink, false) => "ready",
                        (Exports::Source, true) => "run",
                        (Exports::Source, false) | (Exports::Mailbox, _) => "unobserved",
                    };
                    prop_assert_eq!(says, expected, "{}, {:?}", table.name(), exports);
                }
            }
        }

        /// An account's line says what its last sync came to, whatever its table grants.
        #[test]
        fn an_account_with_a_sync_never_reads_as_unchecked(world in world(), synced in any::<bool>()) {
            let mut world = world.clone();
            world.failing = Vec::new();
            let outcome = if synced { Outcome::Succeeded } else { Outcome::Failed(Failure::Unclassified) };
            world.links = world.accounts.accounts().iter()
                .map(|account| Healths::one(SourceKey::Mail(account.email.clone()), noon(), outcome, ""))
                .fold(Healths::default(), |sum, one| sum.join(&one));
            let (overview, _) = world.read();
            for account in world.accounts.accounts() {
                let line = &overview.0[&(Group::Mail, Slot::Account(account.email.to_string()))];
                prop_assert_ne!(&line.standing, &Standing::Unobserved, "{}", account.email);
            }
        }

        /// Settings is a function of the entries the tables declare: every other entry of the
        /// register, of a table's other use or of a table that is gone, changes nothing.
        #[test]
        fn an_entry_of_another_use_changes_nothing(world in world(), names in proptest::collection::vec("(ics|due|rota|gone)", 0..4)) {
            let entries = names.iter()
                .map(|name| PluginName::parse(name).expect("a name"))
                .flat_map(|name| [SourceKey::Plugin(name.clone()), SourceKey::Delivery(name)])
                .map(failed)
                .fold(world.links.clone(), |sum, one| sum.join(&one));
            let mut all = world.clone();
            all.links = entries.clone();
            let declared = world.connections().sources();
            let mut kept = world.clone();
            kept.links = entries.only(|key| declared.contains(key));
            prop_assert_eq!(all.read().0, kept.read().0);
        }

        /// Each need some line has is drawn once, by its earliest card, on the first line that
        /// needs it; a need no line has is drawn nowhere.
        #[test]
        fn each_need_is_drawn_once_on_its_first_line(world in world()) {
            let (page, _) = world.wire();
            let (overview, _) = world.read();
            let placed: Vec<(&str, &str)> = page.groups.iter()
                .flat_map(|group| group.lines.iter().flat_map(|line| line.cards.iter().map(move |card| (line.key.as_str(), card.as_str()))))
                .collect();
            let mut wanted: Vec<(String, &str)> = Vec::new();
            for ((_, slot), line) in &overview.0 {
                for need in &line.needs {
                    let earliest = world.asking.iter().filter(|card| &card.need == need).min();
                    if let Some(card) = earliest
                        && !wanted.iter().any(|(_, drawn)| *drawn == card.card)
                    {
                        wanted.push((slot.key(), card.card.as_str()));
                    }
                }
            }
            let mut placed_sorted: Vec<(String, &str)> = placed.iter().map(|(key, card)| ((*key).to_owned(), *card)).collect();
            placed_sorted.sort();
            wanted.sort();
            prop_assert_eq!(placed_sorted, wanted);
        }

    }

    /// Two lines with the same words are told apart, and words that ask for a label nobody has are
    /// not shown with the gap.
    #[test]
    fn a_line_is_called_by_what_its_bundle_does_and_what_tells_it_apart() {
        let table = |name: &str, bundle: &'static str, links: &[&str]| {
            let pin = Pin::of_nothing(Whence::Release(PluginName::known(bundle)));
            let table = Manifest::declare(name, pin, &[]).expect("a manifest");
            links.iter().fold(table, |table, link| {
                let name = format!("PLUGIN_{}_{link}", name.to_uppercase());
                table.with_link(&name).expect("a credential")
            })
        };
        let called = |table: &Manifest, does: Option<&str>, account: Option<&str>| {
            let does = does.map(|words| Does::parse(words).expect("words"));
            let links: Vec<_> = table.allowed().credentials().map(Some).collect();
            let links = if links.is_empty() { vec![None] } else { links };
            let line = |credential| Drawn {
                table,
                role: Role::Source,
                does: does.as_ref(),
                account: account.map(|email| AccountEmail::new(email).expect("an address")),
                credential,
            };
            (links.into_iter().map(line))
                .map(|line| line.called())
                .collect::<Vec<_>>()
        };
        let (your, phone) = (Some("Your {label} calendar"), Some("Notifications"));
        let ada = Some("ada@example.test");
        let one = table("ntfy", "ntfy", &["TOPIC"]);
        let another = table("ntfy2", "ntfy", &["TOPIC"]);
        let two = table("ics", "ics", &["HOME", "WORK"]);
        let bare = table("ics", "ics", &[]);
        let renamed = table("ics2", "ics", &[]);
        assert_eq!(called(&one, phone, None), ["Notifications"]);
        assert_eq!(
            called(&another, phone, None),
            ["Notifications (Topic, ntfy2)"]
        );
        assert_eq!(
            called(&two, phone, None),
            ["Notifications (Home)", "Notifications (Work)"]
        );
        assert_eq!(
            called(&two, your, None),
            ["Your Home calendar", "Your Work calendar"]
        );
        assert_eq!(
            called(&two, None, None),
            ["Reading from ics (Home)", "Reading from ics (Work)"]
        );
        assert_eq!(called(&bare, your, None), ["Reading from ics"]);
        assert_eq!(
            called(&bare, phone, ada),
            ["Notifications (ada@example.test)"]
        );
        assert_eq!(called(&bare, your, ada), ["Your ada@example.test calendar"]);
        assert_eq!(called(&renamed, phone, None), ["Notifications (ics2)"]);
    }

    /// Where the data repository is pushed is said only as read: an unread configuration asks
    /// to be looked at, never reads as "pushed nowhere".
    #[test]
    fn the_data_repository_says_where_it_is_pushed_only_as_read() {
        let said = |pushed: Pushed| {
            let (overview, _) = World {
                pushed,
                ..World::empty()
            }
            .read();
            let line = overview.0[&(Group::Storage, Slot::Repository)].clone();
            (line.detail.unwrap_or_default(), line.standing)
        };
        let remote = suzatary_connect::settings::remote::Remote::parse(
            "git@forge.example.test:ada/data.git",
        )
        .expect("a remote");
        assert_eq!(
            said(Pushed::To(remote)),
            (
                "Kept on this box and pushed to forge.example.test/ada/data; it holds the chain life."
                    .to_owned(),
                Standing::Unobserved
            )
        );
        assert_eq!(
            said(Pushed::Folder("/srv/git/data.git".to_owned())).0,
            "Kept on this box and pushed to a folder on this box; it holds the chain life."
        );
        let (detail, standing) = said(Pushed::Nowhere);
        assert_eq!(
            detail,
            "Kept on this box and pushed nowhere; it holds the chain life."
        );
        assert!(
            matches!(&standing, Standing::ByHand { command, .. } if command.contains("remote add origin")),
            "a repository pushed nowhere asks for its template's step: {standing:?}"
        );
        let (detail, standing) = said(Pushed::Unread("permission denied".to_owned()));
        assert!(!detail.contains("nowhere"), "{detail}");
        assert_eq!(
            standing,
            Standing::Unreadable {
                words: "where it is pushed could not be read: permission denied".to_owned()
            }
        );
    }
}
