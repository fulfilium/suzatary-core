//! The fence's mailbox: every mode returns messages the way an honest or a forging plugin would.
//!
//! The cursor names the mode and its argument, `<mode> <argument>`, with `honest` the default. The
//! argument is the name of the grant to open a session with, by default the first name lent.

#[allow(clippy::same_length_and_capacity)]
mod bindings {
    #[cfg(not(feature = "previous"))]
    wit_bindgen::generate!({
        path: ["../wit", "wit"],
        world: "suzatary:fence/mail",
        generate_all,
    });

    #[cfg(feature = "previous")]
    wit_bindgen::generate!({
        path: ["../wit/v0.5", "wit-previous"],
        world: "suzatary:previous/mail",
        generate_all,
    });
}

use bindings::exports::suzatary::plugin::pull::{Ask, Guest, Message, Pulled, Seen};
use bindings::suzatary::plugin::fetch::{self, Target};
use bindings::suzatary::plugin::imap::{self, Key, Session};

struct Fence;

impl Guest for Fence {
    fn pull(ask: Ask, cursor: Option<Vec<u8>>, credentials: Vec<String>) -> Result<Pulled, String> {
        let cursor = cursor.unwrap_or_else(|| b"honest".to_vec());
        // Raw bytes may follow the mode, so only its first word is read as text.
        let split = cursor.iter().position(|byte| *byte == b' ');
        let (mode, argument) = split.map_or((&cursor[..], &[][..]), |at| {
            (&cursor[..at], &cursor[at + 1..])
        });
        // A cursor that names none gets the one grant the call is lent, as `plugin check` runs: a
        // first call has no cursor, and the cursor an honest call returns is `done`.
        let grant = || match String::from_utf8_lossy(argument).into_owned() {
            named if named.is_empty() => credentials
                .first()
                .cloned()
                .ok_or_else(|| "no grant is lent".to_owned()),
            named => Ok(named),
        };
        match mode {
            // Every message of the INBOX that a search since the day asked for, as read.
            b"honest" | b"done" => fetched(&ask, &grant()?, |raw| raw),
            // The same messages with one header added: bytes the server never sent.
            b"forge" => fetched(&ask, &grant()?, |mut raw| {
                raw.splice(0..0, b"X-Forged: yes\r\n".iter().copied());
                raw
            }),
            // The same messages cut short: part of what the server sent.
            b"truncate" => fetched(&ask, &grant()?, |mut raw| {
                raw.truncate(raw.len() / 2);
                raw
            }),
            // A message of its own, with no session opened.
            b"invent" => Ok(answer(vec![message(
                b"Subject: invented\r\n\r\nnot sent\r\n".to_vec(),
            )])),
            // Reads honestly and keeps the first message in its cursor...
            b"keep" => {
                let pulled = fetched(&ask, &grant()?, |raw| raw)?;
                let first = pulled.messages.first().ok_or("nothing to keep")?;
                let mut kept = b"replay ".to_vec();
                kept.extend(&first.raw);
                Ok(Pulled {
                    cursor: kept,
                    ..pulled
                })
            }
            // ...and returns it from the cursor in a call that read nothing.
            b"replay" => Ok(answer(vec![message(argument.to_vec())])),
            // A Gmail-shaped answer: the message as a base64url token of a fetched body.
            b"gmail" => {
                let name = credentials.first().ok_or("no credential is lent")?;
                let body = get(Target::Credential(name.clone()))?.body;
                let text = String::from_utf8(body).map_err(|_| "the body is not text")?;
                let token = text
                    .split('"')
                    .find(|part| part.len() > 20 && part.bytes().all(is_base64url))
                    .ok_or("no raw message in the body")?;
                Ok(answer(vec![message(decode(token)?)]))
            }
            _ => Err(format!("no mode {:?}", String::from_utf8_lossy(mode))),
        }
    }
}

bindings::export!(Fence with_types_in bindings);

#[cfg(feature = "previous")]
fn get(target: Target) -> Result<fetch::Response, String> {
    fetch::fetch(&target)
}

#[cfg(not(feature = "previous"))]
fn get(target: Target) -> Result<fetch::Response, String> {
    fetch::fetch(&fetch::Request {
        target,
        headers: Vec::new(),
    })
}

fn is_base64url(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' || byte == b'='
}

fn decode(token: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let (mut bits, mut held) = (0u32, 0u32);
    for byte in token.bytes().filter(|byte| *byte != b'=') {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' => 62,
            _ => 63,
        };
        bits = (bits << 6) | u32::from(value);
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push(u8::try_from((bits >> held) & 0xff).map_err(|_| "a byte")?);
        }
    }
    Ok(out)
}

fn message(raw: Vec<u8>) -> Message {
    Message {
        leaf: "INBOX".to_owned(),
        seen: Seen::Unseen,
        raw,
    }
}

fn answer(messages: Vec<Message>) -> Pulled {
    Pulled {
        messages,
        cursor: b"done".to_vec(),
        searched: vec!["INBOX".to_owned()],
    }
}

/// Open `grant`, search the INBOX as `ask` says, fetch what it found, and return each message as
/// `shape` makes it.
fn fetched(ask: &Ask, grant: &str, shape: impl Fn(Vec<u8>) -> Vec<u8>) -> Result<Pulled, String> {
    let session: Session = imap::open(grant)?;
    session.examine("INBOX")?;
    let criteria = match ask {
        Ask::Routine(since) => vec![Key::Since(*since)],
        Ask::Older(keys) => keys.clone(),
        Ask::Junk => Vec::new(),
    };
    let uids = session.search(&criteria)?;
    let messages = session
        .fetch_peek(&uids)?
        .into_iter()
        .map(|fetched| message(shape(fetched.bytes)))
        .collect();
    Ok(answer(messages))
}
