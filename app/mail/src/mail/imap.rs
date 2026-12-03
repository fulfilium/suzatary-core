//! IMAP sync with no I/O: [`pull`] is both `sync` and `backfill`, over a read-only [`Reads`] and a
//! [`Maildir`], with UID commands throughout, never sequence numbers. [`settle`] is the one write,
//! over a [`MarksSeen`].
//!
//! - The file name is `<sha256(raw)[..16]>.u<uid>.ms` plus `:2,S` when read: notmuch keys its
//!   index on the path, so the spelling is fixed.
//! - Read-flag pushback covers only UIDs this state fetched, and each once.

use std::collections::BTreeSet;

use sha2::{Digest, Sha256};

mod criteria;

pub use criteria::{Criteria, Key, Quoted};

#[derive(Debug, thiserror::Error)]
pub enum ImapError {
    /// The server refused, or the connection failed.
    #[error("the mail server refused {what}: {why}")]
    Server {
        /// Which command — "EXAMINE INBOX", "UID FETCH 42".
        what: String,
        why: String,
    },
    /// The session could not be opened: the endpoint, the connection or the TLS handshake.
    #[error("{0}")]
    Unopened(String),
    /// The mailbox reported no UIDVALIDITY, which every server must.
    #[error("{0} reported no UIDVALIDITY")]
    NoUidValidity(String),
    /// The folder's UIDVALIDITY changed between the read and the write, so its UIDs name other
    /// messages now.
    #[error("{0}'s UIDVALIDITY changed during the pull")]
    Generation(String),
    /// The maildir could not be read or written; it is a rebuildable cache.
    #[error("the maildir could not be {what}: {why}")]
    Maildir {
        /// "read" or "written".
        what: &'static str,
        why: String,
    },
    #[error("the sync state could not be {what}: {why}")]
    State {
        /// "read" or "written".
        what: &'static str,
        why: String,
    },
    #[error("{0}")]
    Unauthorised(String),
    /// The account holds no grant, or Microsoft refused it in words only a sign-in answers.
    #[error(transparent)]
    NeedsLogin(crate::mail::oauth::NeedsLogin),
}

impl ImapError {
    #[must_use]
    pub const fn class(&self) -> crate::mail::fault::Fault {
        match self {
            ImapError::NeedsLogin(_) => crate::mail::fault::Fault::NeedsLogin,
            ImapError::Server { .. }
            | ImapError::Unopened(_)
            | ImapError::NoUidValidity(_)
            | ImapError::Generation(_)
            | ImapError::Maildir { .. }
            | ImapError::State { .. }
            | ImapError::Unauthorised(_) => crate::mail::fault::Fault::Unclassified,
        }
    }
}

/// What an `EXAMINE` or `SELECT` answered that this machine needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selected {
    /// The generation every UID below is relative to.
    pub uidvalidity: String,
}

/// The server name of the inbox, which RFC 3501 makes case-insensitive.
pub const INBOX: &str = "INBOX";

/// A session that cannot change the server: it has no command that selects a folder writable or
/// stores, copies, moves, appends or expunges.
pub trait Reads {
    /// `LIST "" "*"`: the name of every folder the server holds.
    fn list(&mut self) -> Result<Vec<String>, ImapError>;

    /// `EXAMINE`: open a folder read-only.
    fn examine(&mut self, folder: &str) -> Result<Selected, ImapError>;

    /// `UID SEARCH`, ascending.
    fn search(&mut self, criteria: &Criteria) -> Result<Vec<u32>, ImapError>;

    /// `UID FETCH <uid> (BODY.PEEK[])`, so reading does not mark it read upstream. `None` when
    /// the message was expunged since the search.
    fn fetch_peek(&mut self, uid: u32) -> Result<Option<Vec<u8>>, ImapError>;
}

/// The routine pull's one write: `\Seen` on mail read on this box.
pub trait MarksSeen {
    /// `SELECT` the owed folder, refuse when its UIDVALIDITY is not the owed generation, and
    /// `UID STORE <uids> +FLAGS.SILENT (\Seen)`.
    fn mark_seen(&mut self, owed: &Owed) -> Result<(), ImapError>;
}

/// Bound to its directory when built, so the core handles no path.
pub trait Maildir {
    /// Write `raw` under `name`, into `new/` when unread and `cur/` otherwise;
    /// idempotent by name, never a second copy.
    fn write(&self, name: &str, unread: bool, raw: &[u8]) -> Result<(), ImapError>;

    /// Every file name under `new/` and `cur/`, in any order; filtering is
    /// `locally_seen_uids`'s, so "read" is one rule.
    fn file_names(&self) -> Result<Vec<String>, ImapError>;
}

/// UIDs are numbers so the persisted sets sort `9` before `10`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SyncState {
    /// The generation the two sets below are relative to. `None` means never
    /// recorded, which [`reconcile`] adopts rather than treats as a mismatch.
    #[serde(default)]
    pub uidvalidity: Option<String>,
    #[serde(default)]
    pub synced: BTreeSet<u32>,
    #[serde(default)]
    pub seen_pushed: BTreeSet<u32>,
}

/// A recorded mismatch drops both UID sets, since every stored UID may now name another
/// message; an unrecorded generation is adopted with nothing dropped.
#[must_use]
pub fn reconcile(state: SyncState, current: &str) -> SyncState {
    match &state.uidvalidity {
        Some(recorded) if recorded != current => SyncState {
            uidvalidity: Some(current.to_owned()),
            synced: BTreeSet::new(),
            seen_pushed: BTreeSet::new(),
        },
        _ => SyncState {
            uidvalidity: Some(current.to_owned()),
            ..state
        },
    }
}

/// How far back the routine INBOX pull reaches, in days: the corpus limit.
pub(crate) const SYNC_WINDOW_DAYS: u64 = 7;

/// Spelled out, not taken from a locale: an IMAP server parses English only.
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// An IMAP `SINCE` date — `dd-Mon-yyyy`.
#[must_use]
pub fn imap_date(date: chrono::NaiveDate) -> String {
    use chrono::Datelike as _;
    let month = MONTHS[(date.month() as usize) - 1];
    format!("{:02}-{month}-{}", date.day(), date.year())
}

#[must_use]
pub fn window_start(today: chrono::NaiveDate) -> chrono::NaiveDate {
    today
        .checked_sub_days(chrono::Days::new(SYNC_WINDOW_DAYS))
        .unwrap_or(chrono::NaiveDate::MIN)
}

/// A content digest, so a refetch rewrites the same file, carrying the UID so a locally-read
/// file can be flagged `\Seen` upstream.
#[must_use]
pub fn maildir_name(raw: &[u8], uid: u32, unread: bool) -> String {
    flagged(format!("{}.u{uid}.ms", digest_stem(raw)), unread)
}

/// The name of a message that came through no IMAP session of this box's: a content digest
/// alone, so landing the same bytes again rewrites one file.
#[must_use]
pub fn landed_name(raw: &[u8], unread: bool) -> String {
    flagged(format!("{}.ms", digest_stem(raw)), unread)
}

fn digest_stem(raw: &[u8]) -> String {
    hex::encode(&Sha256::digest(raw)[..8])
}

fn flagged(name: String, unread: bool) -> String {
    if unread { name } else { format!("{name}:2,S") }
}

/// Files written by another syncer (lieer, mbsync) have none, which is not a failure.
#[must_use]
pub(crate) fn uid_of_maildir_name(name: &str) -> Option<u32> {
    // `.u<digits>.ms`, anywhere in the name — the flags suffix may follow it.
    let after = name.split(".u").nth(1)?;
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() || !after[digits.len()..].starts_with(".ms") {
        return None;
    }
    digits.parse().ok()
}

/// The maildir `S` flag, which notmuch (`synchronize_flags=true`) writes when a message's
/// `unread` tag is removed.
#[must_use]
pub(crate) fn is_seen_name(name: &str) -> bool {
    match name.split_once(":2,") {
        Some((_, flags)) => flags.contains('S'),
        None => false,
    }
}

#[must_use]
pub(crate) fn locally_seen_uids<S: AsRef<str>>(names: &[S]) -> BTreeSet<u32> {
    names
        .iter()
        .filter(|name| is_seen_name(name.as_ref()))
        .filter_map(|name| uid_of_maildir_name(name.as_ref()))
        .collect()
}

/// One pull, of one of the two kinds the syncer runs; every setting a pull has is a function
/// of its kind. Both kinds `EXAMINE` their folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pull {
    /// The routine pull of a triage-input folder, seen or unseen on purpose: the queue is
    /// hash-gated, so mail read on the phone before a sync must still arrive to be triaged
    /// exactly once.
    Window {
        /// Unquoted; the transport quotes it.
        folder: String,
        /// The first day searched, on the owner's calendar.
        since: chrono::NaiveDate,
    },
    /// A pull of a whole server folder into its own maildir leaf, landing read, since it is
    /// history, and owing no flag, so a full-history pull never marks a real mailbox all-read.
    Backfill {
        /// Unquoted; the transport quotes it.
        folder: String,
        /// Fetch at most this many, newest first, for a trial backfill.
        limit: Option<usize>,
    },
}

impl Pull {
    #[must_use]
    pub fn folder(&self) -> &str {
        match self {
            Pull::Window { folder, .. } | Pull::Backfill { folder, .. } => folder,
        }
    }

    #[must_use]
    pub fn criteria(&self) -> Criteria {
        match self {
            Pull::Window { since, .. } => Criteria::of(vec![Key::Since(*since)]),
            Pull::Backfill { .. } => Criteria::all(),
        }
    }

    /// Whether messages land unread, and so enter the triage queue; read-flags are owed upstream
    /// exactly when they do.
    #[must_use]
    pub fn unread(&self) -> bool {
        match self {
            Pull::Window { .. } => true,
            Pull::Backfill { .. } => false,
        }
    }

    #[must_use]
    pub fn limit(&self) -> Option<usize> {
        match self {
            Pull::Window { .. } => None,
            Pull::Backfill { limit, .. } => *limit,
        }
    }
}

/// The `\Seen` flags a pull owes its folder: mail read on this box that this state fetched and
/// has not pushed, in the generation the UIDs belong to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owed {
    pub folder: String,
    pub generation: String,
    pub uids: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pulled {
    pub fetched: usize,
    /// Found by the search and not returned by the fetch; none is recorded as fetched, so the next
    /// pull asks again.
    pub(crate) unreturned: usize,
    pub owed: Owed,
    /// The state to persist, or to [`settle`] first when `owed` is not empty. The caller writes
    /// it; this module decides it.
    pub state: SyncState,
}

/// Run one pull, read-only: every decision here, every effect the capabilities'.
pub fn pull<S: Reads + ?Sized, M: Maildir + ?Sized>(
    session: &mut S,
    maildir: &M,
    state: SyncState,
    plan: &Pull,
) -> Result<Pulled, ImapError> {
    let selected = session.examine(plan.folder())?;
    let state = reconcile(state, &selected.uidvalidity);

    let found = session.search(&plan.criteria())?;
    let mut wanted: Vec<u32> = found
        .into_iter()
        .filter(|uid| !state.synced.contains(uid))
        .collect();
    if let Some(cap) = plan.limit()
        && wanted.len() > cap
    {
        // Newest first: the server answers in ascending UID order.
        wanted.drain(..wanted.len() - cap);
    }

    let asked = wanted.len();
    let mut fetched: BTreeSet<u32> = BTreeSet::new();
    for uid in wanted {
        // A message expunged since the search costs one message, not the run.
        let Some(raw) = session.fetch_peek(uid)? else {
            continue;
        };
        maildir.write(&maildir_name(&raw, uid, plan.unread()), plan.unread(), &raw)?;
        fetched.insert(uid);
    }

    let synced: BTreeSet<u32> = state.synced.union(&fetched).copied().collect();
    let uids = if plan.unread() {
        locally_seen_uids(&maildir.file_names()?)
            .into_iter()
            .filter(|uid| synced.contains(uid) && !state.seen_pushed.contains(uid))
            .collect()
    } else {
        BTreeSet::new()
    };

    Ok(Pulled {
        fetched: fetched.len(),
        unreturned: asked - fetched.len(),
        owed: Owed {
            folder: plan.folder().to_owned(),
            generation: selected.uidvalidity,
            uids,
        },
        state: SyncState { synced, ..state },
    })
}

/// Push what a pull owes, and the state that records it pushed; nothing is sent when nothing is
/// owed.
pub fn settle<W: MarksSeen + ?Sized>(
    writer: &mut W,
    owed: &Owed,
    state: SyncState,
) -> Result<SyncState, ImapError> {
    if owed.uids.is_empty() {
        return Ok(state);
    }
    writer.mark_seen(owed)?;
    Ok(SyncState {
        seen_pushed: state.seen_pushed.union(&owed.uids).copied().collect(),
        ..state
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    fn inbox() -> Pull {
        Pull::Window {
            folder: INBOX.to_owned(),
            since: chrono::NaiveDate::from_ymd_opt(2026, 9, 1).expect("a date"),
        }
    }

    fn backfill(limit: Option<usize>) -> Pull {
        Pull::Backfill {
            folder: "Sent Items".to_owned(),
            limit,
        }
    }

    struct FakeServer {
        uidvalidity: String,
        messages: BTreeMap<u32, Vec<u8>>,
        /// UIDs the server can no longer produce — expunged between the search
        /// and the fetch.
        vanished: BTreeSet<u32>,
        examined: Vec<String>,
        stored_seen: Vec<u32>,
        searched: Vec<String>,
    }

    impl FakeServer {
        fn new(uidvalidity: &str, messages: &[(u32, &str)]) -> Self {
            Self {
                uidvalidity: uidvalidity.to_owned(),
                messages: messages
                    .iter()
                    .map(|(uid, body)| (*uid, body.as_bytes().to_vec()))
                    .collect(),
                vanished: BTreeSet::new(),
                examined: Vec::new(),
                stored_seen: Vec::new(),
                searched: Vec::new(),
            }
        }
    }

    impl Reads for FakeServer {
        fn list(&mut self) -> Result<Vec<String>, ImapError> {
            Ok(vec![INBOX.to_owned()])
        }
        fn examine(&mut self, folder: &str) -> Result<Selected, ImapError> {
            self.examined.push(folder.to_owned());
            Ok(Selected {
                uidvalidity: self.uidvalidity.clone(),
            })
        }
        fn search(&mut self, criteria: &Criteria) -> Result<Vec<u32>, ImapError> {
            self.searched.push(criteria.to_string());
            Ok(self.messages.keys().copied().collect())
        }
        fn fetch_peek(&mut self, uid: u32) -> Result<Option<Vec<u8>>, ImapError> {
            if self.vanished.contains(&uid) {
                return Ok(None);
            }
            Ok(self.messages.get(&uid).cloned())
        }
    }

    impl MarksSeen for FakeServer {
        fn mark_seen(&mut self, owed: &Owed) -> Result<(), ImapError> {
            if owed.generation != self.uidvalidity {
                return Err(ImapError::Generation(owed.folder.clone()));
            }
            self.stored_seen.extend(&owed.uids);
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeMaildir {
        files: RefCell<BTreeMap<String, Vec<u8>>>,
    }

    impl FakeMaildir {
        fn with(names: &[&str]) -> Self {
            let me = Self::default();
            for name in names {
                me.files.borrow_mut().insert((*name).to_owned(), Vec::new());
            }
            me
        }
        fn names(&self) -> Vec<String> {
            self.files.borrow().keys().cloned().collect()
        }
    }

    impl Maildir for FakeMaildir {
        fn write(&self, name: &str, _unread: bool, raw: &[u8]) -> Result<(), ImapError> {
            self.files
                .borrow_mut()
                .insert(name.to_owned(), raw.to_vec());
            Ok(())
        }
        fn file_names(&self) -> Result<Vec<String>, ImapError> {
            Ok(self.names())
        }
    }

    fn state(validity: Option<&str>, synced: &[u32], pushed: &[u32]) -> SyncState {
        SyncState {
            uidvalidity: validity.map(str::to_owned),
            synced: synced.iter().copied().collect(),
            seen_pushed: pushed.iter().copied().collect(),
        }
    }

    /// A pull and its settle, as the routine sync runs them: the state to persist.
    fn synced(
        server: &mut FakeServer,
        maildir: &FakeMaildir,
        held: SyncState,
        plan: &Pull,
    ) -> (Pulled, SyncState) {
        let pulled = pull(server, maildir, held, plan).expect("a pull");
        let kept = settle(server, &pulled.owed, pulled.state.clone()).expect("a settle");
        (pulled, kept)
    }

    #[test]
    fn a_uid_set_survives_exactly_its_own_generation() {
        for (held, server, reconciled) in [
            (
                state(Some("7"), &[1, 2], &[1]),
                "7",
                state(Some("7"), &[1, 2], &[1]),
            ),
            (
                state(Some("7"), &[1, 2], &[1]),
                "8",
                state(Some("8"), &[], &[]),
            ),
            (state(None, &[1], &[]), "7", state(Some("7"), &[1], &[])),
            (SyncState::default(), "7", state(Some("7"), &[], &[])),
        ] {
            assert_eq!(reconcile(held.clone(), server), reconciled, "{held:?}");
        }
    }

    #[test]
    fn the_maildir_name_is_a_content_digest_and_carries_the_uid() {
        let unread = maildir_name(b"hello", 12345, true);
        assert!(unread.ends_with(".u12345.ms"), "{unread}");
        assert_eq!(unread.len(), 16 + ".u12345.ms".len());
        assert_eq!(maildir_name(b"hello", 12345, true), unread);
        assert_ne!(maildir_name(b"hell0", 12345, true), unread);
        assert_eq!(
            maildir_name(b"hello", 12345, false),
            format!("{unread}:2,S")
        );
    }

    #[test]
    fn a_uid_is_read_back_out_of_a_name_with_or_without_flags() {
        assert_eq!(
            uid_of_maildir_name("a1b2c3d4e5f6a7b8.u12345.ms"),
            Some(12345)
        );
        assert_eq!(
            uid_of_maildir_name("a1b2c3d4e5f6a7b8.u12345.ms:2,S"),
            Some(12345)
        );
        // Files another syncer wrote carry none.
        assert_eq!(uid_of_maildir_name("7d05a21f12b7b0fc.ms"), None);
        assert_eq!(uid_of_maildir_name("1752513600.123456.ms:2,S"), None);
        assert_eq!(uid_of_maildir_name("x.unot.ms"), None);
    }

    #[test]
    fn the_seen_flag_is_an_s_in_the_flags_part_and_nowhere_else() {
        assert!(is_seen_name("x.u1.ms:2,S"));
        assert!(is_seen_name("x.u1.ms:2,RS"));
        assert!(!is_seen_name("x.u1.ms"));
        assert!(!is_seen_name("x.u1.ms:2,"));
        assert!(!is_seen_name("x.u1.ms:2,R"));
        // An S in the digest is not a flag.
        assert!(!is_seen_name("Sabcdef.u1.ms"));
    }

    #[test]
    fn a_first_inbox_pull_fetches_everything_the_search_found() {
        let mut server = FakeServer::new("7", &[(1, "one"), (2, "two"), (3, "three")]);
        let maildir = FakeMaildir::default();
        let (done, kept) = synced(&mut server, &maildir, SyncState::default(), &inbox());

        assert_eq!(done.fetched, 3);
        assert!(done.owed.uids.is_empty());
        assert_eq!(kept.synced, [1u32, 2, 3].into_iter().collect());
        assert_eq!(kept.uidvalidity.as_deref(), Some("7"));
        assert_eq!(server.searched, vec!["SINCE 01-Sep-2026".to_owned()]);
        assert_eq!(server.examined, vec![INBOX.to_owned()]);
        assert!(server.stored_seen.is_empty());
        assert_eq!(maildir.names().len(), 3);
    }

    #[test]
    fn a_second_pull_over_the_same_mailbox_fetches_nothing() {
        let mut server = FakeServer::new("7", &[(1, "one"), (2, "two")]);
        let maildir = FakeMaildir::default();
        let (_, first) = synced(&mut server, &maildir, SyncState::default(), &inbox());
        let (again, kept) = synced(&mut server, &maildir, first.clone(), &inbox());
        assert_eq!(again.fetched, 0);
        assert_eq!(kept.synced, first.synced);
    }

    #[test]
    fn an_expunged_message_is_skipped_and_the_rest_still_arrive() {
        let mut server = FakeServer::new("7", &[(1, "one"), (2, "two"), (3, "three")]);
        server.vanished.insert(2);
        let maildir = FakeMaildir::default();
        let (done, kept) = synced(&mut server, &maildir, SyncState::default(), &inbox());
        assert_eq!(done.fetched, 2);
        assert_eq!(
            done.unreturned, 1,
            "the vanished message is counted, not dropped"
        );
        assert_eq!(kept.synced, [1u32, 3].into_iter().collect());
    }

    /// Pushback needs all three: read locally, fetched by this syncer, not
    /// pushed before.
    #[test]
    fn only_locally_read_messages_this_syncer_fetched_are_pushed_once() {
        let mut server = FakeServer::new("7", &[(1, "one"), (2, "two")]);
        // UID 1 was read locally; UID 9 is a read file from another syncer's
        // numbering that this state has never fetched; a file with no UID at
        // all belongs to lieer.
        let maildir = FakeMaildir::with(&[
            "aaaaaaaaaaaaaaaa.u1.ms:2,S",
            "bbbbbbbbbbbbbbbb.u9.ms:2,S",
            "1752513600.7.ms:2,S",
        ]);
        let (first, kept) = synced(&mut server, &maildir, SyncState::default(), &inbox());
        assert_eq!(first.owed.uids, [1u32].into_iter().collect());
        assert_eq!(server.stored_seen, vec![1]);
        assert_eq!(kept.seen_pushed, [1u32].into_iter().collect());

        let (again, _) = synced(&mut server, &maildir, kept, &inbox());
        assert!(again.owed.uids.is_empty());
        assert_eq!(server.stored_seen, vec![1]);
    }

    /// A pull is read-only, so what it owes is pushed only by its settle, and only in the
    /// generation the UIDs came from.
    #[test]
    fn a_settle_refuses_a_generation_the_folder_no_longer_has() {
        let mut server = FakeServer::new("7", &[(1, "one")]);
        let maildir = FakeMaildir::with(&["aaaaaaaaaaaaaaaa.u1.ms:2,S"]);
        let pulled = pull(&mut server, &maildir, SyncState::default(), &inbox()).expect("a pull");
        server.uidvalidity = "8".to_owned();
        let refused = settle(&mut server, &pulled.owed, pulled.state);
        assert!(
            matches!(refused, Err(ImapError::Generation(ref folder)) if folder == INBOX),
            "{refused:?}"
        );
        assert!(server.stored_seen.is_empty());
    }

    /// A backfill lands already-read and owes nothing: one that pushed flags would mark a real
    /// mailbox all-read.
    #[test]
    fn a_backfill_examines_lands_read_and_owes_nothing() {
        let mut server = FakeServer::new("7", &[(1, "one"), (2, "two"), (3, "three")]);
        let maildir = FakeMaildir::with(&["aaaaaaaaaaaaaaaa.u1.ms:2,S"]);
        let (done, kept) = synced(&mut server, &maildir, SyncState::default(), &backfill(None));

        assert_eq!(server.examined, vec!["Sent Items".to_owned()]);
        assert_eq!(server.searched, vec!["ALL".to_owned()]);
        assert_eq!(done.fetched, 3);
        assert!(done.owed.uids.is_empty());
        assert!(server.stored_seen.is_empty());
        assert!(kept.seen_pushed.is_empty());
        // Everything landed read, so none of it is triage input.
        assert!(
            maildir
                .names()
                .iter()
                .filter(|name| name.contains(".u2.") || name.contains(".u3."))
                .all(|name| name.ends_with(":2,S")),
            "{:?}",
            maildir.names()
        );
    }

    #[test]
    fn a_limited_backfill_takes_the_newest() {
        let mut server = FakeServer::new("7", &[(1, "one"), (2, "two"), (3, "three"), (4, "four")]);
        let maildir = FakeMaildir::default();
        let (done, kept) = synced(
            &mut server,
            &maildir,
            SyncState::default(),
            &backfill(Some(2)),
        );
        assert_eq!(done.fetched, 2);
        assert_eq!(kept.synced, [3u32, 4].into_iter().collect());
    }

    /// A UIDVALIDITY reset refetches, since the stored UIDs name other messages.
    #[test]
    fn a_uidvalidity_reset_refetches_the_window() {
        let mut server = FakeServer::new("7", &[(1, "one"), (2, "two")]);
        let maildir = FakeMaildir::default();
        let (first, kept) = synced(&mut server, &maildir, SyncState::default(), &inbox());
        assert_eq!(first.fetched, 2);

        server.uidvalidity = "8".to_owned();
        let (after, kept) = synced(&mut server, &maildir, kept, &inbox());
        assert_eq!(after.fetched, 2);
        assert_eq!(kept.uidvalidity.as_deref(), Some("8"));
        // And the maildir did not grow: the name is the content.
        assert_eq!(maildir.names().len(), 2);
    }

    #[test]
    fn the_state_round_trips_through_json() {
        let held = state(Some("7"), &[3, 1, 2], &[2]);
        let printed = serde_json::to_string(&held).expect("serialises");
        // Numbers, sorted numerically. A set of strings would write 10 before 9.
        assert!(printed.contains("\"synced\":[1,2,3]"), "{printed}");
        let read: SyncState = serde_json::from_str(&printed).expect("parses");
        assert_eq!(read, held);
        // A file missing every field is an empty state, not a refusal.
        assert_eq!(
            serde_json::from_str::<SyncState>("{}").expect("parses"),
            SyncState::default()
        );
    }
}
