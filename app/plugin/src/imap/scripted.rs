//! A scripted IMAP server under the real `imap` client: folders held in memory, every command
//! logged, and any command it does not know answered `BAD`. Every IMAP reader's tests run over it.

use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use chrono::{Datelike as _, NaiveDate};
use suzatary_mail::mail::imap::{Criteria, Key};

use super::{Connected, Endpoint, SessionError};
use suzatary_services::plugin::Grant;

/// Each command as the client sent it, without its tag. The sign-in's credentials are logged as
/// `XOAUTH2 user=<user>` or `LOGIN <user>`, never with the token or the password.
pub type Log = Arc<Mutex<Vec<String>>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mailbox {
    name: String,
    attributes: String,
    uidvalidity: u32,
    messages: BTreeMap<u32, Held>,
}

/// A message, with the day the server received it, which `SINCE` and `BEFORE` read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Held {
    received: NaiveDate,
    raw: Vec<u8>,
}

impl Mailbox {
    /// UID `n` is the `n`th message, oldest first.
    #[must_use]
    pub fn numbered(name: &str, messages: impl IntoIterator<Item = Vec<u8>>) -> Self {
        Self::holding(name, (1..).zip(messages))
    }

    /// Each message is received on the day its own `Date` header names, as a server that stamps
    /// mail on delivery does; a message with no readable `Date` is received on 1970-01-01.
    #[must_use]
    pub fn holding(name: &str, messages: impl IntoIterator<Item = (u32, Vec<u8>)>) -> Self {
        Self::dated(
            name,
            messages
                .into_iter()
                .map(|(uid, raw)| (uid, dated(&raw), raw)),
        )
    }

    /// Each message with the day the server received it.
    #[must_use]
    pub fn dated(
        name: &str,
        messages: impl IntoIterator<Item = (u32, NaiveDate, Vec<u8>)>,
    ) -> Self {
        Self {
            name: name.to_owned(),
            attributes: "\\HasNoChildren".to_owned(),
            uidvalidity: 7,
            messages: messages
                .into_iter()
                .map(|(uid, received, raw)| (uid, Held { received, raw }))
                .collect(),
        }
    }

    /// The `LIST` attributes, `\HasNoChildren` unless given.
    #[must_use]
    pub fn marked(self, attributes: &str) -> Self {
        Self {
            attributes: attributes.to_owned(),
            ..self
        }
    }

    #[must_use]
    pub fn validity(self, uidvalidity: u32) -> Self {
        Self {
            uidvalidity,
            ..self
        }
    }
}

pub struct Scripted {
    log: Log,
    folders: Vec<Mailbox>,
    opened: Option<usize>,
    waiting: Waiting,
    written: Vec<u8>,
    answer: VecDeque<u8>,
    bearers: Bearers,
}

/// Which bearer tokens `AUTHENTICATE XOAUTH2` takes.
enum Bearers {
    Any,
    Only(String),
}

/// What the next line from the client is.
enum Waiting {
    Command,
    /// The base64 answer to `AUTHENTICATE`'s continuation, under this tag.
    Credentials(String),
    /// `DONE`, ending the `IDLE` of this tag.
    Done(String),
}

impl Scripted {
    #[must_use]
    pub fn new(log: Log, folders: Vec<Mailbox>) -> Self {
        Self {
            log,
            folders,
            opened: None,
            waiting: Waiting::Command,
            written: Vec::new(),
            answer: b"* OK scripted IMAP ready\r\n".iter().copied().collect(),
            bearers: Bearers::Any,
        }
    }

    /// The server, answering `NO` to an `XOAUTH2` sign-in with any bearer but `token`.
    #[must_use]
    pub fn accepting(self, token: &str) -> Self {
        Self {
            bearers: Bearers::Only(token.to_owned()),
            ..self
        }
    }

    /// The server as a connection to `endpoint` that `grant` admits a read on, its greeting
    /// unread.
    pub fn connected(
        self,
        endpoint: &Endpoint,
        grant: &Grant,
    ) -> Result<Connected<Self>, SessionError> {
        Ok(Connected {
            stream: self,
            grant: endpoint.granted(grant)?,
        })
    }

    fn say(&mut self, bytes: &[u8]) {
        self.answer.extend(bytes);
    }

    fn logged(&self, line: String) {
        self.log.lock().expect("the log lock").push(line);
    }

    fn line(&mut self, line: &str) {
        match std::mem::replace(&mut self.waiting, Waiting::Command) {
            Waiting::Credentials(tag) => self.credentials(&tag, line),
            Waiting::Done(tag) => {
                self.logged(line.to_owned());
                self.say(format!("{tag} OK idle done\r\n").as_bytes());
            }
            Waiting::Command => {
                let (tag, command) = line.split_once(' ').expect("a tagged command");
                if let Some(login) = command.strip_prefix("LOGIN ") {
                    self.login(tag, login);
                } else {
                    self.logged(command.to_owned());
                    self.command(tag, command);
                }
            }
        }
    }

    fn credentials(&mut self, tag: &str, line: &str) {
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(line)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok());
        let user = decoded.as_deref().and_then(|text| {
            let (user, rest) = text.strip_prefix("user=")?.split_once('\x01')?;
            let token = rest
                .strip_prefix("auth=Bearer ")?
                .strip_suffix("\x01\x01")?;
            match &self.bearers {
                Bearers::Any => Some(user),
                Bearers::Only(only) => (token == only).then_some(user),
            }
        });
        match user {
            Some(user) => {
                self.logged(format!("XOAUTH2 user={user}"));
                self.say(format!("{tag} OK signed in\r\n").as_bytes());
            }
            None => self.say(format!("{tag} NO not an XOAUTH2 response\r\n").as_bytes()),
        }
    }

    fn login(&mut self, tag: &str, login: &str) {
        let user = login
            .split(' ')
            .next()
            .unwrap_or_default()
            .trim_matches('"');
        self.logged(format!("LOGIN {user}"));
        self.say(format!("{tag} OK signed in\r\n").as_bytes());
    }

    fn command(&mut self, tag: &str, command: &str) {
        let ok = format!("{tag} OK done\r\n");
        let opening = command
            .strip_prefix("EXAMINE ")
            .map(|folder| (folder, "READ-ONLY"))
            .or_else(|| {
                command
                    .strip_prefix("SELECT ")
                    .map(|folder| (folder, "READ-WRITE"))
            });
        if command == "AUTHENTICATE XOAUTH2" {
            self.waiting = Waiting::Credentials(tag.to_owned());
            self.say(b"+ \r\n");
        } else if command.starts_with("LIST ") {
            for folder in self.folders.clone() {
                let line = format!(
                    "* LIST ({}) \"/\" \"{}\"\r\n",
                    folder.attributes, folder.name
                );
                self.say(line.as_bytes());
            }
            self.say(ok.as_bytes());
        } else if let Some((folder, mode)) = opening {
            let name = folder.trim_matches('"');
            self.opened = self.folders.iter().position(|held| held.name == name);
            let answer = match self.opened.map(|at| &self.folders[at]) {
                Some(held) => format!(
                    "* {} EXISTS\r\n* OK [UIDVALIDITY {}] ok\r\n{tag} OK [{mode}] done\r\n",
                    held.messages.len(),
                    held.uidvalidity
                ),
                None => format!("{tag} NO no such folder\r\n"),
            };
            self.say(answer.as_bytes());
        } else if let (Some(at), true) = (self.opened, command.starts_with("UID SEARCH ")) {
            let criteria = command
                .strip_prefix("UID SEARCH ")
                .and_then(Criteria::parse);
            let Some(criteria) = criteria else {
                self.say(format!("{tag} BAD not a search this server reads\r\n").as_bytes());
                return;
            };
            let uids: Vec<String> = self.folders[at]
                .messages
                .iter()
                .filter(|(_, held)| held.matches(&criteria))
                .map(|(uid, _)| uid.to_string())
                .collect();
            self.say(format!("* SEARCH {}\r\n{ok}", uids.join(" ")).as_bytes());
        } else if let (Some(at), Some(rest)) = (self.opened, command.strip_prefix("UID FETCH ")) {
            let (set, query) = rest.split_once(' ').expect("a set and a query");
            let headers = query.contains("HEADER.FIELDS");
            let held = self.folders[at].clone();
            for (seq, uid) in set
                .split(',')
                .filter_map(|uid| uid.parse::<u32>().ok())
                .enumerate()
            {
                let Some(Held { raw, .. }) = held.messages.get(&uid) else {
                    continue;
                };
                let (section, bytes) = if headers {
                    ("BODY[HEADER.FIELDS (FROM SUBJECT DATE)]", header(raw))
                } else {
                    ("BODY[]", raw.as_slice())
                };
                self.say(
                    format!(
                        "* {} FETCH (UID {uid} {section} {{{}}}\r\n",
                        seq + 1,
                        bytes.len()
                    )
                    .as_bytes(),
                );
                self.say(bytes);
                self.say(b")\r\n");
            }
            self.say(ok.as_bytes());
        } else if command.starts_with("UID STORE ") && self.opened.is_some() {
            self.say(ok.as_bytes());
        } else if let (Some(at), "IDLE") = (self.opened, command) {
            self.waiting = Waiting::Done(tag.to_owned());
            let arrived = self.folders[at].messages.len() + 1;
            self.say(format!("+ idling\r\n* {arrived} EXISTS\r\n").as_bytes());
        } else if command == "LOGOUT" {
            self.say(format!("* BYE\r\n{ok}").as_bytes());
        } else {
            self.say(format!("{tag} BAD not scripted\r\n").as_bytes());
        }
    }
}

/// The day a message's `Date` header writes, or 1970-01-01 when it has none a reader can use.
fn dated(raw: &[u8]) -> NaiveDate {
    let (head, _) = split(raw);
    field(head, "Date")
        .and_then(|date| chrono::DateTime::parse_from_rfc2822(&date).ok())
        .and_then(|date| NaiveDate::from_ymd_opt(date.year(), date.month(), date.day()))
        .unwrap_or_default()
}

/// A message's header and its body, split at the first blank line.
fn split(raw: &[u8]) -> (&[u8], &[u8]) {
    let text = raw.windows(4).position(|window| window == b"\r\n\r\n");
    let line = raw.windows(2).position(|window| window == b"\n\n");
    match (text, line) {
        (Some(end), Some(other)) if other < end => raw.split_at(other + 2),
        (Some(end), _) => raw.split_at(end + 4),
        (None, Some(end)) => raw.split_at(end + 2),
        (None, None) => (raw, &[]),
    }
}

/// The value of the header field `name` in `head`, unfolded, when it has one.
fn field(head: &[u8], name: &str) -> Option<String> {
    let text = String::from_utf8_lossy(head);
    let mut value: Option<String> = None;
    for line in text.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some(held) = &mut value {
                held.push(' ');
                held.push_str(line.trim());
            }
        } else if value.is_some() {
            break;
        } else if let Some((found, rest)) = line.split_once(':')
            && found.eq_ignore_ascii_case(name)
        {
            value = Some(rest.trim().to_owned());
        }
    }
    value
}

/// Whether `haystack` holds `needle` as RFC 9051 §6.4.4 reads a search string: a substring, with
/// no regard to case.
fn holds(haystack: &str, needle: &str) -> bool {
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

impl Held {
    /// Whether every key matches. A header key with an empty string matches a message that has
    /// the field at all; `SINCE` takes the day itself and `BEFORE` does not (§6.4.4).
    fn matches(&self, criteria: &Criteria) -> bool {
        let (head, body) = split(&self.raw);
        let in_field =
            |name: &str, text: &str| field(head, name).is_some_and(|value| holds(&value, text));
        criteria.keys().iter().all(|key| match key {
            Key::Since(day) => self.received >= *day,
            Key::Before(day) => self.received < *day,
            Key::From(text) => in_field("From", text.as_str()),
            Key::To(text) => in_field("To", text.as_str()),
            Key::Subject(text) => in_field("Subject", text.as_str()),
            Key::Body(text) => holds(&String::from_utf8_lossy(body), text.as_str()),
        })
    }
}

/// A message's header, through the blank line that ends it.
fn header(raw: &[u8]) -> &[u8] {
    split(raw).0
}

impl Write for Scripted {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.written.extend_from_slice(buf);
        while let Some(end) = self.written.windows(2).position(|w| w == b"\r\n") {
            let line: Vec<u8> = self.written.drain(..end + 2).collect();
            let line = String::from_utf8(line).expect("a command is text");
            self.line(line.trim_end());
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Read for Scripted {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = buf.len().min(self.answer.len());
        for (slot, byte) in buf.iter_mut().zip(self.answer.drain(..n)) {
            *slot = byte;
        }
        Ok(n)
    }
}

impl imap::extensions::idle::SetReadTimeout for Scripted {
    fn set_read_timeout(&mut self, _timeout: Option<Duration>) -> imap::Result<()> {
        Ok(())
    }
}
