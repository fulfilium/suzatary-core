//! notmuch and the maildir, read only, as [`Mailbox`].
//!
//! Every list asks the index for the newest ids first and only loads those: loading hashes
//! every file a query matches, and notmuch has no LIMIT.

mod attached;
pub mod attachments;
pub mod dedup;
pub mod forwarded;
pub mod held;
pub mod located;
pub mod message;
pub mod text;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use suzatary_io_access::run::{Cmd, succeed};
use suzatary_os::present::Present as _;

/// What notmuch reads of its environment beyond [`suzatary_io_access::run::BASE`].
const NOTMUCH: &[&str] = &["NOTMUCH_*"];

/// `cmd` told which index to use: the `config` named and no other `NOTMUCH_*` variable (which
/// could point it at another index); with none named, the environment's.
#[must_use]
pub fn indexed_by(cmd: Cmd, config: Option<&Path>) -> Cmd {
    match config {
        Some(config) => cmd.env("NOTMUCH_CONFIG", config),
        None => cmd.pass(NOTMUCH),
    }
}
use self::message::NotmuchMessage;
use chrono::{DateTime, Utc};
use suzatary_base::spelling::clip;
use suzatary_held::enclosed::Enclosure;
use suzatary_held::file_read::FileRead;
use suzatary_held::held_value::HeldFile;
use suzatary_held::held_value::{self, Reopened, Reveal};
use suzatary_held::mail_error::MailError;
use suzatary_mail::mail::account::{MailAccount, Roster};
use suzatary_mail::mail::hash_prefix::{Ambiguous, HashPrefix, Resolved};
use suzatary_mail::mail::mailbox::{Mailbox, Named, Query};
use suzatary_mail::mail::{
    AttachmentFile, AttachmentMeta, Cursor, MAX_BODY_CHARS, MailLink, MailMessage, MailRow, Stored,
    headers_of, web_links,
};
use suzatary_triage::mail::known::Known;
use suzatary_triage::mail::verbs;

pub struct Notmuch {
    binary: PathBuf,
    /// The root each account's `subdir` is relative to.
    mail_root: PathBuf,
    ledger: suzatary_io_local::state::Ledger,
    /// Where each listed hash lives: every listing writes it, every lookup by hash reads it.
    located: located::Located,
    attached: attached::Attached,
    accounts: Roster,
    /// Never inherited, so a fixture cannot read the box's own index.
    config: Option<PathBuf>,
    pdftotext: suzatary_io_local::pdftotext::Pdftotext,
}

impl std::fmt::Debug for Notmuch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Notmuch")
            .field("binary", &self.binary)
            .field("mail_root", &self.mail_root)
            .field("ledger", &self.ledger)
            .field("accounts", &self.accounts.accounts().len())
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl Notmuch {
    #[must_use]
    pub fn new(
        mail_root: impl Into<PathBuf>,
        ledger: suzatary_io_local::state::Ledger,
        located: located::Located,
        accounts: Roster,
    ) -> Self {
        Self {
            binary: PathBuf::from("notmuch"),
            mail_root: mail_root.into(),
            ledger,
            attached: attached::Attached::open(located.dir().join("attached")),
            located,
            accounts,
            config: None,
            pdftotext: suzatary_io_local::pdftotext::Pdftotext::new("."),
        }
    }

    #[must_use]
    pub fn with_binary(mut self, notmuch: impl Into<PathBuf>) -> Self {
        self.binary = notmuch.into();
        self
    }

    /// `pdftotext`'s nix fallback.
    #[must_use]
    pub fn with_pdftotext_repo(mut self, repo: impl Into<PathBuf>) -> Self {
        self.pdftotext = suzatary_io_local::pdftotext::Pdftotext::new(repo);
        self
    }

    #[must_use]
    pub fn with_config(mut self, config: impl Into<PathBuf>) -> Self {
        self.config = Some(config.into());
        self
    }

    /// Refuses, spawning nothing, when no config is named.
    fn command(&self, args: &[&str]) -> Result<Cmd, MailError> {
        let Some(config) = &self.config else {
            return Err(MailError::Unreachable(
                "this deployment has no mail index".to_owned(),
            ));
        };
        Ok(indexed_by(Cmd::new(&self.binary).args(args), Some(config)))
    }

    /// Raw bytes: notmuch copies a message's bytes into its JSON unchanged, so the answer need
    /// not be UTF-8; each reader decodes it (`message::Text`).
    fn run(&self, args: &[&str]) -> Result<Vec<u8>, MailError> {
        Ok(succeed(&self.command(args)?)
            .map_err(|e| MailError::Unreachable(e.to_string()))?
            .stdout)
    }

    /// From the index alone.
    fn newest_ids(&self, query: &str, limit: usize) -> Result<Vec<String>, MailError> {
        let limit_flag = format!("--limit={limit}");
        let raw = self.run(&[
            "search",
            "--format=json",
            "--output=messages",
            "--sort=newest-first",
            &limit_flag,
            query,
        ])?;
        parse_id_array(&raw)
    }

    fn thread_ids(&self, query: &str) -> Result<Vec<String>, MailError> {
        let raw = self.run(&["search", "--format=json", "--output=threads", query])?;
        parse_id_array(&raw)
    }

    /// The kinds of held value the text layers of `message`'s PDF attachments name.
    fn attached_kinds(
        &self,
        message: Option<&mail_parser::Message<'_>>,
    ) -> Result<held_value::Kinds, MailError> {
        message
            .into_iter()
            .flat_map(mail_parser::Message::attachments)
            .try_fold(held_value::Kinds::empty(), |kinds, part| {
                Ok(match Enclosure::sniff(part.contents()) {
                    Some(Enclosure::Pdf) => {
                        kinds.join(&self.attached.kinds(part.contents(), &self.pdftotext)?)
                    }
                    Some(Enclosure::Image(_)) | None => kinds,
                })
            })
    }

    fn load_messages(&self, query: &str) -> Result<BTreeMap<String, CanonicalMessage>, MailError> {
        let raw = self.run(&["show", "--format=json", "--body=false", query])?;
        let mut messages: BTreeMap<String, CanonicalMessage> = BTreeMap::new();
        for msg in message::matched(&raw)? {
            // A file that vanished since notmuch named it (a concurrent sync) costs one row.
            let Some(bytes) = std::fs::read(&msg.file).present().map_err(|failed| {
                MailError::Unreachable(format!("reading {}: {failed}", msg.file.display()))
            })?
            else {
                continue;
            };
            let hash = dedup::canonical_hash(&bytes);
            let values = held::values(&bytes, &[]);
            let parsed = mail_parser::MessageParser::default().parse(&bytes);
            let sender = parsed
                .as_ref()
                .and_then(mail_parser::Message::from)
                .and_then(|a| a.iter().next())
                .and_then(|a| a.address.as_ref())
                .map(|s| s.trim().to_lowercase())
                .unwrap_or_default();
            let title = parsed
                .as_ref()
                .and_then(mail_parser::Message::subject)
                .unwrap_or_default()
                .to_owned();
            let written = written_at(msg.timestamp);
            let holder = held_value::Holder::Message(msg.id.clone());
            let (sender, title) = (
                held_value::mask(&sender, &holder, &values),
                held_value::mask(&title, &holder, &values),
            );
            let held = values.kinds().join(&self.attached_kinds(parsed.as_ref())?);
            let source = Source {
                account: self.account_for(&msg.file),
                container: container_of(&msg.tags),
                native_id: msg.id,
                path: msg.file,
            };
            messages
                .entry(hash.clone())
                .and_modify(|m| {
                    m.written = m.written.max(written);
                    m.add_source(source.clone());
                })
                .or_insert_with(|| CanonicalMessage {
                    hash,
                    sender,
                    title,
                    written,
                    held,
                    primary: source,
                    also: Vec::new(),
                });
        }
        for message in messages.values() {
            self.located
                .record(&message.hash, &message.primary.native_id)?;
        }
        Ok(messages)
    }

    /// `--include-html` is required: without it an html-only message arrives empty.
    fn show_query(&self, query: &str) -> Result<Vec<Shown>, MailError> {
        let raw = self.run(&["show", "--format=json", "--include-html", query])?;
        message::matched(&raw)?.into_iter().map(shown_of).collect()
    }

    /// Unquoted because the id is notmuch's own.
    fn show_by_native_id(&self, id: &str) -> Result<Option<Shown>, MailError> {
        Ok(self.show_query(&format!("id:{id}"))?.into_iter().next())
    }

    /// The notmuch id recorded for the one listed hash `prefix` begins.
    pub fn locate(&self, prefix: &HashPrefix) -> Result<Resolved<String>, MailError> {
        self.located.resolve(prefix)
    }

    fn shown_by(&self, id: &str) -> Result<Lookup, MailError> {
        let shown = |found: Option<Shown>| found.map_or(Lookup::Absent, Lookup::Shown);
        if let Some(found) = self.show_by_native_id(id)? {
            return Ok(Lookup::Shown(found));
        }
        let Some(prefix) = HashPrefix::parse(id) else {
            return Ok(Lookup::Absent);
        };
        Ok(match self.locate(&prefix)? {
            Resolved::Unlisted => Lookup::Absent,
            Resolved::One(_, native) => shown(self.show_by_native_id(&native)?),
            Resolved::Ambiguous(ambiguous) => Lookup::Ambiguous(ambiguous),
        })
    }

    fn resolve_show(&self, id: &str) -> Result<Option<Shown>, MailError> {
        match self.shown_by(id)? {
            Lookup::Shown(shown) => Ok(Some(shown)),
            Lookup::Absent => Ok(None),
            Lookup::Ambiguous(ambiguous) => Err(MailError::Query(ambiguous.to_string())),
        }
    }

    /// Read on every call because other processes write it; `None` on a device with no key,
    /// whose rows say so rather than fail.
    fn load_state(&self) -> Result<Option<Known>, MailError> {
        self.ledger.read_if_keyed().map_err(MailError::Unreachable)
    }

    /// The account whose maildir `path` lives under, or `""` (the one spelling of absence).
    fn account_for(&self, path: &Path) -> String {
        let Ok(relative) = path.strip_prefix(&self.mail_root) else {
            return String::new();
        };
        let Some(std::path::Component::Normal(subdir)) = relative.components().next() else {
            return String::new();
        };
        let subdir = subdir.to_string_lossy();
        self.accounts
            .accounts()
            .iter()
            .find(|a| a.subdir == subdir)
            .map(|a| a.email.to_string())
            .unwrap_or_default()
    }

    fn account_named(&self, address: Option<&str>) -> Result<Option<&MailAccount>, MailError> {
        match address {
            None => Ok(None),
            Some(addr) => self
                .accounts
                .named(addr)
                .map(Some)
                .ok_or_else(|| MailError::Absent {
                    kind: "account",
                    name: addr.to_owned(),
                }),
        }
    }

    /// The first `limit` rows of `query` that follow `before`.
    ///
    /// A row is a hash, and stands at its newest copy. So a page reads every message from the
    /// instant of its oldest letter up to [`COPIES_APART`] above the cursor: a copy above the
    /// cursor puts its row on an earlier page, and every letter of the oldest instant is there to
    /// be ordered by hash. While copies leave the page short, it reaches further down.
    fn recent(
        &self,
        query: &str,
        limit: usize,
        before: Option<&Cursor>,
    ) -> Result<Vec<MailRow>, MailError> {
        let from = before.map(|cursor| stamp_of(cursor.date()));
        let below = match from {
            None => query.to_owned(),
            Some(at) => narrowed(query, &format!("date:@0..@{at}")),
        };
        let above = from.map_or_else(String::new, |at| format!("@{}", at + COPIES_APART));
        let state = self.load_state()?;
        let mut wanted = limit;
        loop {
            let ids = self.newest_ids(&below, wanted)?;
            let exhausted = ids.len() < wanted;
            let floor = match ids.last() {
                Some(oldest) if !exhausted => self.stamp(oldest)?,
                Some(_) | None => 0,
            };
            let messages =
                self.load_messages(&narrowed(query, &format!("date:@{floor}..{above}")))?;
            let rows: Vec<MailRow> = newest(messages, None)
                .iter()
                .map(|m| row_of(m, state.as_ref()))
                .filter(|row| before.is_none_or(|before| row.cursor() > *before))
                .take(limit)
                .collect();
            if exhausted || rows.len() == limit {
                return Ok(rows);
            }
            wanted = wanted.saturating_mul(2);
        }
    }

    /// The instant notmuch holds for the message `id` of its own.
    fn stamp(&self, id: &str) -> Result<i64, MailError> {
        let query = by_id_query([id]);
        let raw = self.run(&["show", "--format=json", "--body=false", &query])?;
        Ok(message::matched(&raw)?
            .first()
            .map_or(0, |message| message.timestamp))
    }
}

impl Notmuch {
    fn summary_of(message: &CanonicalMessage) -> verbs::Summary {
        let primary = &message.primary;
        verbs::Summary {
            hash: message.hash.clone(),
            id: primary.native_id.clone(),
            sender: message.sender.clone(),
            title: message.title.clone(),
            timestamp: message.written.map(verbs::shown_timestamp),
            container: primary.container.clone(),
            sources: message.sources(),
            held: message.held,
        }
    }

    fn summaries_of(
        messages: BTreeMap<String, CanonicalMessage>,
        limit: Option<usize>,
    ) -> Vec<verbs::Summary> {
        newest(messages, limit)
            .iter()
            .map(Self::summary_of)
            .collect()
    }

    /// Any notmuch query as the agent's summaries, newest first.
    pub fn summaries(
        &self,
        query: &str,
        limit: Option<usize>,
    ) -> Result<Vec<verbs::Summary>, MailError> {
        Ok(Self::summaries_of(self.load_messages(query)?, limit))
    }

    /// The triage queue: inbox mail whose hash `state.json` has not seen. Gated on the hash, not
    /// the unread flag; the 14-day floor only bounds a re-tag flood (the fetch window is 7 days).
    pub fn queue(
        &self,
        state: &Known,
        limit: Option<usize>,
    ) -> Result<Vec<verbs::Summary>, MailError> {
        let mut all: BTreeMap<String, CanonicalMessage> = BTreeMap::new();
        for account in self.accounts.accounts() {
            let query = format!("tag:inbox and date:14d.. and {}", account.query());
            all.extend(self.load_messages(&query)?);
        }
        let fresh: BTreeMap<String, CanonicalMessage> = all
            .into_iter()
            .filter(|(hash, message)| {
                state.decided(hash).is_none() && !state.is_noise(&message.sender)
            })
            .collect();
        Ok(Self::summaries_of(fresh, limit))
    }

    /// The message whose canonical hash is exactly `hash`, found by the locator its listing
    /// recorded, so a marked message answers as a queued one does.
    pub(crate) fn summary_of_hash(&self, hash: &str) -> Result<Option<verbs::Summary>, MailError> {
        let Some(prefix) = HashPrefix::parse(hash) else {
            return Ok(None);
        };
        let native = match self.locate(&prefix)? {
            Resolved::One(found, native) if found == hash => native,
            Resolved::One(..) | Resolved::Unlisted | Resolved::Ambiguous(_) => return Ok(None),
        };
        let query = by_id_query(std::iter::once(native.as_str()));
        if query.is_empty() {
            return Ok(None);
        }
        Ok(self.load_messages(&query)?.get(hash).map(Self::summary_of))
    }

    /// One message in full, by notmuch id or by canonical hash (bridged through the listed
    /// hashes' locators, since notmuch indexes only `Message-ID`s).
    pub(crate) fn full_message(&self, id: &str) -> Result<verbs::Show, MailError> {
        Ok(match self.shown_by(id)? {
            Lookup::Shown(shown) => verbs::Show::Shown(Self::message_of(shown)),
            Lookup::Absent => verbs::Show::NotFound { id: id.to_owned() },
            Lookup::Ambiguous(ambiguous) => verbs::Show::Ambiguous(ambiguous),
        })
    }

    fn message_of(shown: Shown) -> verbs::Message {
        verbs::Message {
            id: shown.id,
            tags: shown.tags,
            headers: shown.headers.into_iter().collect(),
            body: shown.body,
            links: shown
                .links
                .into_iter()
                .map(|link| verbs::Link {
                    url: link.url,
                    label: link.label,
                })
                .collect(),
        }
    }

    /// The message `id` names, as `show` prints it and as it is stored.
    fn one(&self, id: &str) -> Result<(Shown, CanonicalMessage), MailError> {
        let absent = || MailError::Absent {
            kind: "message",
            name: id.to_owned(),
        };
        let shown = self.resolve_show(id)?.ok_or_else(absent)?;
        let messages = self.load_messages(&by_id_query([shown.id.as_str()]))?;
        let message = messages.into_values().next().ok_or_else(absent)?;
        Ok((shown, message))
    }

    /// The raw maildir file behind `id`, since notmuch's JSON never carries a binary part.
    fn raw_bytes(&self, id: &str) -> Result<Vec<u8>, MailError> {
        std::fs::read(&self.one(id)?.1.primary.path)
            .map_err(|failed| MailError::Unreachable(failed.to_string()))
    }

    /// The file notmuch holds for the message `id`, its first when it holds several, and that
    /// file's size; `None` when it holds none.
    fn file_of(&self, id: &str) -> Result<Option<(PathBuf, u64)>, MailError> {
        let query = by_id_query(std::iter::once(id));
        if query.is_empty() {
            return Ok(None);
        }
        let listed = self.run(&["search", "--output=files", "--duplicate=1", &query])?;
        let listed = String::from_utf8_lossy(&listed);
        let Some(path) = listed.lines().map(str::trim).find(|line| !line.is_empty()) else {
            return Ok(None);
        };
        let path = PathBuf::from(path);
        let size = std::fs::metadata(&path)
            .map_err(|failed| MailError::Unreachable(failed.to_string()))?
            .len();
        Ok(Some((path, size)))
    }

    /// At most `limit + 1` bytes of the file at `path`, so a file that grew since it was
    /// measured reads as longer than `limit` and no further.
    fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>, MailError> {
        use std::io::Read as _;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|file| file.take(limit.saturating_add(1)).read_to_end(&mut bytes))
            .map_err(|failed| MailError::Unreachable(failed.to_string()))?;
        Ok(bytes)
    }

    /// Hash every message the index holds and record where each lives; answers how many. It
    /// reads every file once.
    pub fn locate_all(&self) -> Result<usize, MailError> {
        Ok(self.load_messages("*")?.len())
    }
}

/// A row plus what a page needs: thread, whitelisted headers, clipped body, filtered links.
fn full(
    message: &CanonicalMessage,
    shown: Option<&Shown>,
    state: Option<&Known>,
    thread: String,
) -> MailMessage {
    let raw_body = shown.map_or("", |s| s.body.as_str());
    let (body, truncated) = clip(raw_body, MAX_BODY_CHARS);
    let headers = shown
        .map(|s| {
            let pairs: Vec<(String, String)> = s
                .headers
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            headers_of(&pairs)
        })
        .unwrap_or_default();
    let links = shown
        .map(|s| web_links(s.links.clone()))
        .unwrap_or_default();
    MailMessage {
        row: row_of(message, state),
        thread,
        headers,
        body,
        truncated,
        links,
    }
}

/// One content hash and every place it was seen; its row shows the first appearance read.
struct CanonicalMessage {
    hash: String,
    sender: String,
    title: String,
    written: Option<DateTime<Utc>>,
    /// The kinds of held value its text and its PDF attachments name.
    held: held_value::Kinds,
    primary: Source,
    also: Vec<Source>,
}

impl CanonicalMessage {
    fn add_source(&mut self, source: Source) {
        if self.primary != source && !self.also.contains(&source) {
            self.also.push(source);
        }
    }

    fn sources(&self) -> usize {
        1 + self.also.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Source {
    account: String,
    container: String,
    native_id: String,
    path: PathBuf,
}

/// The last second the wire can spell, 9999-12-31T23:59:59.
const LAST_STAMP: i64 = 253_402_300_799;

/// How far apart in seconds two copies of one hash can be: one calendar day, written in any two
/// zones.
const COPIES_APART: i64 = 50 * 60 * 60;

/// notmuch's timestamp as a row's date.
fn written_at(stamp: i64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp(stamp.min(LAST_STAMP), 0).filter(|_| stamp > 0)
}

/// A row's date as notmuch's timestamp.
fn stamp_of(date: Option<DateTime<Utc>>) -> i64 {
    date.map_or(0, |at| at.timestamp())
}

/// The first `limit` of `messages` in a listing's order ([`Cursor`]); `None` for all of them.
fn newest(
    messages: BTreeMap<String, CanonicalMessage>,
    limit: Option<usize>,
) -> Vec<CanonicalMessage> {
    let mut ordered: Vec<CanonicalMessage> = messages.into_values().collect();
    ordered.sort_by_cached_key(|m| Cursor::new(m.written, m.hash.clone()));
    ordered.truncate(limit.unwrap_or(usize::MAX));
    ordered
}

fn row_of(message: &CanonicalMessage, state: Option<&Known>) -> MailRow {
    let disposition = state.map_or(suzatary_mail::mail::Disposed::Unkeyed, |state| {
        state.decided(&message.hash).map_or(
            suzatary_mail::mail::Disposed::Undecided,
            suzatary_mail::mail::Disposed::from,
        )
    });
    let primary = &message.primary;
    MailRow {
        hash: message.hash.clone(),
        id: primary.native_id.clone(),
        sender: message.sender.clone(),
        subject: message.title.clone(),
        date: message.written,
        container: primary.container.clone(),
        account: primary.account.clone(),
        disposition,
        held: message.held,
    }
}

/// notmuch tags that describe state, not a folder.
const STATE_TAGS: [&str; 10] = [
    "new",
    "unread",
    "attachment",
    "signed",
    "encrypted",
    "flagged",
    "replied",
    "sent",
    "draft",
    "inbox",
];

/// A message's home folder: `"inbox"` if tagged, else its first non-state tag, else `"inbox"`.
fn container_of(tags: &[String]) -> String {
    if tags.iter().any(|t| t == "inbox") {
        return "inbox".to_owned();
    }
    tags.iter()
        .find(|t| !STATE_TAGS.contains(&t.as_str()))
        .cloned()
        .unwrap_or_else(|| "inbox".to_owned())
}

/// `notmuch search`'s flat array of ids; any other shape is refused.
fn parse_id_array(raw: &[u8]) -> Result<Vec<String>, MailError> {
    let text = message::Text::of(raw);
    let ids: Vec<String> = serde_json::from_str(text.as_str()).map_err(|e| {
        MailError::Unreachable(format!("notmuch's id list was not an array of ids: {e}"))
    })?;
    match ids.iter().find(|id| text.lost(id)) {
        Some(id) => Err(message::unnamed(id)),
        None => Ok(ids),
    }
}

enum Lookup {
    Shown(Shown),
    /// Also when a listed hash matches and notmuch no longer holds its message.
    Absent,
    /// A prefix more than one listed hash begins with.
    Ambiguous(Ambiguous),
}

/// One `notmuch show` message, shared by the message and thread paths so a thread costs one call.
struct Shown {
    id: String,
    /// Printed only in the agent's `show` answer.
    tags: Vec<String>,
    headers: HashMap<String, String>,
    body: String,
    links: Vec<MailLink>,
}

/// A shown message as a model may read it: every identity number a placeholder (`held_value`).
fn shown_of(msg: NotmuchMessage) -> Result<Shown, MailError> {
    let (shown, values) = unmasked(msg)?;
    let holder = held_value::Holder::Message(shown.id.clone());
    let mask = |text: &str| held_value::mask(text, &holder, &values);
    Ok(Shown {
        headers: shown
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), mask(value)))
            .collect(),
        body: mask(&shown.body),
        links: shown
            .links
            .iter()
            .map(|link| MailLink {
                url: mask(&link.url),
                label: mask(&link.label),
            })
            .collect(),
        id: shown.id,
        tags: shown.tags,
    })
}

/// A shown message as notmuch shows it, and its held values: its file's, then the header values
/// by name and the body, as the mask counts them. A file gone gives the shown texts' alone.
fn unmasked(msg: NotmuchMessage) -> Result<(Shown, held_value::Values), MailError> {
    let raw = std::fs::read(&msg.file)
        .present()
        .map_err(|failed| {
            MailError::Unreachable(format!("reading {}: {failed}", msg.file.display()))
        })?
        .unwrap_or_default();
    let body = msg.body.unwrap_or_default();
    let shown = Shown {
        id: msg.id,
        tags: msg.tags,
        headers: msg.headers,
        body: text::body_text(&body),
        links: text::extract_links(&body),
    };
    let mut named: Vec<(&String, &String)> = shown.headers.iter().collect();
    named.sort();
    let texts: Vec<&str> = named
        .into_iter()
        .map(|(_, value)| value.as_str())
        .chain(std::iter::once(shown.body.as_str()))
        .collect();
    let values = held::values(&raw, &texts);
    Ok((shown, values))
}

/// A notmuch query naming exactly these ids; an id with a quote or whitespace is dropped rather
/// than escaped, since notmuch's own ids never carry one.
pub(crate) fn by_id_query<'a>(ids: impl IntoIterator<Item = &'a str>) -> String {
    ids.into_iter()
        .filter(|id| !id.contains('"') && !id.chars().any(char::is_whitespace))
        .map(|id| format!("id:\"{id}\""))
        .collect::<Vec<_>>()
        .join(" or ")
}

fn scoped_query(query: &str, account: Option<&MailAccount>) -> String {
    match account {
        None => query.to_owned(),
        Some(a) => narrowed(query, &format!("({})", a.query())),
    }
}

/// The letters of `query` that `term` holds too. `*` is every letter only when it stands alone.
fn narrowed(query: &str, term: &str) -> String {
    if query.trim() == "*" {
        term.to_owned()
    } else {
        format!("({query}) and {term}")
    }
}

fn inbox_query(account: Option<&MailAccount>) -> String {
    scoped_query("tag:inbox", account)
}

impl Reveal for Notmuch {
    fn value(&self, message: &str, ordinal: u16) -> Result<Option<held_value::Shown>, MailError> {
        let query = by_id_query(std::iter::once(message));
        if query.is_empty() {
            return Ok(None);
        }
        let raw = self.run(&["show", "--format=json", "--include-html", &query])?;
        let Some(msg) = message::matched(&raw)?.into_iter().next() else {
            return Ok(None);
        };
        let (_, values) = unmasked(msg)?;
        Ok(values
            .get(ordinal)
            .map(|(kind, value)| held_value::Shown::new(kind, value)))
    }

    fn original(&self, message: &str, size: u64) -> Result<Reopened, MailError> {
        Ok(match self.file_of(message)? {
            None => Reopened::Gone,
            Some((_, now)) if now != size => Reopened::Resized,
            Some((path, _)) => {
                let raw = Self::read_file(&path, size)?;
                if raw.len() as u64 == size {
                    Reopened::Read(forwarded::original(raw))
                } else {
                    Reopened::Resized
                }
            }
        })
    }
}

impl Mailbox for Notmuch {
    fn accounts(&self) -> Vec<String> {
        self.accounts
            .accounts()
            .iter()
            .map(|a| a.email.to_string())
            .collect()
    }

    fn addresses(&self) -> Vec<String> {
        let mut own = self.accounts();
        own.extend(self.accounts.sendable());
        own.sort();
        own.dedup();
        own
    }

    fn inbox(
        &self,
        account: Option<&str>,
        limit: usize,
        before: Option<Cursor>,
    ) -> Result<Vec<MailRow>, MailError> {
        let account = self.account_named(account)?;
        self.recent(&inbox_query(account), limit, before.as_ref())
    }

    fn search(
        &self,
        query: &Query,
        account: Option<&str>,
        limit: usize,
        before: Option<Cursor>,
    ) -> Result<Vec<MailRow>, MailError> {
        let account = self.account_named(account)?;
        self.recent(
            &scoped_query(query.as_str(), account),
            limit,
            before.as_ref(),
        )
    }

    fn message(&self, id: &str) -> Result<MailMessage, MailError> {
        let (shown, message) = self.one(id)?;
        let query = by_id_query([shown.id.as_str()]);
        let thread = self.thread_ids(&query)?.into_iter().next().ok_or_else(|| {
            MailError::Unreachable(format!("notmuch names no thread for {}", shown.id))
        })?;
        let state = self.load_state()?;
        Ok(full(&message, Some(&shown), state.as_ref(), thread))
    }

    fn thread(&self, thread: &str, limit: usize) -> Result<Vec<MailMessage>, MailError> {
        let query = format!("thread:{thread}");
        let messages = self.load_messages(&query)?;
        let ordered = newest(messages, Some(limit));

        let shown = self.show_query(&query)?;
        let by_native: HashMap<&str, &Shown> = shown.iter().map(|s| (s.id.as_str(), s)).collect();
        let state = self.load_state()?;

        // The newest `limit`, shown oldest first: the end of a thread is what is being read.
        Ok(ordered
            .iter()
            .rev()
            .map(|m| {
                let native = m.primary.native_id.as_str();
                full(
                    m,
                    by_native.get(native).copied(),
                    state.as_ref(),
                    thread.to_owned(),
                )
            })
            .collect())
    }

    fn rows_named(&self, names: &[Named]) -> Result<Vec<Option<MailRow>>, MailError> {
        // Every hash is found by the locator its listing recorded and read in one query.
        let mut hashes: Vec<Option<(String, String)>> = Vec::with_capacity(names.len());
        for name in names {
            hashes.push(match name {
                Named::Mail(hash) => match self.locate(&HashPrefix::from(hash))? {
                    Resolved::One(found, native) => Some((found, native)),
                    Resolved::Unlisted | Resolved::Ambiguous(_) => None,
                },
                Named::Thread(_) => None,
            });
        }
        let query = by_id_query(hashes.iter().flatten().map(|(_, native)| native.as_str()));
        let messages = if query.is_empty() {
            BTreeMap::new()
        } else {
            self.load_messages(&query)?
        };
        let state = self.load_state()?;
        let mut rows = Vec::with_capacity(names.len());
        for (name, hash) in names.iter().zip(hashes) {
            rows.push(match (name, hash) {
                (Named::Mail(_), Some((hash, _))) => {
                    messages.get(&hash).map(|m| row_of(m, state.as_ref()))
                }
                (Named::Mail(_), None) => None,
                (Named::Thread(id), _) => self
                    .load_messages(&format!("thread:{}", id.as_str()))?
                    .values()
                    .min_by_key(|m| m.written)
                    .map(|m| row_of(m, state.as_ref())),
            });
        }
        Ok(rows)
    }

    fn attachments(&self, id: &str) -> Result<Vec<AttachmentMeta>, MailError> {
        Ok(attachments::list(&self.raw_bytes(id)?))
    }

    fn stored(&self, id: &str, cap: u64) -> Result<Stored, MailError> {
        let (path, size) = self.file_of(id)?.ok_or_else(|| MailError::Absent {
            kind: "message",
            name: id.to_owned(),
        })?;
        if size > cap {
            return Ok(Stored::TooLarge { size });
        }
        let raw = Self::read_file(&path, cap)?;
        Ok(if raw.len() as u64 > cap {
            Stored::TooLarge {
                size: raw.len() as u64,
            }
        } else {
            Stored::Recorded(forwarded::stored(id, &raw))
        })
    }

    fn attachment(&self, id: &str, name: &str) -> Result<AttachmentFile, MailError> {
        let bytes = self.raw_bytes(id)?;
        let (mime, content) = attachments::find(&bytes, name).ok_or_else(|| MailError::Absent {
            kind: "attachment",
            name: name.to_owned(),
        })?;
        Ok(AttachmentFile {
            name: name.to_owned(),
            mime,
            content,
        })
    }

    fn read_attachment(&self, id: &str, name: &str) -> Result<FileRead, MailError> {
        let file = self.attachment(id, name)?;
        let source = HeldFile::Mail {
            message: id.to_owned(),
            name: name.to_owned(),
        };
        read_of(&source, name, &file.mime, file.content, &self.pdftotext)
            .map_err(MailError::Unreachable)
    }
}

/// A file read for the model, a PDF with its `pdftotext` layer; `Err` is a `pdftotext` failure,
/// a fact about the box, not the file.
pub fn read_of(
    file: &HeldFile,
    name: &str,
    mime: &str,
    content: Vec<u8>,
    pdftotext: &suzatary_io_local::pdftotext::Pdftotext,
) -> Result<FileRead, String> {
    FileRead::of(file, name, mime, content, |pdf| pdftotext.read(pdf))
}

/// A maildir indexed by the real notmuch, for the tests of this module and of the corpus.
#[cfg(test)]
pub(crate) mod fixture {
    use super::{Cmd, Notmuch, Roster, located};

    /// `files` written under `root/Mail` and indexed by the real notmuch under their own config,
    /// new mail tagged `tags` (`;`-separated), account `ada@example.test` reading `ada/`.
    pub(crate) fn indexed(
        root: &std::path::Path,
        tags: &str,
        files: &[(&str, String)],
    ) -> (Notmuch, suzatary_io_local::state::Ledger) {
        let mail = root.join("Mail");
        for leaf in ["ada/Inbox/cur", "ada/Inbox/new", "ada/Inbox/tmp"] {
            std::fs::create_dir_all(mail.join(leaf)).expect("a leaf");
        }
        for (path, text) in files {
            let path = mail.join(path);
            std::fs::create_dir_all(path.parent().expect("a file in a folder")).expect("a leaf");
            std::fs::write(&path, text).expect("a message");
        }
        let config = root.join("notmuch-config");
        std::fs::write(
            &config,
            format!(
                "[database]\npath={}\nhook_dir={}\n[user]\nname=Ada\n\
                 primary_email=ada@example.test\n[new]\ntags={tags}\n",
                mail.display(),
                root.join("hooks").display()
            ),
        )
        .expect("a notmuch config");
        suzatary_io_access::run::succeed(
            &Cmd::new("notmuch")
                .arg("new")
                .env("NOTMUCH_CONFIG", &config),
        )
        .expect("indexed");
        let roster = Roster::new(vec![suzatary_testkit::world::mail::plugged(
            "ada@example.test",
            "ada",
        )])
        .expect("a roster");
        let keyed = suzatary_io_local::state::Ledger::new(
            root.join("state.json"),
            root.join("local/mail.json"),
            || {
                Ok(suzatary_mail::mail::dedup_key::DedupKey::of(
                    &suzatary_base::capability::Secret::new("12".repeat(32)),
                )
                .expect("a key"))
            },
        );
        let mailbox = Notmuch::new(
            &mail,
            keyed.clone(),
            located::Located::open(root.join("located")),
            roster,
        )
        .with_config(&config);
        (mailbox, keyed)
    }

    /// Whether the real notmuch is on PATH; a test that needs it says so when it is not.
    pub(crate) fn notmuch_present(test: &str) -> bool {
        let present = suzatary_io_access::run::run(&Cmd::new("notmuch").arg("--version")).is_ok();
        if !present {
            eprintln!("notmuch is not on PATH: {test} is not run");
        }
        present
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use suzatary_held::held_value::{Handle, Holder};
    use suzatary_held::redact::Kind;

    /// Synthetic numbers no person holds: SSN area 000, ITIN area 912, an EIN of zeros.
    const SSN: &str = "000-12-3456";
    const ITIN: &str = "912-70-1234";
    const EIN: &str = "00-0000001";
    const PASSPORT: &str = "X12345678";
    const A_NUMBER: &str = "A-012-345-678";

    /// A sent, an inbound and a clean message under `root`.
    fn indexed(root: &std::path::Path) -> Notmuch {
        let sent = format!(
            "From: ada@example.test\nTo: counsel@example.test\nSubject: ITIN {ITIN}\n\
         Message-ID: <form-1@example.test>\nDate: Mon, 06 Mar 2023 10:00:00 +0000\n\n\
         My SSN is {SSN}; the zebra form is attached.\n"
        );
        let inbound = format!(
            "From: counsel@example.test\nTo: ada@example.test\nSubject: filed\n\
         Message-ID: <in-1@example.test>\nDate: Tue, 07 Mar 2023 10:00:00 +0000\n\n\
         The trust's EIN: {EIN} is on the yak filing.\n\
         Passport No. {PASSPORT}, A-Number {A_NUMBER}.\n"
        );
        let clean = "From: counsel@example.test\nTo: ada@example.test\nSubject: thanks\n\
                 Message-ID: <ok-1@example.test>\nDate: Wed, 08 Mar 2023 10:00:00 +0000\n\n\
                 Received with thanks, ibex 123456789.\n";
        fixture::indexed(
            root,
            "new",
            &[
                ("ada/Sent/cur/1:2,S", sent),
                ("ada/Inbox/cur/2:2,S", inbound),
                ("ada/Inbox/cur/3:2,S", clean.to_owned()),
                ("ada/Inbox/cur/4:2,S", scanned()),
            ],
        )
        .0
    }

    /// Every reading holds placeholders and never a number, the box's own index still finds the
    /// number, a handle reveals its value, and a clean message reads as it is.
    #[test]
    fn every_reading_holds_placeholders_and_a_handle_reveals_its_value() {
        if !fixture::notmuch_present("the real-index half of held values") {
            return;
        }
        let scratch = suzatary_testkit::scratch("mailbox");
        let mailbox = indexed(scratch.path());
        let query = |text: &str| Query::new(text).expect("a query");

        assert_eq!(
            mailbox.newest_ids(SSN, 5).expect("a search"),
            vec!["form-1@example.test"]
        );

        let readings: Vec<String> = vec![
            serde_json::to_string(
                &mailbox
                    .search(&query("zebra or yak or ibex"), None, 10, None)
                    .expect("rows"),
            )
            .expect("JSON"),
            serde_json::to_string(&mailbox.message("form-1@example.test").expect("a message"))
                .expect("JSON"),
            serde_json::to_string(&mailbox.message("in-1@example.test").expect("a message"))
                .expect("JSON"),
            serde_json::to_string(&mailbox.thread("form-1@example.test", 10).ok()).expect("JSON"),
            serde_json::to_string(&mailbox.summaries("folder:ada/Sent", None).expect("rows"))
                .expect("JSON"),
            serde_json::to_string(&mailbox.full_message("form-1@example.test").expect("shown"))
                .expect("JSON"),
            serde_json::to_string(&mailbox.full_message("in-1@example.test").expect("shown"))
                .expect("JSON"),
        ];
        for reading in &readings {
            for number in [SSN, ITIN, EIN, PASSPORT, A_NUMBER, "012345678"] {
                assert!(!reading.contains(number), "{number} in {reading}");
            }
        }
        let all = readings.join("\n");
        for placeholder in [
            "[SSN ending 3456 · tap to show · held:",
            "[ITIN ending 1234 · tap to show · held:",
            "[EIN ending 0001 · tap to show · held:",
            "[passport · tap to show · held:",
            "[A-number ending 5678 · tap to show · held:",
        ] {
            assert!(all.contains(placeholder), "{placeholder} in {all}");
        }

        let handles: std::collections::BTreeSet<String> =
            regex::Regex::new(r"held:[A-Za-z0-9_-]+\.[0-9]+")
                .expect("a literal pattern")
                .find_iter(&all)
                .map(|found| found.as_str().to_owned())
                .collect();
        let revealed: std::collections::BTreeSet<String> = handles
            .iter()
            .map(|text| {
                let Ok(Handle::Value(place)) = Handle::parse(text) else {
                    panic!("{text} is no value's handle");
                };
                let Holder::Message(message) = place.holder() else {
                    panic!("{text} names no message");
                };
                mailbox
                    .value(message, place.ordinal())
                    .expect("read")
                    .unwrap_or_else(|| panic!("{text} is gone"))
                    .into_string()
            })
            .collect();
        assert_eq!(
            revealed,
            [SSN, ITIN, EIN, PASSPORT, A_NUMBER]
                .into_iter()
                .map(str::to_owned)
                .collect()
        );

        let shown = mailbox.message("ok-1@example.test").expect("the clean one");
        assert_eq!(
            shown.body.trim_end(),
            "Received with thanks, ibex 123456789."
        );
        assert_eq!(shown.row.subject, "thanks");
        for (message, ordinal) in [
            ("ok-1@example.test", 0),
            ("form-1@example.test", 9),
            ("no\"such@example.test", 0),
        ] {
            assert_eq!(mailbox.value(message, ordinal).expect("read"), None);
        }
    }

    /// A message no listing has printed is not found by its hash until `locate_all`.
    #[test]
    fn locating_all_records_a_hash_no_listing_printed() {
        if !fixture::notmuch_present("the rebuild of the locators") {
            return;
        }
        let scratch = suzatary_testkit::scratch("mailbox");
        let text = "From: counsel@example.test\nTo: ada@example.test\nSubject: cited\n\
                    Message-ID: <cited-1@example.test>\nDate: Wed, 08 Mar 2023 10:00:00 +0000\n\n\
                    Cited by a todo.\n";
        let (mailbox, _) = fixture::indexed(
            scratch.path(),
            "new",
            &[("ada/Inbox/cur/1:2,S", text.to_owned())],
        );
        let hash = dedup::canonical_hash(text.as_bytes());
        assert_eq!(
            mailbox.full_message(&hash).expect("answers"),
            verbs::Show::NotFound { id: hash.clone() }
        );
        assert_eq!(mailbox.locate_all().expect("located"), 1);
        let verbs::Show::Shown(shown) = mailbox.full_message(&hash[..8]).expect("answers") else {
            panic!("the cited message is found once located");
        };
        assert_eq!(shown.id, "cited-1@example.test");
    }

    /// A recent inbox message the queue lists, as a file for `fixture::indexed`.
    fn arrived(id: &str) -> (String, String) {
        let text = format!(
            "From: Bulk@Example.test\nTo: ada@example.test\nSubject: an offer\n\
             Message-ID: <{id}>\nDate: {}\n\nBuy now.\n",
            chrono::Utc::now().to_rfc2822()
        );
        (format!("ada/Inbox/cur/{id}:2,S"), text)
    }

    /// `noise_add` finds every message by this lookup, so a queued row, the same message after
    /// `mark`, and a hash that is no whole hash of a listed message must each answer as the verb needs.
    #[test]
    fn summary_of_hash_finds_a_message_the_queue_listed_before_and_after_a_mark() {
        if !fixture::notmuch_present("the lookup of a message by its hash") {
            return;
        }
        let scratch = suzatary_testkit::scratch("mailbox");
        let (path, text) = arrived("offer-1@example.test");
        let (mailbox, ledger) = fixture::indexed(scratch.path(), "inbox", &[(&path, text.clone())]);
        let hash = dedup::canonical_hash(text.as_bytes());

        // Not listed yet: no locator is recorded, so the hash is unknown. The verb takes a hash
        // `new` or `search` printed, and printing records the locator.
        assert_eq!(mailbox.summary_of_hash(&hash).expect("answers"), None);

        let known = ledger.read().expect("a ledger");
        let queued = mailbox.queue(&known, None).expect("a queue");
        assert_eq!(queued.len(), 1);
        assert_eq!(
            mailbox.summary_of_hash(&hash).expect("answers").as_ref(),
            queued.first()
        );

        let decision = suzatary_triage::mail::state::Decision::of(
            suzatary_triage::mail::state::Disposition::Noise,
            None,
        )
        .expect("a noise decision");
        let kept = suzatary_triage::mail::local_state::Kept::default();
        ledger
            .write(&known.mark(&hash, decision, kept))
            .expect("marked");
        let known = ledger.read().expect("a ledger");
        assert!(mailbox.queue(&known, None).expect("a queue").is_empty());
        assert_eq!(
            mailbox.summary_of_hash(&hash).expect("answers").as_ref(),
            queued.first(),
            "a marked message is the row it was"
        );

        for refused in [&hash[..12], &"0".repeat(64), "?"] {
            assert_eq!(mailbox.summary_of_hash(refused).expect("answers"), None);
        }
    }

    /// A message whose words name no number and whose PDF attachment names an ITIN.
    fn scanned() -> String {
        use base64::Engine as _;
        let pdf = suzatary_testkit::pdf::minimal_pdf(&format!("ITIN {ITIN}"));
        format!(
            "From: counsel@example.test\nTo: ada@example.test\nSubject: the okapi scan\n\
         Message-ID: <pdf-1@example.test>\nDate: Thu, 09 Mar 2023 10:00:00 +0000\n\
         MIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=XX\n\n--XX\n\
         Content-Type: text/plain\n\nThe okapi scan is attached.\n--XX\n\
         Content-Type: application/pdf; name=scan.pdf\n\
         Content-Disposition: attachment; filename=scan.pdf\n\
         Content-Transfer-Encoding: base64\n\n{}\n--XX--\n",
            base64::engine::general_purpose::STANDARD.encode(pdf)
        )
    }

    /// A search row and the agent's row name the kinds of held value and hold none of them.
    #[test]
    fn a_search_row_names_the_kinds_its_message_holds_and_no_value() {
        if suzatary_io_access::run::run(&Cmd::new("notmuch").arg("--version")).is_err() {
            eprintln!("notmuch is not on PATH: the real-index half of held values is not run");
            return;
        }
        let scratch = suzatary_testkit::scratch("mailbox");
        let mailbox = indexed(scratch.path());
        let query = Query::new("zebra or yak or ibex").expect("a query");
        let rows = mailbox.search(&query, None, 10, None).expect("rows");
        let kinds: Vec<(&str, Vec<Kind>)> = rows
            .iter()
            .map(|row| (row.id.as_str(), row.held.iter().collect()))
            .collect();
        assert_eq!(
            kinds,
            vec![
                ("ok-1@example.test", vec![]),
                (
                    "in-1@example.test",
                    vec![Kind::Ein, Kind::Passport, Kind::ANumber]
                ),
                ("form-1@example.test", vec![Kind::Ssn, Kind::Itin]),
            ]
        );
        let summaries = mailbox
            .summaries("zebra or yak or ibex", None)
            .expect("rows");
        assert_eq!(summaries.len(), rows.len());
        for summary in &summaries {
            assert!(
                rows.iter()
                    .any(|row| row.id == summary.id && row.held == summary.held),
                "{summary:?}"
            );
        }
        let printed = format!(
            "{}{}",
            serde_json::to_string(&rows).expect("JSON"),
            serde_json::to_string(&summaries).expect("JSON")
        );
        let scan = mailbox
            .search(&Query::new("okapi").expect("a query"), None, 10, None)
            .expect("rows");
        assert_eq!(
            scan.iter()
                .map(|row| row.held.iter().collect())
                .collect::<Vec<Vec<Kind>>>(),
            vec![vec![Kind::Itin]],
            "a PDF attachment's kinds are its row's"
        );
        assert!(!serde_json::to_string(&scan).expect("JSON").contains(ITIN));
        for number in [SSN, ITIN, EIN, PASSPORT, A_NUMBER, "012345678"] {
            assert!(!printed.contains(number), "{number} in {printed}");
        }
    }

    /// A ledger no test here reads: its key never resolves.
    fn ledger() -> suzatary_io_local::state::Ledger {
        suzatary_io_local::state::Ledger::new(
            "/tmp/state.json".into(),
            "/tmp/local/mail.json".into(),
            || Err("no key in this test".to_owned()),
        )
    }

    #[test]
    fn a_message_counts_each_place_it_was_seen_once() {
        let at = |account: &str| Source {
            account: account.to_owned(),
            container: "inbox".to_owned(),
            native_id: format!("{account}-1"),
            path: PathBuf::from(format!("/mail/{account}/cur/1")),
        };
        let mut message = CanonicalMessage {
            hash: "ab".repeat(32),
            sender: "ada@example.test".to_owned(),
            title: "Hello".to_owned(),
            written: None,
            held: held_value::Kinds::empty(),
            primary: at("one"),
            also: Vec::new(),
        };
        for source in [at("two"), at("one"), at("three"), at("two")] {
            message.add_source(source);
        }
        let row = Notmuch::summary_of(&message);
        assert_eq!(row.sources, 3);
        assert_eq!(row.id, "one-1");
    }

    fn roster(accounts: Vec<MailAccount>) -> Roster {
        Roster::new(accounts).expect("a roster")
    }

    #[test]
    fn by_id_query_drops_a_quoted_or_whitespace_id() {
        let ids = ["abc123", "has space", "has\"quote", "def456"];
        assert_eq!(by_id_query(ids), "id:\"abc123\" or id:\"def456\"");
        assert_eq!(by_id_query(std::iter::empty()), "");
    }

    #[test]
    fn a_configured_notmuch_carries_notmuch_config_as_an_explicit_env_var() {
        let nm = Notmuch::new(
            "/tmp/mail",
            ledger(),
            located::Located::open("/tmp/located"),
            roster(vec![]),
        )
        .with_binary("notmuch")
        .with_config("/tmp/notmuch-config");
        let command = nm
            .command(&["search"])
            .expect("a configured Notmuch builds a command");
        assert_eq!(
            command
                .env
                .iter()
                .find(|(key, _)| key == "NOTMUCH_CONFIG")
                .and_then(|(_, value)| value.as_deref()),
            Some(std::ffi::OsStr::new("/tmp/notmuch-config")),
            "NOTMUCH_CONFIG must be the capability's own value, not left to the process environment"
        );
        assert!(
            command.pass.iter().all(|name| !name.starts_with("NOTMUCH")),
            "NOTMUCH_DATABASE from the process environment would name another index: {:?}",
            command.pass
        );
    }

    #[test]
    fn an_unconfigured_notmuch_refuses_a_search_without_spawning_anything() {
        // A nonexistent binary: the refusal must come from the missing config, not a spawn.
        let nm = Notmuch::new(
            "/tmp/mail",
            ledger(),
            located::Located::open("/tmp/located"),
            roster(vec![]),
        )
        .with_binary("/definitely/not/a/real/notmuch/binary");
        let Err(err) = nm.command(&["search"]) else {
            panic!("no config named means no command built");
        };
        assert_eq!(
            err.to_string(),
            "the mail index could not be read: this deployment has no mail index"
        );
    }
    /// `count` messages of about 4 KB under `ada/Inbox`, minutes apart, every twentieth with a PDF.
    fn generated(count: usize) -> Vec<(String, String)> {
        use base64::Engine as _;
        let pdf = base64::engine::general_purpose::STANDARD
            .encode(suzatary_testkit::pdf::minimal_pdf("Invoice 42"));
        let filler = "The quarterly figures are attached for review. ".repeat(85);
        (0..count)
            .map(|n| {
                let date = chrono::DateTime::from_timestamp(
                    1_700_000_000 + i64::try_from(n).expect("small") * 60,
                    0,
                )
                .expect("a date")
                .to_rfc2822();
                let head = format!(
                    "From: sender{n}@example.test\nTo: ada@example.test\nSubject: report {n}\n\
                     Message-ID: <m{n}@example.test>\nDate: {date}\n"
                );
                let text = if n % 20 == 0 {
                    format!(
                        "{head}MIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=XX\n\n\
                         --XX\nContent-Type: text/plain\n\n{filler}\n--XX\n\
                         Content-Type: application/pdf; name=a.pdf\n\
                         Content-Disposition: attachment; filename=a.pdf\n\
                         Content-Transfer-Encoding: base64\n\n{pdf}\n--XX--\n"
                    )
                } else {
                    format!("{head}\n{filler}\n")
                };
                (format!("ada/Inbox/cur/{n}:2,S"), text)
            })
            .collect()
    }

    /// One list over a generated maildir (`MAIL_ROWS_MESSAGES` messages, 3,000 by default): the
    /// time of each step and the bytes of the files it read.
    #[test]
    #[ignore = "a measurement, run by hand: it indexes thousands of messages"]
    fn measure_one_list_over_a_generated_maildir() {
        let count: usize = std::env::var("MAIL_ROWS_MESSAGES")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(3000);
        let files = generated(count);
        let borrowed: Vec<(&str, String)> =
            files.iter().map(|(p, t)| (p.as_str(), t.clone())).collect();
        let scratch = suzatary_testkit::scratch("mailbox-measure");
        let (mailbox, _) = fixture::indexed(scratch.path(), "inbox", &borrowed);
        let bytes = |ids: &[String]| -> u64 {
            ids.iter()
                .map(|id| mailbox.file_of(id).expect("a file").expect("held").1)
                .sum()
        };
        let median = |read: &dyn Fn() -> Vec<String>| {
            let mut spans: Vec<(std::time::Duration, Vec<String>)> = (0..7)
                .map(|_| {
                    let start = std::time::Instant::now();
                    let ids = read();
                    (start.elapsed(), ids)
                })
                .collect();
            spans.sort_by_key(|(span, _)| *span);
            spans.swap_remove(3)
        };
        let report = |label: &str, read: &dyn Fn() -> Vec<String>, reads_files: bool| {
            let (span, ids) = median(read);
            let read_bytes = if reads_files { bytes(&ids) } else { 0 };
            eprintln!(
                "{label}: median {span:?}, {} rows, {read_bytes} bytes read",
                ids.len()
            );
        };
        let rows = |rows: Vec<MailRow>| rows.into_iter().map(|row| row.id).collect();
        report(
            "list of 50",
            &|| rows(mailbox.inbox(None, 50, None).expect("rows")),
            true,
        );
        report(
            "every message (summaries)",
            &|| {
                let all = mailbox.summaries("tag:inbox", None).expect("rows");
                all.into_iter().map(|summary| summary.id).collect()
            },
            true,
        );
        report(
            "notmuch alone: the ids and the shows",
            &|| {
                let ids = mailbox.newest_ids("tag:inbox", 50).expect("ids");
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                let raw = mailbox
                    .run(&["show", "--format=json", "--body=false", &by_id_query(refs)])
                    .expect("show");
                message::matched(&raw)
                    .expect("matched")
                    .into_iter()
                    .map(|shown| shown.id)
                    .collect()
            },
            false,
        );
    }

    /// One message of `ada`'s inbox: its file, its `Message-ID` from `n`.
    fn letter(n: u8, subject: &str, date: &str) -> (String, String) {
        (
            format!("ada/Inbox/cur/{n}:2,S"),
            format!(
                "From: counsel@example.test\nTo: ada@example.test\nSubject: {subject}\n\
                 Message-ID: <letter-{n}@example.test>\nDate: {date}\n\nHello.\n"
            ),
        )
    }

    /// Letters from three zones, two of one second, one with no zone, two copies under one
    /// hash, and one whose date does not parse, each page size over them: the pages in turn are
    /// the whole list, newest instant first.
    #[test]
    fn load_more_pages_join_into_the_whole_list() {
        if !fixture::notmuch_present("the paging of the inbox") {
            return;
        }
        let scratch = suzatary_testkit::scratch("paging");
        let written = [
            ("west", "Mon, 06 Mar 2023 15:47:00 -0800"),
            ("east", "Tue, 07 Mar 2023 07:30:00 +0800"),
            ("utc", "Mon, 06 Mar 2023 23:40:00 +0000"),
            ("tie one", "Mon, 06 Mar 2023 23:35:00 +0000"),
            ("tie two", "Mon, 06 Mar 2023 15:35:00 -0800"),
            ("tie three", "Tue, 07 Mar 2023 07:35:00 +0800"),
            ("twice", "Mon, 06 Mar 2023 22:00:00 +0000"),
            ("no zone", "Mon, 06 Mar 2023 20:00:00"),
            ("twice", "Mon, 06 Mar 2023 10:00:00 +0000"),
            ("old", "Sun, 05 Mar 2023 09:00:00 -0800"),
            ("unreadable", "some day"),
        ];
        let files: Vec<(String, String)> = (0..)
            .zip(written)
            .map(|(n, (subject, date))| letter(n, subject, date))
            .collect();
        let files: Vec<(&str, String)> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.clone()))
            .collect();
        let (mailbox, _) = fixture::indexed(scratch.path(), "inbox", &files);

        let whole = mailbox.inbox(None, 100, None).expect("the inbox");
        let listed: Vec<String> = whole
            .iter()
            .map(|row| {
                row.date
                    .map_or_else(String::new, |at| at.format("%m-%dT%H:%M").to_string())
            })
            .collect();
        assert_eq!(
            listed,
            [
                "03-06T23:47",
                "03-06T23:40",
                "03-06T23:35",
                "03-06T23:35",
                "03-06T23:35",
                "03-06T23:30",
                "03-06T22:00",
                "03-06T20:00",
                "03-05T17:00",
                "",
            ],
            "the reader's instants, newest first"
        );

        for size in 1..=written.len() {
            let mut paged = Vec::new();
            let mut before = None;
            loop {
                let page = mailbox.inbox(None, size, before).expect("a page");
                let more = page.len() == size;
                before = page.last().map(MailRow::cursor);
                paged.extend(page);
                if !more || paged.len() > written.len() {
                    break;
                }
            }
            assert_eq!(paged, whole, "pages of {size}");
        }

        let every = Query::new("*").expect("a query");
        let found = mailbox.search(&every, None, 50, None).expect("a search");
        assert_eq!(found, whole, "a search for every letter");
    }
}
