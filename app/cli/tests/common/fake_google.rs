//! A fake Google on loopback that refreshes a token it was told of and answers the Calendar API.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

pub const CLIENT_ID: &str = "1234-fake.apps.googleusercontent.com";

pub const CLIENT_SECRET: &str = "GOCSPX-fake-client-secret";

pub const ACCESS: &str = "ya29.fake-access";

#[derive(Debug, Default)]
struct Held {
    account: String,
    refresh: BTreeSet<String>,
    /// How many events each calendar answers with, whatever `maxResults` asks.
    events: usize,
    inserted: Vec<serde_json::Value>,
    /// The query string of each insert, in the same order.
    insert_queries: Vec<BTreeMap<String, String>>,
}

#[derive(Clone)]
pub struct FakeGoogle {
    pub base: String,
    held: Arc<Mutex<Held>>,
}

impl FakeGoogle {
    #[must_use]
    pub fn start(port: u16, account: &str) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", port)).expect("binds a loopback port");
        let base = format!("http://{}", listener.local_addr().expect("a bound address"));
        let held = Arc::new(Mutex::new(Held {
            account: account.to_owned(),
            events: 3,
            ..Held::default()
        }));
        let serving = Arc::clone(&held);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let held = Arc::clone(&serving);
                std::thread::spawn(move || {
                    let _ = answer(stream, &held);
                });
            }
        });
        Self { base, held }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Refresh `token` into an access token from now on, as one Google issued.
    pub fn issuing(&self, token: &str) {
        self.held().refresh.insert(token.to_owned());
    }

    pub fn answering_events(&self, count: usize) {
        self.held().events = count;
    }

    #[must_use]
    pub fn inserted(&self) -> Vec<serde_json::Value> {
        self.held().inserted.clone()
    }

    #[must_use]
    pub fn insert_queries(&self) -> Vec<BTreeMap<String, String>> {
        self.held().insert_queries.clone()
    }
}

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: BTreeMap<String, String>,
    pub authorization: Option<String>,
    pub body: Vec<u8>,
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = (bytes[at] == b'%')
            .then(|| bytes.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        if let Some(byte) = escaped {
            out.push(byte);
            at += 3;
        } else {
            out.push(if bytes[at] == b'+' { b' ' } else { bytes[at] });
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[must_use]
pub fn form(text: &str) -> BTreeMap<String, String> {
    text.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(key), decode(value))
        })
        .collect()
}

pub fn read(stream: &TcpStream) -> std::io::Result<Request> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();
    let (mut length, mut authorization) = (0usize, None);
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            match name.to_ascii_lowercase().as_str() {
                "content-length" => length = value.trim().parse().unwrap_or(0),
                "authorization" => authorization = Some(value.trim().to_owned()),
                _ => {}
            }
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let (path, query) = target.split_once('?').unwrap_or((target.as_str(), ""));
    Ok(Request {
        method,
        path: path.to_owned(),
        query: form(query),
        authorization,
        body,
    })
}

pub fn respond(mut stream: TcpStream, status: u16, headers: &[(&str, String)], body: &str) {
    let mut head = format!(
        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n",
        body.len()
    );
    for (name, value) in headers {
        let _ = write!(head, "{name}: {value}\r\n");
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
}

fn refused(stream: TcpStream, error: &str, description: &str) {
    respond(
        stream,
        400,
        &[],
        &serde_json::json!({"error": error, "error_description": description}).to_string(),
    );
}

fn answer(stream: TcpStream, held: &Mutex<Held>) -> std::io::Result<()> {
    let request = read(&stream)?;
    let mut held = held
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match (request.method.as_str(), request.path.as_str()) {
        ("POST", "/token") => token(stream, &request, &mut held),
        (_, path) if path.starts_with("/calendar/v3/") => calendar(stream, &request, &mut held),
        _ => respond(stream, 404, &[], "{}"),
    }
    Ok(())
}

/// The token endpoint: a refresh of a token it was told of.
fn token(stream: TcpStream, request: &Request, held: &mut Held) {
    let fields = form(&String::from_utf8_lossy(&request.body));
    let field = |key: &str| fields.get(key).cloned().unwrap_or_default();
    if field("client_id") != CLIENT_ID || field("client_secret") != CLIENT_SECRET {
        refused(stream, "invalid_client", "The OAuth client was not found.");
        return;
    }
    match field("grant_type").as_str() {
        "refresh_token" if !held.refresh.contains(&field("refresh_token")) => {
            refused(
                stream,
                "invalid_grant",
                "Token has been expired or revoked.",
            );
        }
        "refresh_token" => respond(
            stream,
            200,
            &[],
            &serde_json::json!({"access_token": ACCESS, "expires_in": 3599}).to_string(),
        ),
        _ => refused(stream, "unsupported_grant_type", "Invalid grant_type"),
    }
}

fn calendar(stream: TcpStream, request: &Request, held: &mut Held) {
    if request.authorization.as_deref() != Some(&format!("Bearer {ACCESS}")) {
        respond(stream, 401, &[], r#"{"error": {"code": 401}}"#);
        return;
    }
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/calendar/v3/users/me/calendarList") => respond(
            stream,
            200,
            &[],
            &serde_json::json!({"items": [
                {"id": held.account, "primary": true},
                {"id": "team@group.calendar.example.test"},
            ]})
            .to_string(),
        ),
        ("GET", events) if events.ends_with("/events") => {
            let items: Vec<serde_json::Value> = (0..held.events)
                .map(|n| {
                    serde_json::json!({
                        "id": format!("e{n}"),
                        "iCalUID": format!("e{n}@example.test"),
                        "summary": format!("Meeting {n}"),
                        "start": {"dateTime": "2026-10-19T09:00:00+02:00"},
                        "end": {"dateTime": "2026-10-19T09:30:00+02:00"},
                    })
                })
                .collect();
            respond(
                stream,
                200,
                &[],
                &serde_json::json!({ "items": items }).to_string(),
            );
        }
        ("POST", "/calendar/v3/calendars/primary/events") => {
            let event: serde_json::Value =
                serde_json::from_slice(&request.body).unwrap_or_default();
            let id = event["id"].clone();
            if held.inserted.iter().any(|kept| kept["id"] == id) {
                respond(
                    stream,
                    409,
                    &[],
                    r#"{"error": {"code": 409, "message": "The requested identifier already exists."}}"#,
                );
            } else {
                held.insert_queries.push(request.query.clone());
                held.inserted.push(event);
                respond(
                    stream,
                    200,
                    &[],
                    &serde_json::json!({ "id": id }).to_string(),
                );
            }
        }
        _ => respond(stream, 404, &[], "{}"),
    }
}
