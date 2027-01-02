//! The web's payloads; their TypeScript and decoders are generated ([`shape`]). A field name is
//! the name on the wire, so renaming one is a contract change.
//!
//! A type that a page reads derives `prodrome_json::FromJson` beside its `Serialize`. The reader
//! refuses an unknown arm and a missing field, a missing `Option` field included, unless the field
//! carries `default` or `skip_serializing_if`. It passes over an unknown key, so a newer box can
//! add a field.

use prodrome_json::FromJson;
use suzatary_base::refusal::Refusal;
use suzatary_conversations::nonempty::NonEmpty;
use suzatary_held::held_value::Revealed;
use suzatary_mail::mail::MailRow;
use suzatary_memory::secretary::copied::Copied;
use suzatary_record::todo;
use suzatary_release::release::{Lot, Named, Place};
use suzatary_signatures::signatures::Provenance;
pub mod shape;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::{Dependency, TS, TypeVisitor};

use suzatary_base::wire::base::ErrorPayload;
use suzatary_cards::wire::cards::{AboutPayload, HeldTodo, Overview, PhoneApp};
use suzatary_lines::wire::lines::{
    Content, ObjectsPayload, ReceiptPayload, SkeletonPayload, SkeletonScope,
};
use suzatary_record::context::Reaching;
use suzatary_record::wire::Work;
use suzatary_signatures::wire::signatures::FailedChain;
use suzatary_stores::stores;
use suzatary_todo::wire::todo::{Calibrated, Entry, FieldChange, Fulfillment, Link, Neighbour};
use suzatary_topics::wire::topics::{
    AttachmentRow, BlockRow, ConversationPayload, ConversationsPayload, InboxProposalsPayload,
    MemoryPayload, ProposalRow, SearchPayload, StreamPayload, TopicsPayload, UnplacedProposal,
};
use suzatary_triage::wire::triage::WatchesPayload;

/// `GET /api/chain`: every object in the linearisation's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ChainPayload {
    /// Sorted.
    pub heads: Vec<String>,
    /// The trust policy, so an offline fold folds the same chain.
    pub untrusted: Vec<String>,
    /// The root a device key counts under.
    pub root: String,
    pub verify: Vec<String>,
    pub links: Vec<Link>,
}

/// `GET /api/fold`: every todo the chain has mentioned, at `t`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct FoldPayload {
    /// ISO 8601.
    pub at: String,
    /// The heads of every chain the box read to price this fold, each sorted: what a tab keys the fold by,
    /// and, at the folded chain's name, which of two folds read more.
    #[ts(type = "Record<string, Array<string>>")]
    pub read: BTreeMap<String, Vec<String>>,
    /// By id.
    pub entries: Vec<Entry>,
    /// What refers into one reads `∅` until it reads.
    pub failed: Vec<FailedChain>,
    /// When a whole percent or the belief next moves; `null` for never.
    pub next: Option<NextChange>,
}

/// An instant in the reading's zone; `exact` when something moves there, else a bound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct NextChange {
    /// ISO 8601.
    pub at: String,
    pub exact: bool,
}

impl FoldPayload {
    /// The heads of `chain` as this fold read them; a fold of `chain` always read `chain`.
    #[must_use]
    pub fn heads_of(&self, chain: &str) -> std::collections::BTreeSet<String> {
        self.read
            .get(chain)
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    }
}

impl NextChange {
    /// `None` for never.
    #[must_use]
    pub fn of(next: prodrome_fpl::observe::NextChange) -> Option<NextChange> {
        next.at.map(|at| NextChange {
            at: prodrome_data::instant::iso(at),
            exact: next.exact,
        })
    }
}

/// How two sets of heads stand in the causal order over what a replica holds: a set naming an
/// object not held is unknown to every set but itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Order {
    Same,
    Below,
    Above,
    Apart,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
pub struct TodoLinks {
    pub out: Vec<Neighbour>,
    #[serde(rename = "in")]
    pub inward: Vec<Neighbour>,
}

/// `GET /api/todo/{id}`: one todo in full.
#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
pub struct TodoPayload {
    pub todo: String,
    /// ISO 8601.
    pub at: String,
    pub entry: Entry,
    /// Why its number is what it is, part by part.
    pub why: suzatary_todo::reading::Why,
    /// In causal order.
    pub stream: Vec<Link>,
    /// By that event's hash.
    #[ts(type = "Record<string, FieldChange[]>")]
    pub diffs: BTreeMap<String, Vec<FieldChange>>,
    /// What the group is made of, the part that counts most first; empty where the todo is no
    /// group.
    pub parts: Vec<suzatary_todo::rule::GroupPart>,
    /// What the groups that hold it changed in calibration, oldest first.
    pub calibrated: Vec<Calibrated>,
    /// What it does for its goals: one reading for the costs in force, several for a conflict;
    /// none where it moves nothing.
    pub moves: Vec<Work>,
    /// The entries in force of the todo and of each group and situation above it, nearest first.
    pub context: Vec<Reaching>,
    pub links: TodoLinks,
    /// The routine "Build it" fires; `null` on a chain no `Completes:` closes.
    pub builder: Option<String>,
}

/// `GET /api/<chain>/prices`: the price of each open todo that moves an objective.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct PricesPayload {
    /// ISO 8601: the instant the prices were read at.
    pub at: String,
    /// Empty where the chain declares no objectives.
    pub prices: Vec<Priced>,
    /// What each open todo does, where it has a goal or a deadline.
    pub works: Vec<Works>,
}

/// What one open todo does for its goals: several readings in a conflict.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct Works {
    pub todo: String,
    pub works: Vec<Work>,
}

/// A todo's price, and the situations it holds down, in id order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct Priced {
    pub todo: String,
    pub price: Price,
    pub moves: Vec<String>,
}

/// What doing a todo gains.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "type")]
pub enum Price {
    /// Low is urgent.
    Open { price: f64 },
    /// Its deadline has passed, so no plan can do it and no price orders it.
    Missed,
}

/// `GET /api/tip`: the box's heads alone, what a phone polls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct TipPayload {
    /// Every head, sorted: a set, never one of them picked.
    pub heads: Vec<String>,
}

/// One frame of `GET /events`: the heads, each time they move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct TipFrame {
    /// Sorted.
    pub heads: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub enum StoreName {
    #[serde(rename = "inbox")]
    Inbox,
    #[serde(rename = "lines")]
    Lines,
    #[serde(rename = "topics")]
    Topics,
    #[serde(rename = "topic-aliases")]
    TopicAliases,
    #[serde(rename = "asks")]
    Asks,
}

impl StoreName {
    /// In the order a stream first names them.
    pub const ALL: [StoreName; 5] = [
        StoreName::Inbox,
        StoreName::Lines,
        StoreName::Topics,
        StoreName::TopicAliases,
        StoreName::Asks,
    ];

    #[must_use]
    pub const fn kind(self) -> stores::Kind {
        use stores::Kind;
        match self {
            StoreName::Inbox => Kind::Inbox,
            StoreName::Lines => Kind::Lines,
            StoreName::Topics => Kind::Topics,
            StoreName::TopicAliases => Kind::TopicAliases,
            StoreName::Asks => Kind::Asks,
        }
    }
}

/// A store a tab writes by handing over its objects, which the hand-over names; a test holds it to
/// the rows whose writer is `Tab`, but the inbox, whose taps go in letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
pub enum WrittenName {
    #[serde(rename = "lines")]
    Lines,
    #[serde(rename = "topics")]
    Topics,
    #[serde(rename = "topic-aliases")]
    TopicAliases,
    #[serde(rename = "asks")]
    Asks,
}

impl WrittenName {
    pub const ALL: [WrittenName; 4] = [
        WrittenName::Lines,
        WrittenName::Topics,
        WrittenName::TopicAliases,
        WrittenName::Asks,
    ];

    /// The store a path segment names, where a tab writes it.
    #[must_use]
    pub fn named(segment: &str) -> Option<WrittenName> {
        WrittenName::ALL
            .into_iter()
            .find(|written| written.store().kind().name() == segment)
    }

    #[must_use]
    pub const fn store(self) -> StoreName {
        match self {
            WrittenName::Lines => StoreName::Lines,
            WrittenName::Topics => StoreName::Topics,
            WrittenName::TopicAliases => StoreName::TopicAliases,
            WrittenName::Asks => StoreName::Asks,
        }
    }
}

/// One frame of `GET /api/stores/events`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct StoreFrame {
    pub store: StoreName,
    /// Sorted.
    pub heads: Vec<String>,
}

/// One frame of `GET /api/overview/events`: what the overview reads of the instance file's tables
/// and the box's own registers, as a digest. A page asks for the overview again when the digest
/// differs from the last it heard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct OverviewFrame {
    pub digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct BriefingRow {
    /// ISO 8601.
    pub date: String,
    pub title: String,
    pub words: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct BriefRow {
    /// ISO 8601.
    pub date: String,
    pub conversation: String,
    pub turn: u32,
    pub title: String,
    pub words: u32,
    pub text: String,
}

/// `GET /api/briefings`: newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct BriefingsPayload {
    /// Capped.
    pub briefings: Vec<BriefingRow>,
    /// Capped.
    pub briefs: Vec<BriefRow>,
}

/// `GET /api/briefings/{date}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct BriefingPayload {
    /// ISO 8601.
    pub date: String,
    pub day: BriefingDay,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum BriefingDay {
    Brief {
        conversation: String,
        turn: u32,
        text: String,
        blocks: Vec<BlockRow>,
    },
    /// A file under `briefings/`, a trusted author's, so it renders unconditionally.
    Saved {
        /// Typst markup.
        source: String,
        rich: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
#[ts(rename = "MailMessage")]
pub struct MailPage {
    #[serde(flatten)]
    #[ts(flatten)]
    pub message: suzatary_mail::mail::MailMessage,
    pub todos: Vec<Entry>,
}

/// `GET /api/mail/inbox`: by date, with the roster.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct InboxPayload {
    pub accounts: Vec<String>,
    pub messages: Vec<MailRow>,
}

/// `GET /api/mail/search`: a notmuch query, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct MailSearchPayload {
    pub q: String,
    pub accounts: Vec<String>,
    pub messages: Vec<MailRow>,
}

/// `GET /api/mail/thread/{id}`: oldest first.
#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
pub struct ThreadPayload {
    pub thread: String,
    pub messages: Vec<MailPage>,
}

/// `GET /api/mail/subjects`: the subject of each name asked, in the order asked; `null` where the box holds none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct SubjectsPayload {
    pub subjects: Vec<Option<String>>,
}

/// A new todo as a person typed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NewTodo {
    /// An empty rationale gets the app's sentence.
    #[serde(flatten)]
    #[ts(flatten)]
    pub fields: todo::TodoFields,
    /// Refused if the chain ever mentioned it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub id: Option<String>,
    /// Its spec gains `Ref(this)` in the same act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub parent: Option<String>,
}

impl FromJson for NewTodo {
    fn read(at: prodrome_json::At<'_>) -> Result<Self, prodrome_json::Refused> {
        through_serde(at)
    }
}

impl FromJson for UpdateTodo {
    fn read(at: prodrome_json::At<'_>) -> Result<Self, prodrome_json::Refused> {
        through_serde(at)
    }
}

impl FromJson for Levelled {
    fn read(at: prodrome_json::At<'_>) -> Result<Self, prodrome_json::Refused> {
        through_serde(at)
    }
}

impl FromJson for Edited {
    fn read(at: prodrome_json::At<'_>) -> Result<Self, prodrome_json::Refused> {
        through_serde(at)
    }
}

fn through_serde<T: serde::de::DeserializeOwned>(
    at: prodrome_json::At<'_>,
) -> Result<T, prodrome_json::Refused> {
    let suzatary_base::opaque::Opaque(value) = FromJson::read(at)?;
    serde_json::from_value(value).map_err(|why| {
        prodrome_json::Refused::new(prodrome_json::Problem::Message(why.to_string()))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Attachment {
    Attach,
    Detach,
}

/// A situation's level as a person sets it, with the reason: `situation set <id> <level> --why`
/// in whole percents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Levelled {
    pub situation: String,
    pub percent: u8,
    pub why: String,
}

/// One edit of what a todo does for a goal, in levels from 0 to 100.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "edit", rename_all = "lowercase", deny_unknown_fields)]
pub enum Gives {
    /// The level of the goal now, with the todo done, and once the deadline has passed. One
    /// that is absent is not said.
    Set {
        goal: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        now: Option<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        done: Option<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        missed: Option<u8>,
    },
    Drop {
        goal: String,
    },
}

/// When a todo is due, as a person chose it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "when", rename_all = "lowercase", deny_unknown_fields)]
pub enum Timing {
    Due {
        #[ts(type = "string")]
        day: chrono::NaiveDate,
    },
    /// Again so many days after each pass.
    Every {
        days: u32,
    },
    Never,
}

/// A group the todo joins or leaves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Grouped {
    pub group: String,
    pub how: Attachment,
}

/// One Save of the Edit sheet, taken or refused whole. What is absent, and a goal or a group that is
/// not named, is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Edited {
    pub todo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
    /// `""` for nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub waiting_on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub timing: Option<Timing>,
    pub goals: Vec<Gives>,
    pub groups: Vec<Grouped>,
}

/// A change to a todo as a person typed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UpdateTodo {
    pub todo: String,
    /// What is left out is kept.
    #[serde(flatten)]
    #[ts(flatten)]
    pub patch: todo::TodoPatch,
    /// `""` for none.
    #[serde(default)]
    #[ts(as = "Option<String>", optional)]
    pub note: String,
}

/// `GET /api/stores/<store>/objects?since=<heads>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StorePayload {
    #[serde(flatten)]
    #[ts(flatten)]
    pub objects: ObjectsPayload,
    /// None when the answer holds all it lacked; else the replica asks again from its heads.
    pub rest: usize,
    /// The bytes of the literals the replica lacked when it asked.
    pub size: usize,
    /// So `size` less this is what is left.
    pub weight: usize,
}

/// `GET /api/stores/<store>/content?hashes=<hashes>`, sent immutable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ContentPayload {
    /// One per hash asked, in the order asked.
    pub objects: Vec<Content>,
}

/// `GET /api/<chain>/fragments?hashes=<names>`: the HTML of the texts asked for by name, the
/// argument half of the key a fold names them by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FragmentsPayload {
    /// Each found, under its whole key; a name of nothing this chain draws is left out.
    #[ts(type = "Record<string, string>")]
    pub fragments: BTreeMap<String, String>,
}

/// `POST /api/objects` and `POST /api/stores/<store>/objects`: literals, and what travels beside
/// them; a name is what the bytes are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PostedObjects {
    /// Canonical prints, in any order.
    pub objects: Vec<String>,
    /// As a pull names it: absent or empty for none.
    #[serde(default)]
    pub since: String,
    /// By object name, each slot's key in hex, in slot order: the lines' alone, never inside an
    /// object, and refused by every other store.
    #[serde(default)]
    #[ts(type = "Record<string, Array<string>>")]
    pub keys: std::collections::BTreeMap<String, Vec<String>>,
}

/// `POST /api/devices/ask`: a device asking to be trusted, by a card in the Inbox of a trusted
/// device or by the code the box printed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum DeviceAsked {
    Key(KeyAsked),
    Code(Pairing),
}

/// The card's key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct KeyAsked {
    /// 64 hex.
    pub key: String,
}

/// The code the box printed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Pairing {
    pub code: String,
}

/// `POST /api/devices/report`: what a trusted device holds of the person's answers that no store
/// has taken, and why, and what the phone app around it said of its notifications. It carries no
/// field of an answer and no notification token: only counts, classes, store names, the core's
/// error text (which names objects by hash), Google's error text, a token's digest and times.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct DeviceReport {
    /// The build of the page that reports, which may be older than the one the box serves.
    pub build: String,
    /// The device's clock, as every `at` is: UTC.
    pub at: String,
    pub holding: Holding,
    /// Oldest first, at most eight.
    pub unmade: Vec<UnmadeEntry>,
    pub app: PhoneApp,
}

/// How many decisions stand in each place on the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Holding {
    pub kept: u32,
    pub unmade: u32,
    pub spelled: u32,
    pub signed: u32,
    pub sent: u32,
    pub awaiting_trust: u32,
}

/// Why a decision could not be made into an object: the `Unmade` constructors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UnmadeClass {
    /// The device's storage refused the journal.
    Unkept,
    /// The store's reading failed.
    Unreadable,
    /// No signing key.
    NoKey,
    /// The core refused to spell it.
    Spelling,
}

/// The store a decision belongs to: a store the tab holds, or a chain by its own name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum DecidedIn {
    Store(StoreName),
    Chain(InChain),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct InChain {
    #[ts(type = "string")]
    pub chain: suzatary_base::chains::ChainName,
}

/// One decision the device could not make.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UnmadeEntry {
    pub class: UnmadeClass,
    pub store: DecidedIn,
    /// When the first try failed, in the device's clock.
    pub since: String,
    pub tries: u32,
    /// The core's error text, cut to 300 characters.
    pub error: String,
}

/// A replay of the request is answered [`RevealPayload::NotKept`], never the value.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum RevealPayload {
    Shown {
        value: String,
    },
    File {
        name: String,
        /// `type/subtype`, read from its bytes.
        media: String,
        /// Base64.
        bytes: String,
    },
    Gone,
    /// A replay: the value was answered once and not kept; tap again.
    NotKept,
}

impl RevealPayload {
    pub fn of(read: Revealed) -> Result<Self, Refusal> {
        use base64::Engine as _;
        match read {
            Revealed::Value(shown) => Ok(Self::Shown {
                value: shown.into_string(),
            }),
            Revealed::File(opened) => Ok(Self::File {
                name: opened.name,
                media: opened.media,
                bytes: base64::engine::general_purpose::STANDARD.encode(opened.bytes),
            }),
            Revealed::TooLarge(size) => Err(Refusal::new(
                suzatary_base::refusal::Status::UnprocessableEntity,
                format!(
                    "the file is {size} bytes; a tap opens at most {} here, so open it where \
                     it is kept",
                    suzatary_held::held_value::MAX_OPENED
                ),
            )),
            Revealed::Gone => Ok(Self::Gone),
        }
    }
}

impl std::fmt::Debug for RevealPayload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Shown { .. } => "Shown(a held value)",
            Self::File { .. } => "File(a held file)",
            Self::Gone => "Gone",
            Self::NotKept => "NotKept",
        })
    }
}

/// `GET /api/portal`: what the Android portal reads from a box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct PortalPayload {
    pub push: PortalPush,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum PortalPush {
    None,
    Fcm { sender: String },
}

/// `GET /api/releases`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct ReleasesPayload {
    pub chain: String,
    /// The `major.minor` the next train starts from.
    pub reads: String,
    /// In the order they ship; none where the chain is not served.
    pub releases: Vec<ReleaseRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct ReleaseRow {
    pub todo: String,
    /// `null` while the plan declares a todo the chain does not hold yet.
    pub held: Option<HeldTodo>,
    pub version: String,
    pub lot: Lot,
    pub place: Place,
    /// Every todo its spec has named, in id order.
    pub items: Vec<ReleaseItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct ReleaseItem {
    pub todo: String,
    /// `null` where the spec names a todo the chain does not hold.
    pub held: Option<HeldTodo>,
    pub lot: Lot,
    pub named: Named,
}

/// One write to a chain's todos, in the words a page sends. [`crate::authored`] and
/// `suzatary_todo::authoring` spell it from the chain it is written to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum TodoWrite {
    Add {
        todo: Box<NewTodo>,
    },
    Update {
        update: Box<UpdateTodo>,
    },
    /// One Save of the Edit sheet.
    Edit {
        edited: Box<Edited>,
    },
    /// A situation's level.
    Level {
        level: Box<Levelled>,
    },
    Lifecycle {
        todo: String,
        kind: Lifecycle,
        note: String,
    },
    Revise {
        todo: String,
        how: Revision,
    },
}

/// `Tended` is a pass at a recurring todo. `Cancelled` leaves each goal the todo holds down where
/// it is, and after `Moot`, when nobody needs the todo any more, those goals rise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub enum Lifecycle {
    Completed,
    Tended,
    Cancelled,
    Moot,
    Reopened,
}

/// A todo's last event, confirmed, undone or redone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum Revision {
    /// Take the latest unconfirmed record as this login's own.
    Confirm {
        note: String,
    },
    Undo,
    Redo,
}

/// `GET /api/me`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct MePayload {
    /// The Tailscale login, `""` for the local shell.
    pub login: String,
    /// `null` for a viewer.
    pub actor: Option<String>,
    /// In the instance file's order.
    pub chains: Vec<String>,
    /// The owner's zone: where a day is read and a time printed.
    pub zone: String,
    /// The box's own key: what a device believes the box's words of the Inbox under.
    pub root: String,
}

/// What a write spells: the todo it is about, its event, and the events a replica seals after it
/// (a subtodo's parent revision, the levels a completion writes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct Spelled {
    pub todo: String,
    pub event: String,
    /// The events sealed after it, in order.
    pub follows: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
/// The answer to `PUT /api/uploads/<sha256>`.
pub enum Uploaded {
    /// `attachment` is the file as a person's turn holds it, which a tab seals into its turn and
    /// the lines' rule checks against the uploads.
    Kept {
        file: AttachmentRow,
        #[ts(type = "unknown")]
        attachment: suzatary_held::attachment::Attachment,
    },
    /// Names an identity number: the owner's Drive or nowhere, on the owner's say.
    Sensitive { why: String, folder: String },
}

/// `GET /api/secretary/record`: the summaries a call is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct RecordPayload {
    /// Oldest first.
    pub summaries: Vec<RecordSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct RecordSummary {
    /// Content name, 64 hex, which the retract route names.
    pub node: String,
    /// `first+lines`.
    pub handle: String,
    pub lines: u32,
    /// Model text, drawn as text.
    pub text: String,
}

/// `GET /api/secretary/drawn?of=<conversation>:<n>.<n>,…`: one answer for each conversation asked,
/// in the order asked, all read at one state of the stores.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct DrawnList {
    pub answers: Vec<DrawnAnswer>,
}

/// One conversation's answer. A refusal is that conversation's alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "type")]
pub enum DrawnAnswer {
    Drawn { cards: DrawnPayload },
    Refused { status: u16, message: String },
}

/// In the order asked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct DrawnPayload {
    pub title: String,
    pub proposals: Vec<DrawnCard>,
}

/// A card and its price on the box when it was drawn, `null` where the box cannot price it or cannot read the todo's chain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct DrawnCard {
    pub row: ProposalRow,
    pub value: Option<Fulfillment>,
}

/// `GET …/proposals/<n>/key`: the public half of the one-time key a card that takes a value is
/// answered under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct SealTo {
    /// 64 lowercase hex.
    pub key: String,
}

/// `GET /api/waiting`, read on the box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct WaitingPayload {
    /// Open proposals, open decisions (one per batch they name), and lines no record places.
    pub count: usize,
    /// By conversation; a conversation with none is absent.
    #[ts(type = "Record<string, UnplacedProposal[]>")]
    pub unplaced: BTreeMap<String, Vec<UnplacedProposal>>,
}

/// One SSE frame of `GET …/stream`; `Turn` says the transcript grew, refetch it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Frame {
    State {
        state: suzatary_conversations::secretary::store::ConversationState,
    },
    /// Verbatim, drawn as text.
    Delta {
        text: String,
    },
    /// The reply drawn so far did not read and the box asks the model again: draw nothing of it.
    Again,
    /// Cards come only from the refetch.
    Turn,
    Working {
        verb: String,
    },
    /// Rendered by `sha`, never by text, so the page cannot make the box render other words.
    Block {
        /// From 0.
        n: usize,
        /// sha256 of `source`, hex.
        sha: String,
        source: String,
    },
}

/// `GET …/blocks/<sha>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BlockRender {
    /// Through the render tripwire.
    pub html: String,
    /// [`suzatary_todo::template::Template::key`] of the answer template at the block.
    pub key: String,
    pub copied: BlockCopied,
}

/// [`Copied`] on the wire: the slots whose words a block copies, each by its first key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum BlockCopied {
    Slots { slots: Vec<String> },
    NoSlot,
}

impl From<&Copied> for BlockCopied {
    fn from(copied: &Copied) -> Self {
        match copied {
            Copied::Slots(slots) => BlockCopied::Slots {
                slots: slots.iter().map(|name| name.as_str().to_owned()).collect(),
            },
            Copied::NoSlot => BlockCopied::NoSlot,
        }
    }
}

/// `GET /api/calendar/{date}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct CalendarPayload {
    /// ISO 8601.
    pub from: String,
    pub days: u32,
    pub text: String,
    /// `null` where nothing rendered them.
    pub rich: Option<String>,
}

/// `Todos.verify_history`: SPEC §3's verify of a tab's objects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct VerifiedPayload {
    pub tips: Vec<String>,
    /// Walk order, heads first, then any object the walk never reached.
    pub objects: Vec<ObjectVerdict>,
    pub walked: u32,
    pub verified: u32,
    pub genesis: Vec<String>,
    pub linearisation: Vec<String>,
    pub found: Found,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ObjectVerdict {
    /// The name it claims, which its children's parents point at.
    pub hash: String,
    pub computed: String,
    #[serde(rename = "hashOk")]
    pub hash_ok: bool,
    pub walk: Walk,
    pub condition: Condition,
    #[serde(flatten)]
    #[ts(flatten)]
    pub holds: Verified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "holds", rename_all = "lowercase")]
pub enum Verified {
    Envelope {
        kind: String,
    },
    Event {
        kind: String,
        todo: String,
        actor: String,
        /// ISO 8601.
        at: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Condition {
    Clean,
    Flawed { problem: String },
}

impl Condition {
    /// The Prodrome's print, which says clean with an empty sentence.
    #[must_use]
    pub fn of(problem: String) -> Self {
        if problem.is_empty() {
            Self::Clean
        } else {
            Self::Flawed { problem }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Walk {
    /// At its distance from the nearest head (0 is a head).
    Reached {
        depth: u32,
    },
    Unreached,
}

/// Every object clean and reached, or every problem in the order found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Found {
    Reached,
    Unreached {
        #[ts(type = "Array<string>")]
        problems: NonEmpty<String>,
    },
}

impl Found {
    #[must_use]
    pub fn of(problems: Vec<String>) -> Self {
        suzatary_conversations::nonempty::NonEmpty::of(problems)
            .map_or(Self::Reached, |problems| Self::Unreached { problems })
    }
}

/// `Todos.provenance`: who wrote one object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ProvenanceRow {
    pub hash: String,
    pub proof: Proof,
    pub said: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Proof {
    Proven {
        key: String,
    },
    /// Unsigned and beneath an epoch.
    Predates,
    /// Not proven, and not earlier than signatures; `said` says why.
    Unproven,
}

impl From<&Provenance> for Proof {
    fn from(provenance: &Provenance) -> Self {
        match provenance {
            Provenance::Proven { key } => Self::Proven {
                key: key.as_str().to_owned(),
            },
            Provenance::Predates => Self::Predates,
            Provenance::Vouched { .. } | Provenance::Unproven(_) => Self::Unproven,
        }
    }
}

/// `signed`: the `Signed` the module sealed for the tab's signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct SignedObject {
    pub hash: String,
    pub text: String,
}

/// [`suzatary_base::term_json::to_json`]'s shape, open: nothing derives `TS` for a term.
pub const SPEC_NODE: &str = "type SpecNode = { kind: string } & Record<string, unknown>;";

const HEADER: &str = "\
// GENERATED FROM app/api/src/wire.rs BY `cargo test -p suzatary-api`.
// DO NOT EDIT: every wire type is declared ONCE, in
// the Rust, and its decoder in payload.ts is folded from the same text.

/** A `to_json` node: tagged by its Term constructor, with per-constructor
 * fields a consumer renders generically. */
export ";

/// Every wire type's TypeScript, in one file, each declared once.
#[must_use]
pub fn typescript() -> String {
    let mut out = String::from(HEADER);
    out.push_str(SPEC_NODE);
    out.push('\n');
    exported(&mut out, declared());
    out
}

/// The body of a generated TypeScript module, this one's and the pages'.
pub fn exported(out: &mut String, declarations: impl IntoIterator<Item = String>) {
    for decl in declarations {
        out.push_str("\nexport ");
        out.push_str(&decl);
        if !decl.ends_with(';') {
            out.push(';');
        }
        out.push('\n');
    }
}

/// `web/src/wire/generated/payload.ts`, folded from the declarations [`typescript`] prints.
pub fn decoders() -> Result<String, shape::ShapeError> {
    let declared = declared();
    let module = shape::Module {
        comment: "\
// GENERATED FROM app/api/src/wire.rs BY `cargo test -p suzatary-api`, beside wire.ts.
// DO NOT EDIT: each decoder is its type's fold (`suzatary_api::wire::shape`), so a wire
// change is one edit, in the Rust; tsc checks every decoder against the type it was read from.
",
        types: "wire",
        namespace: "payload",
    };
    shape::decoders(
        &module,
        &[],
        std::iter::once(SPEC_NODE).chain(declared.iter().map(String::as_str)),
        &answer_names(),
    )
}

/// The roots of [`decoders`].
#[must_use]
pub fn answer_names() -> Vec<String> {
    let mut names = Names::default();
    answers(&mut names);
    names.0
}

/// What the core in the tab says and is told, one file of types, and the decoders of what it says,
/// another. What `wire.ts` declares is read from `wire.ts`, its decoder from `payload.ts`; a pair
/// that names nothing of `wire.ts` imports neither.
#[derive(Debug)]
pub struct Core {
    pub types: String,
    pub decoders: String,
}

/// # Errors
/// An answer with no decoder ([`shape::decoders`]), or a type of the core's under the name of
/// another type of `wire.ts`.
pub fn core(
    types_file: &str,
    decoders_file: &str,
    answers: &Names,
    said: Declarations,
) -> Result<Core, shape::ShapeError> {
    let wire = declared();
    let mut payload = Declarations::default();
    self::answers(&mut payload);
    let wired = named(&wire)?;
    let own: Vec<String> = said
        .out
        .into_iter()
        .filter(|decl| !wire.contains(decl))
        .collect();
    let mut mentioned = BTreeSet::new();
    for decl in &own {
        let (name, shape) = shape::declaration(decl)?;
        if wired.contains(&name) {
            return Err(shape::ShapeError::refused(format!(
                "{name} is another type in wire.ts"
            )));
        }
        let mut names = Vec::new();
        shape::names(&shape, &mut names);
        mentioned.extend(names.into_iter().map(str::to_owned));
    }
    let shared: Vec<&str> = mentioned.intersection(&wired).map(String::as_str).collect();
    let mut types = String::from(
        "// GENERATED FROM app/wasm/src BY `cargo test -p suzatary-wasm`. DO NOT EDIT.\n",
    );
    if !shared.is_empty() {
        types.push_str("import type { ");
        types.push_str(&shared.join(", "));
        types.push_str(" } from \"./wire\"\n");
    }
    exported(&mut types, own.iter().cloned());
    let decoded = named(&payload.out)?;
    let held = shape::Held {
        namespace: "payload",
        names: shared
            .iter()
            .copied()
            .filter(|name| decoded.contains(*name))
            .collect(),
    };
    let decoders = shape::decoders(
        &shape::Module {
            comment: &format!(
                "\
// GENERATED FROM app/wasm/src BY `cargo test -p suzatary-wasm`, beside {types_file}.ts. DO NOT EDIT:
// each decoder is its type's fold, as payload.ts's are.
"
            ),
            types: types_file,
            namespace: decoders_file,
        },
        if held.names.is_empty() {
            &[]
        } else {
            std::slice::from_ref(&held)
        },
        own.iter().map(String::as_str),
        &answers.0,
    )?;
    Ok(Core { types, decoders })
}

fn named(declarations: &[String]) -> Result<BTreeSet<String>, shape::ShapeError> {
    declarations
        .iter()
        .map(|decl| Ok(shape::declaration(decl)?.0))
        .collect()
}

/// Where `value`, an answer named `name`, holds a map, whose keys are data and never fields.
pub fn maps(
    name: &str,
    value: &serde_json::Value,
) -> Result<Vec<Vec<serde_json::Value>>, shape::ShapeError> {
    let declared = declared();
    shape::maps(
        std::iter::once(SPEC_NODE).chain(declared.iter().map(String::as_str)),
        name,
        value,
    )
}

fn declared() -> Vec<String> {
    let mut declared = Declarations::default();
    answers(&mut declared);
    bodies(&mut declared);
    declared.out
}

/// The roots of the browser's decoders.
fn answers(visit: &mut impl TypeVisitor) {
    visit.visit::<VerifiedPayload>();
    visit.visit::<ProvenanceRow>();
    visit.visit::<SignedObject>();
    visit.visit::<ChainPayload>();
    visit.visit::<FoldPayload>();
    visit.visit::<Order>();
    visit.visit::<TodoPayload>();
    // Named only inside `TodoPayload::diffs`'s `#[ts(type)]`.
    visit.visit::<FieldChange>();
    visit.visit::<TipPayload>();
    visit.visit::<TipFrame>();
    visit.visit::<StoreFrame>();
    visit.visit::<OverviewFrame>();
    visit.visit::<BriefingsPayload>();
    visit.visit::<BriefingPayload>();
    visit.visit::<CalendarPayload>();
    visit.visit::<InboxPayload>();
    visit.visit::<MailSearchPayload>();
    visit.visit::<ThreadPayload>();
    visit.visit::<SubjectsPayload>();
    visit.visit::<WatchesPayload>();
    visit.visit::<StorePayload>();
    visit.visit::<ContentPayload>();
    visit.visit::<FragmentsPayload>();
    visit.visit::<SkeletonPayload>();
    visit.visit::<suzatary_signatures::chain_skeleton::ChainSkeleton>();
    visit.visit::<WaitingPayload>();
    visit.visit::<ReceiptPayload>();
    visit.visit::<MePayload>();
    visit.visit::<AboutPayload>();
    visit.visit::<PortalPayload>();
    visit.visit::<ReleasesPayload>();
    visit.visit::<PricesPayload>();
    visit.visit::<Spelled>();
    visit.visit::<MemoryPayload>();
    visit.visit::<RecordPayload>();
    visit.visit::<InboxProposalsPayload>();
    visit.visit::<DrawnList>();
    visit.visit::<DrawnPayload>();
    visit.visit::<SealTo>();
    visit.visit::<Frame>();
    visit.visit::<BlockRender>();
    visit.visit::<AttachmentRow>();
    visit.visit::<Uploaded>();
    visit.visit::<RevealPayload>();
    visit.visit::<ConversationPayload>();
    visit.visit::<ConversationsPayload>();
    visit.visit::<SearchPayload>();
    visit.visit::<StreamPayload>();
    visit.visit::<TopicsPayload>();
    visit.visit::<Overview>();
    visit.visit::<ErrorPayload>();
}

/// What a tab sends, decoded by the box or by the core in the tab.
fn bodies(visit: &mut impl TypeVisitor) {
    visit.visit::<WrittenName>();
    visit.visit::<KeyAsked>();
    visit.visit::<Pairing>();
    visit.visit::<DeviceReport>();
    visit.visit::<crate::clienterror::Sent>();
    visit.visit::<PostedObjects>();
    visit.visit::<SkeletonScope>();
}

/// The names of the types visited, in order.
#[derive(Default)]
pub struct Names(Vec<String>);

impl TypeVisitor for Names {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        self.0.push(T::name());
    }
}

/// Each type's declaration after its dependencies'; `out` is what the walk declared, in order. A
/// generic type visited at two arguments has one declaration, declared once.
#[derive(Default)]
pub struct Declarations {
    seen: std::collections::BTreeSet<std::any::TypeId>,
    pub out: Vec<String>,
}

impl TypeVisitor for Declarations {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if Dependency::from_ty::<T>().is_none() || !self.seen.insert(std::any::TypeId::of::<T>()) {
            return;
        }
        T::visit_dependencies(self);
        let decl = T::decl();
        if !self.out.contains(&decl) {
            self.out.push(decl);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use suzatary_todo::wire::todo::{Block, Fulfillment};

    /// A type of the core's under a name of `wire.ts` is refused unless it is that type.
    #[test]
    fn the_core_takes_no_name_of_another_wire_type() {
        let printed = |decl: String| {
            let said = Declarations {
                out: vec![decl],
                ..Declarations::default()
            };
            core("core", "answers", &Names::default(), said)
        };
        assert!(printed(Block::decl()).is_ok());
        assert!(printed("type Block = { other: string, };".to_owned()).is_err());
    }

    #[test]
    fn a_block_is_a_decision_or_a_named_todo() {
        assert_eq!(Block::of("decision"), Block::Decision);
        assert_eq!(
            Block::of("ekaTodo"),
            Block::Todo {
                name: "ekaTodo".to_owned()
            }
        );
        for name in suzatary_record::decoration::KINDS {
            assert_eq!(Block::of(name).name(), *name);
        }
        assert_eq!(
            serde_json::to_value(Block::of("todo")).expect("prints"),
            serde_json::json!({"kind": "todo", "name": "todo"})
        );
        assert_eq!(
            serde_json::to_value(Block::Decision).expect("prints"),
            serde_json::json!({"kind": "decision"})
        );
    }

    #[test]
    fn a_fulfillment_is_a_number_absent_or_null_on_the_wire() {
        let cases: [(Result<Option<f64>, ()>, &str); 3] = [
            (Ok(Some(0.25)), "0.25"),
            (Ok(None), "\"absent\""),
            (Err(()), "null"),
        ];
        for (reading, spelled) in cases {
            let value = Fulfillment::of(reading);
            let text = serde_json::to_string(&value).expect("serialises");
            assert_eq!(text, spelled);
            let back: Option<Fulfillment> = serde_json::from_str(&text).expect("parses");
            assert_eq!(back, value);
        }
        assert!(serde_json::from_str::<Fulfillment>("\"none\"").is_err());
    }

    #[test]
    fn the_written_names_are_the_rows_a_tab_writes_but_the_inbox() {
        use suzatary_stores::stores::Writer;
        let rows: Vec<StoreName> = StoreName::ALL
            .into_iter()
            .filter(|store| store.kind().writer() == Writer::Tab && *store != StoreName::Inbox)
            .collect();
        let named: Vec<StoreName> = WrittenName::ALL
            .into_iter()
            .map(WrittenName::store)
            .collect();
        assert_eq!(named, rows);
    }

    #[test]
    fn generates_the_frontend_s_wire_types() {
        let types = typescript();
        let decoders = decoders().expect("every answer has a decoder");
        if let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") {
            let dir = std::path::Path::new(&dir);
            std::fs::create_dir_all(dir).expect("the export directory is writable");
            std::fs::write(dir.join("wire.ts"), &types).expect("wire.ts is writable");
            std::fs::write(dir.join("payload.ts"), &decoders).expect("payload.ts is writable");
        }
    }

    /// A misspelt field is a 400 and never a default.
    #[test]
    fn every_body_refuses_a_field_it_does_not_name() {
        fn reads<T: serde::de::DeserializeOwned>(body: &serde_json::Value) {
            let mut extra = body.clone();
            let fields = match extra
                .as_object_mut()
                .expect("an object")
                .values_mut()
                .next()
            {
                // An enum's arm: the extra field goes inside it, where its fields are.
                Some(serde_json::Value::Object(arm))
                    if body.as_object().is_some_and(|o| o.len() == 1) =>
                {
                    arm
                }
                _ => extra.as_object_mut().expect("an object"),
            };
            fields.insert("colour".to_owned(), serde_json::json!("red"));
            serde_json::from_value::<T>(body.clone()).unwrap_or_else(|e| panic!("{body}: {e}"));
            let refused = serde_json::from_value::<T>(extra.clone())
                .err()
                .map(|e| e.to_string());
            assert!(
                refused
                    .as_deref()
                    .is_some_and(|said| said.contains("unknown field `colour`")),
                "{extra}: {refused:?}"
            );
        }
        reads::<PostedObjects>(&serde_json::json!({"objects": ["Created(...)"]}));
        reads::<KeyAsked>(&serde_json::json!({"key": "k"}));
        reads::<Pairing>(&serde_json::json!({"code": "c"}));
        reads::<crate::clienterror::Sent>(&serde_json::json!({"kind": "error", "message": "m"}));
    }

    #[test]
    fn a_tip_frame_is_the_heads_alone() {
        let frame = TipFrame {
            heads: vec!["ab12".into(), "cd34".into()],
        };
        assert_eq!(
            serde_json::to_string(&frame).expect("prints"),
            r#"{"heads":["ab12","cd34"]}"#
        );
    }

    /// Two types declaring one TypeScript name would be one type to the web.
    #[test]
    fn every_declared_name_is_one_type() {
        let generated = typescript();
        let mut names: Vec<&str> = generated
            .lines()
            .filter_map(|line| line.strip_prefix("export type "))
            .filter_map(|rest| rest.split([' ', '<']).next())
            .collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "a TypeScript name is declared twice");
    }
}
