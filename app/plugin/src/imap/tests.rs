//! The session's fence, over the scripted server and a TLS listener on this box: what each
//! command puts on the wire, that every literal reaches the call's `Received`, and that a grant
//! that does not admit a read there, an undeclared loopback endpoint or a wrong pin is refused
//! before the greeting is read.

use std::collections::BTreeSet;
use std::io::{ErrorKind, Write as _};
use std::net::TcpListener;
use std::sync::Arc;

use rustls_pki_types::pem::PemObject as _;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::Refusal;
use suzatary_mail::mail::idle::Wake;
use suzatary_mail::mail::imap::{Criteria, ImapError, Key, Owed, Quoted, SyncState, settle};
use suzatary_services::plugin::{Admitted, Grant, Manifest, Reads, Unadmitted};

use super::fenced::Leaves;
use super::scripted::{Log, Mailbox, Scripted};
use super::{
    Endpoint, Fence, Fenced, Field, Marking, Peek, Peeked, Reach, Reading as _, Session,
    SessionError, Trust,
};
use crate::{Credential, Pin};

/// Self-signed, `CA:TRUE`, IP SAN 127.0.0.1: the shape of the Proton Bridge's certificate.
const BRIDGE_CERT: &[u8] = include_bytes!("../../../io-mail/tests/fixtures/bridge-cert.pem");
const BRIDGE_KEY: &[u8] = include_bytes!("../../../io-mail/tests/fixtures/bridge-key.pem");
const OTHER_CERT: &[u8] = include_bytes!("../../../io-mail/tests/fixtures/other-cert.pem");

const ADA: &str = "ada@example.test";

fn message(id: &str) -> Vec<u8> {
    format!(
        "From: Ada <{ADA}>\r\nSubject: {id}\r\nDate: Fri, 25 Sep 2026 10:00:00 +0000\r\n\r\n{id}\r\n"
    )
    .into_bytes()
}

const SERVER: &str = "imap.example.test:993";

/// A device-code flow, as a grant's `flow` spells it.
const DEVICE: &str = r#"{ kind = "device-code", token = "https://login.example.test/token", device = "https://login.example.test/devicecode", client-id = "client-1", scope = "s" }"#;

/// A `[[plugins]]` table that declares `servers` and one grant per `(name, flow, purpose,
/// server)`, parsed as the instance file is.
fn manifest(servers: &[String], grants: &[(&str, &str, &str, &str)]) -> Manifest {
    #[derive(serde::Deserialize)]
    struct Instance {
        #[serde(deserialize_with = "suzatary_services::plugin::manifests")]
        plugins: Vec<Manifest>,
    }
    let quoted: Vec<String> = servers.iter().map(|server| format!("{server:?}")).collect();
    let tables: Vec<String> = grants
        .iter()
        .map(|(name, flow, purpose, server)| {
            format!(
                "[[plugins.grants]]\nname = \"PLUGIN_MAIL_{name}\"\nflow = {flow}\n\
                 purpose = {purpose}\nserver = \"{server}\"\n"
            )
        })
        .collect();
    let text = format!(
        "[[plugins]]\nname = \"mail\"\nfrom = \"data:plugins/mail\"\n\
         component = \"sha256:{zero}\"\nschema = \"sha256:{zero}\"\nservers = [{}]\n{}",
        quoted.join(", "),
        tables.concat(),
        zero = "0".repeat(64),
    );
    toml::from_str::<Instance>(&text)
        .expect("the manifest")
        .plugins
        .remove(0)
}

fn granted<'m>(manifest: &'m Manifest, name: &str) -> &'m Grant {
    let name = format!("PLUGIN_MAIL_{name}");
    manifest
        .allowed()
        .grants()
        .find(|grant| grant.name().as_str() == name)
        .expect("a declared grant")
}

/// One server and three grants on it: a device-code read, a password read, a send.
fn mail() -> Manifest {
    manifest(
        &[SERVER.to_owned()],
        &[
            ("READ", DEVICE, "[\"read\"]", SERVER),
            ("BRIDGE", "\"password\"", "[\"read\", \"send\"]", SERVER),
            ("SEND", DEVICE, "[\"send\"]", SERVER),
        ],
    )
}

/// A read grant `R<i>` for each of `servers`.
fn reading(servers: &[String]) -> Manifest {
    let names: Vec<String> = (0..servers.len()).map(|at| format!("R{at}")).collect();
    let grants: Vec<_> = names
        .iter()
        .zip(servers)
        .map(|(name, server)| (name.as_str(), DEVICE, "[\"read\"]", server.as_str()))
        .collect();
    manifest(servers, &grants)
}

fn endpoint(host: &str, port: u16) -> Endpoint {
    Endpoint::new(host, port, Reach::Public, Trust::Roots).expect("an endpoint")
}

fn value() -> impl FnOnce(&Admitted<Reads>) -> Result<Credential, Refusal> {
    |_| Ok(Credential::Bearer(Secret::new("not-a-token")))
}

fn scripted(log: &Log) -> Scripted {
    Scripted::new(
        log.clone(),
        vec![
            Mailbox::numbered("INBOX", [message("one"), message("two")]),
            Mailbox::numbered("Junk Email", []).marked("\\HasNoChildren \\Junk"),
        ],
    )
}

fn signed_in(log: &Log) -> Session<Scripted> {
    signed_in_over(scripted(log))
}

fn signed_in_over(server: Scripted) -> Session<Scripted> {
    let mail = mail();
    let connected = server
        .connected(&endpoint("imap.example.test", 993), granted(&mail, "READ"))
        .expect("a read grant");
    Session::sign_in(connected, ADA, value()).expect("a sign-in")
}

fn day() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2026, 8, 28).expect("a date")
}

#[test]
fn each_command_puts_on_the_wire_what_the_server_expects() {
    let log = Log::default();
    let mut session = signed_in(&log);
    let listed = session.list().expect("a list");
    assert_eq!(
        listed.iter().find(|folder| folder.junk).map(|f| &f.name),
        Some(&"Junk Email".to_owned())
    );
    session.examine("INBOX").expect("an examine");
    let found = session
        .search(&Criteria::of(vec![Key::Since(day())]))
        .expect("a search");
    assert_eq!(found, vec![1, 2]);
    let whole = session.fetch_peek(&found, Peek::Message).expect("a fetch");
    assert_eq!(
        whole,
        vec![
            Peeked {
                uid: 1,
                bytes: message("one")
            },
            Peeked {
                uid: 2,
                bytes: message("two")
            },
        ]
    );
    let fields = session
        .fetch_peek(
            &[2],
            Peek::Fields(&[Field::From, Field::Subject, Field::Date]),
        )
        .expect("a fetch");
    assert!(message("two").starts_with(&fields[0].bytes));
    assert_eq!(
        session
            .idle(std::time::Duration::from_secs(1))
            .expect("an idle"),
        Wake::Changed
    );
    session.logout().expect("a logout");

    assert_eq!(
        log.lock().expect("the log").clone(),
        [
            "AUTHENTICATE XOAUTH2",
            &format!("XOAUTH2 user={ADA}"),
            "LIST \"\" *",
            "EXAMINE \"INBOX\"",
            "UID SEARCH SINCE 28-Aug-2026",
            "UID FETCH 1,2 (UID BODY.PEEK[])",
            "UID FETCH 2 (UID BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE)])",
            "IDLE",
            "DONE",
            "LOGOUT",
        ]
    );
}

/// A search answers the UIDs whose message matches every key, as RFC 9051 section 6.4.4 reads the
/// keys: `SINCE` includes its day and `BEFORE` does not, a text is found in its own field or in
/// the body with no regard to case, and an empty text finds every message that has the field.
#[test]
fn a_search_answers_only_the_messages_that_match_every_key() {
    let day = |day| chrono::NaiveDate::from_ymd_opt(2026, 11, day).expect("a day");
    let held = |head: &str, body: &str| format!("{head}\r\n\r\n{body}\r\n").into_bytes();
    let folder = Mailbox::dated(
        "INBOX",
        [
            (
                1,
                day(24),
                held(
                    "From: Bo <bo@example.test>\r\nTo: ada@example.test\r\nSubject: Rota",
                    "Early shift?",
                ),
            ),
            (
                2,
                day(25),
                held(
                    "From: shop@example.test\r\nTo: ada@example.test\r\nSubject: Your\r\n INVOICE",
                    "Attached",
                ),
            ),
            (
                3,
                day(27),
                held(
                    "From: Bo <bo@example.test>\r\nSubject: Lunch",
                    "Noon on Friday",
                ),
            ),
        ],
    );
    let mut session = signed_in_over(Scripted::new(Log::default(), vec![folder]));
    session.examine("INBOX").expect("an examine");
    let text = |text| Quoted::new(text).expect("printable text");
    let mut found = |keys: Vec<Key>| session.search(&Criteria::of(keys)).expect("a search");
    for (keys, uids) in [
        (vec![], vec![1, 2, 3]),
        (vec![Key::Since(day(25))], vec![2, 3]),
        (vec![Key::Before(day(25))], vec![1]),
        (vec![Key::Since(day(25)), Key::Before(day(27))], vec![2]),
        (vec![Key::Subject(text("invoice"))], vec![2]),
        (vec![Key::From(text("BO@"))], vec![1, 3]),
        (vec![Key::From(text(""))], vec![1, 2, 3]),
        (vec![Key::To(text(""))], vec![1, 2]),
        (vec![Key::Body(text("friday"))], vec![3]),
        (vec![Key::Body(text("rota"))], vec![]),
        (vec![Key::From(text("bo")), Key::To(text("ada"))], vec![1]),
    ] {
        assert_eq!(found(keys.clone()), uids, "{keys:?}");
    }
}

/// The provenance law admits a message exactly when the session read it as a literal.
#[test]
fn each_literal_lands_in_received_and_the_law_then_admits_it() {
    let log = Log::default();
    let mut session = signed_in(&log);
    session.examine("INBOX").expect("an examine");
    session.fetch_peek(&[1, 2], Peek::Message).expect("a fetch");
    assert_eq!(
        session.received().admit(&[message("one"), message("two")]),
        Ok(())
    );
    let forged = session
        .received()
        .admit(&[message("one"), message("never sent")])
        .expect_err("bytes no literal carried");
    assert_eq!(forged.at, 1);
}

/// The one write: SELECT, the generation checked, one STORE; a changed generation stores
/// nothing.
#[test]
fn a_marking_stores_seen_only_in_the_generation_it_read() {
    let log = Log::default();
    let mail = mail();
    let connected = scripted(&log)
        .connected(&endpoint("imap.example.test", 993), granted(&mail, "READ"))
        .expect("a read grant");
    let mut marking = Marking::sign_in(connected, ADA, value()).expect("a sign-in");
    let owed = |generation: &str| Owed {
        folder: "INBOX".to_owned(),
        generation: generation.to_owned(),
        uids: BTreeSet::from([1, 2]),
    };
    let stale = settle(&mut marking, &owed("8"), SyncState::default());
    assert!(matches!(stale, Err(ImapError::Generation(_))), "{stale:?}");
    let kept = settle(&mut marking, &owed("7"), SyncState::default()).expect("a settle");
    assert_eq!(kept.seen_pushed, BTreeSet::from([1, 2]));
    let sent = log.lock().expect("the log").clone();
    assert_eq!(
        sent[2..],
        [
            "SELECT \"INBOX\"",
            "SELECT \"INBOX\"",
            "UID STORE 1,2 +FLAGS.SILENT (\\Seen)",
        ]
    );
}

/// A name is judged by the addresses it resolves to, and a refused one opens no connection.
#[test]
fn an_undeclared_loopback_endpoint_is_refused_before_any_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
    listener.set_nonblocking(true).expect("non-blocking");
    let port = listener.local_addr().expect("its address").port();
    let hosts = ["127.0.0.1", "localhost", "[::1]", "0.0.0.0", "192.0.2.1"];
    let servers: Vec<String> = hosts.iter().map(|host| format!("{host}:{port}")).collect();
    let grants = reading(&servers);
    for (at, host) in hosts.iter().take(4).enumerate() {
        let host = host.trim_matches(['[', ']']);
        let refused = endpoint(host, port).connect(granted(&grants, &format!("R{at}")));
        assert!(
            matches!(refused, Err(SessionError::UndeclaredLoopback { .. })),
            "{host}: {:?}",
            refused.err()
        );
    }
    assert_eq!(
        listener.accept().map(|_| ()).map_err(|e| e.kind()),
        Err(ErrorKind::WouldBlock),
        "nothing was dialled"
    );
    // Declared on this box, and resolving elsewhere: refused as well. 192.0.2.1 is TEST-NET-1.
    let elsewhere = Endpoint::new("192.0.2.1", port, Reach::Loopback, Trust::Roots)
        .expect("an endpoint")
        .connect(granted(&grants, "R4"));
    assert!(
        matches!(elsewhere, Err(SessionError::NotLoopback { .. })),
        "{:?}",
        elsewhere.err()
    );
}

/// A TLS listener with the Bridge's certificate, which writes a greeting only after a handshake.
fn bridge() -> (u16, std::thread::JoinHandle<Result<(), rustls::Error>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
    let port = listener.local_addr().expect("its address").port();
    let serving = std::thread::spawn(move || {
        let (mut tcp, _) = listener.accept().expect("a connection");
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from_pem_slice(BRIDGE_CERT).expect("the certificate")],
            PrivateKeyDer::from_pem_slice(BRIDGE_KEY).expect("the key"),
        )?;
        let mut tls = rustls::ServerConnection::new(Arc::new(config))?;
        while tls.is_handshaking() {
            tls.complete_io(&mut tcp)
                .map_err(|e| rustls::Error::General(e.to_string()))?;
        }
        let mut stream = rustls::StreamOwned::new(tls, tcp);
        stream
            .write_all(b"* OK greeting\r\n")
            .map_err(|e| rustls::Error::General(e.to_string()))
    });
    (port, serving)
}

fn pinned(pem: &[u8], port: u16) -> Endpoint {
    let pin = Pin::new(CertificateDer::from_pem_slice(pem).expect("the certificate"));
    Endpoint::new("127.0.0.1", port, Reach::Loopback, Trust::Pinned(pin)).expect("an endpoint")
}

fn bridge_grant(port: u16) -> Manifest {
    reading(&[format!("127.0.0.1:{port}")])
}

#[test]
fn a_wrong_pin_is_refused_in_the_handshake_before_the_greeting() {
    let (port, serving) = bridge();
    let grants = bridge_grant(port);
    let refused = pinned(OTHER_CERT, port).connect(granted(&grants, "R0"));
    let Err(SessionError::Tls { why, .. }) = refused else {
        panic!("a handshake refused: {:?}", refused.err());
    };
    assert!(why.contains("not the pinned certificate"), "{why}");
    assert!(
        serving.join().expect("the listener ran").is_err(),
        "no greeting was sent"
    );

    let (port, serving) = bridge();
    let grants = bridge_grant(port);
    assert!(
        pinned(BRIDGE_CERT, port)
            .connect(granted(&grants, "R0"))
            .is_ok()
    );
    assert_eq!(serving.join().expect("the listener ran"), Ok(()));
}

/// A security boundary: a session is opened only on a grant that admits a read at its endpoint.
/// A send grant, or a read grant for another server, is refused before the greeting is read, and
/// against a real endpoint before anything is dialled.
#[test]
fn a_grant_that_does_not_admit_a_read_there_opens_no_session() {
    let mail = mail();
    let log = Log::default();
    let refused = scripted(&log)
        .connected(&endpoint("imap.example.test", 993), granted(&mail, "SEND"))
        .err();
    assert!(
        matches!(
            refused,
            Some(SessionError::Ungranted {
                why: Unadmitted::Purpose { wanted: "read", .. },
                ..
            })
        ),
        "{refused:?}"
    );
    let elsewhere = scripted(&log)
        .connected(&endpoint("other.example.test", 993), granted(&mail, "READ"))
        .err();
    assert!(
        matches!(
            elsewhere,
            Some(SessionError::Ungranted {
                why: Unadmitted::Place { .. },
                ..
            })
        ),
        "{elsewhere:?}"
    );
    assert!(log.lock().expect("the log").is_empty(), "nothing was read");

    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
    listener.set_nonblocking(true).expect("non-blocking");
    let port = listener.local_addr().expect("its address").port();
    let other = bridge_grant(port.wrapping_add(1).max(1));
    let refused = pinned(BRIDGE_CERT, port).connect(granted(&other, "R0"));
    assert!(
        matches!(refused, Err(SessionError::Ungranted { .. })),
        "{:?}",
        refused.err()
    );
    assert_eq!(
        listener.accept().map(|_| ()).map_err(|e| e.kind()),
        Err(ErrorKind::WouldBlock),
        "nothing was dialled"
    );
}

/// The credential is asked for the grant that admitted the connection and spoken as its kind
/// says: a password by `LOGIN`, never logged; a grant that gives none reads nothing from the
/// server.
#[test]
fn a_session_signs_in_with_the_credential_its_grant_gives() {
    let mail = mail();
    let log = Log::default();
    let connected = scripted(&log)
        .connected(
            &endpoint("imap.example.test", 993),
            granted(&mail, "BRIDGE"),
        )
        .expect("a read grant");
    let mut asked = Vec::new();
    let session = Session::sign_in(connected, ADA, |grant: &Admitted<Reads>| {
        asked.push(grant.name().to_string());
        Ok(Credential::Password(Secret::new("bridge-password")))
    })
    .expect("a sign-in");
    session.logout().expect("a logout");
    assert_eq!(asked, ["PLUGIN_MAIL_BRIDGE"]);
    assert_eq!(
        log.lock().expect("the log").clone(),
        [format!("LOGIN {ADA}"), "LOGOUT".to_owned()]
    );

    let log = Log::default();
    let connected = scripted(&log)
        .connected(&endpoint("imap.example.test", 993), granted(&mail, "READ"))
        .expect("a read grant");
    let unset = Session::sign_in(connected, ADA, |grant: &Admitted<Reads>| {
        Err(Refusal::CredentialUnset(grant.name().clone()))
    });
    assert!(
        matches!(&unset, Err(SessionError::Credential(Refusal::CredentialUnset(name))) if name.as_str() == "PLUGIN_MAIL_READ"),
        "{:?}",
        unset.err()
    );
    assert!(log.lock().expect("the log").is_empty());
}

/// An account that declares the leaves `Inbox` and `Sent` (read from `Sent Items`) sees those two
/// names alone: a server that lists `INBOX`, `Sent Items` and `Archive` answers the plugin with the
/// leaves, `examine` of a leaf reaches the server's folder, and the server's own names and the
/// undeclared folder are refused whatever the plugin asks.
#[test]
fn a_fenced_session_shows_the_plugin_leaves_and_examines_the_server_folders() {
    let (inbox, sent, items) = (
        "Inbox".to_owned(),
        "Sent".to_owned(),
        "Sent Items".to_owned(),
    );
    let fence = Fence::Declared(Leaves::new([(&inbox, &inbox), (&sent, &items)]));
    let log = Log::default();
    let server = Scripted::new(
        log.clone(),
        vec![
            Mailbox::numbered("INBOX", [message("one")]),
            Mailbox::numbered("Sent Items", []),
            Mailbox::numbered("Archive", []),
        ],
    );
    let mut session = Fenced::new(signed_in_over(server), fence);
    let listed: Vec<String> = session
        .list()
        .expect("a list")
        .into_iter()
        .map(|folder| folder.name)
        .collect();
    assert_eq!(listed, ["Inbox", "Sent"]);
    session.examine("Inbox").expect("the inbox leaf");
    session.examine("Sent").expect("the renamed leaf");
    let examined: Vec<String> = log
        .lock()
        .expect("the log")
        .iter()
        .filter(|line| line.starts_with("EXAMINE"))
        .cloned()
        .collect();
    assert_eq!(examined, ["EXAMINE \"INBOX\"", "EXAMINE \"Sent Items\""]);
    for refused in ["INBOX", "Sent Items", "Archive"] {
        let error = session.examine(refused).expect_err("not a declared leaf");
        assert!(
            matches!(error, SessionError::Refused { ref what, .. } if *what == format!("EXAMINE {refused}")),
            "{error:?}"
        );
    }
}
