//! The SMTP conversation of one [`Submission`], by hand, over the connection its endpoint
//! declares.
//!
//! The Bridge's self-signed certificate is marked as a CA, which webpki refuses as an end entity,
//! and `lettre`'s only escape accepts any certificate. So this speaks the few submission commands
//! a send needs over rustls, which the endpoint's trust drives. What differs between servers is
//! data: the endpoint's trust and reach, the [`Security`], and the [`Credential`], which picks the
//! AUTH mechanism.

use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;

use base64::Engine as _;
use lettre::address::Envelope;
use suzatary_mail::mail::send::{SendError, Step};
use suzatary_plugin::Credential;
use suzatary_plugin::imap::SessionError;
use suzatary_plugin::submission::{Security, Smtp};

const HELLO: &str = "EHLO localhost";

/// # Errors
/// [`SendError::Transport`] naming the [`Step`] that failed, with the server's reply; a connection
/// lost after DATA's go-ahead is [`SendError::Unanswered`], since the server may have taken it;
/// errors name the step, never the line sent, so no secret leaks.
pub(super) fn submit(
    smtp: &Smtp,
    user: &str,
    credential: &Credential,
    envelope: &Envelope,
    mime: &[u8],
) -> Result<(), SendError> {
    let tcp = smtp.dial().map_err(|error| failed(Step::Connect, &error))?;
    let (mut secure, offered) = match smtp.security() {
        Security::Tls => {
            let mut secure = Conversation::new(
                smtp.secure(tcp)
                    .map_err(|error| failed(Step::Tls, &error))?,
            );
            secure.reply(Step::Connect, Expect::Completion)?;
            let offered = secure.command(Step::Connect, HELLO, Expect::Completion)?;
            (secure, offered)
        }
        Security::Starttls => {
            let mut plain = Conversation::new(tcp);
            plain.reply(Step::Connect, Expect::Completion)?;
            plain.command(Step::Connect, HELLO, Expect::Completion)?;
            plain.command(Step::Tls, "STARTTLS", Expect::Completion)?;
            let mut secure = Conversation::new(
                smtp.secure(plain.into_stream()?)
                    .map_err(|error| failed(Step::Tls, &error))?,
            );
            let offered = secure.command(Step::Tls, HELLO, Expect::Completion)?;
            (secure, offered)
        }
    };

    secure.sign_in(credential, user)?;
    let from = envelope
        .from()
        .map_or_else(String::new, ToString::to_string);
    secure.command(
        Step::Mail,
        &format!("MAIL FROM:<{from}>{}", parameters(&offered, envelope, mime)),
        Expect::Completion,
    )?;
    for to in envelope.to() {
        secure.command(Step::Rcpt, &format!("RCPT TO:<{to}>"), Expect::Completion)?;
    }
    secure.command(Step::Data, "DATA", Expect::Intermediate)?;
    secure.send(Step::Message, &data_block(mime), Expect::Completion)?;
    // The message is accepted: a failed QUIT must not report it unsent, or a second tap sends it
    // twice.
    let _ = secure.command(Step::Message, "QUIT", Expect::Completion);
    Ok(())
}

/// The connection could not be made, or secured, at `step`.
fn failed(step: Step, error: &SessionError) -> SendError {
    SendError::Transport {
        step,
        why: error.to_string(),
    }
}

/// The `MAIL FROM` parameters this message needs and the server offered, each only when offered
/// (RFC 6152, RFC 6531).
fn parameters(offered: &Reply, envelope: &Envelope, mime: &[u8]) -> String {
    let non_ascii = |address: &lettre::Address| !AsRef::<str>::as_ref(address).is_ascii();
    let mut parameters = String::new();
    if (envelope.from().is_some_and(non_ascii) || envelope.to().iter().any(non_ascii))
        && offered.offers("SMTPUTF8")
    {
        parameters.push_str(" SMTPUTF8");
    }
    if !mime.is_ascii() && offered.offers("8BITMIME") {
        parameters.push_str(" BODY=8BITMIME");
    }
    parameters
}

/// Which reply class a step expects: 2xx, or 3xx (DATA's "go ahead").
#[derive(Clone, Copy)]
enum Expect {
    Completion,
    Intermediate,
}

impl Expect {
    fn accepts(self, code: u16) -> bool {
        match self {
            Expect::Completion => (200..300).contains(&code),
            Expect::Intermediate => (300..400).contains(&code),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Reply {
    code: u16,
    lines: Vec<String>,
}

impl Reply {
    /// Whether an EHLO reply offers the extension `keyword`; its first line greets and offers
    /// none.
    fn offers(&self, keyword: &str) -> bool {
        self.lines
            .iter()
            .skip(1)
            .filter_map(|line| line.split_whitespace().next())
            .any(|offered| offered.eq_ignore_ascii_case(keyword))
    }
}

impl fmt::Display for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.code, self.lines.join(" / "))
    }
}

/// Read one reply: lines of `DDD-text` continued until a `DDD text` (or a
/// bare `DDD`) ends it.
fn read_reply(reader: &mut impl BufRead) -> Result<Reply, String> {
    let mut lines = Vec::new();
    loop {
        let mut raw = Vec::new();
        let read = reader
            .read_until(b'\n', &mut raw)
            .map_err(|error| error.to_string())?;
        if read == 0 {
            return Err("the connection closed mid-reply".to_owned());
        }
        let text = String::from_utf8_lossy(&raw);
        let line = text.trim_end_matches(['\r', '\n']);
        let code = line
            .get(..3)
            .filter(|digits| digits.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|digits| digits.parse::<u16>().ok())
            .ok_or_else(|| format!("not an SMTP reply: {line:?}"))?;
        let (last, rest) = match line.get(3..4) {
            None => (true, ""),
            Some(" ") => (true, &line[4..]),
            Some("-") => (false, &line[4..]),
            Some(_) => return Err(format!("not an SMTP reply: {line:?}")),
        };
        lines.push(rest.to_owned());
        if last {
            return Ok(Reply { code, lines });
        }
    }
}

/// `mime` as DATA's payload: every line ended by CRLF (a bare LF is
/// normalised), a line starting with `.` given a second one (RFC 5321
/// §4.5.2), and the `.` line that ends it.
fn data_block(mime: &[u8]) -> Vec<u8> {
    let body = mime.strip_suffix(b"\n").unwrap_or(mime);
    let mut out = Vec::with_capacity(mime.len() + mime.len() / 32 + 5);
    for line in body.split(|&byte| byte == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.first() == Some(&b'.') {
            out.push(b'.');
        }
        out.extend_from_slice(line);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b".\r\n");
    out
}

struct Conversation<S> {
    stream: BufReader<S>,
}

impl<S: Read + Write> Conversation<S> {
    fn new(stream: S) -> Self {
        Self {
            stream: BufReader::new(stream),
        }
    }

    fn command(&mut self, step: Step, line: &str, expect: Expect) -> Result<Reply, SendError> {
        self.send(step, format!("{line}\r\n").as_bytes(), expect)
    }

    fn send(&mut self, step: Step, bytes: &[u8], expect: Expect) -> Result<Reply, SendError> {
        let reply = self.exchange(step, bytes)?;
        judge(step, reply, expect)
    }

    fn exchange(&mut self, step: Step, bytes: &[u8]) -> Result<Reply, SendError> {
        let stream = self.stream.get_mut();
        stream
            .write_all(bytes)
            .and_then(|()| stream.flush())
            .map_err(|error| lost(step, &error.to_string()))?;
        self.read(step)
    }

    fn reply(&mut self, step: Step, expect: Expect) -> Result<Reply, SendError> {
        let reply = self.read(step)?;
        judge(step, reply, expect)
    }

    fn read(&mut self, step: Step) -> Result<Reply, SendError> {
        read_reply(&mut self.stream).map_err(|why| lost(step, &why))
    }

    /// AUTH with the mechanism the credential names, so a bearer token is never sent as a PLAIN
    /// password. The initial response rides on the AUTH line.
    fn sign_in(&mut self, credential: &Credential, user: &str) -> Result<(), SendError> {
        let (mechanism, initial) = match credential {
            Credential::Password(password) => ("PLAIN", format!("\0{user}\0{}", password.expose())),
            Credential::Bearer(token) => (
                "XOAUTH2",
                format!("user={user}\x01auth=Bearer {}\x01\x01", token.expose()),
            ),
        };
        let encoded = base64::engine::general_purpose::STANDARD.encode(initial);
        let line = format!("AUTH {mechanism} {encoded}\r\n");
        let reply = self.exchange(Step::Auth, line.as_bytes())?;
        match credential {
            // A mailbox that signs in elsewhere with this token and is refused here has usually
            // had SMTP AUTH switched off, as Microsoft does per tenant.
            Credential::Bearer(_) if reply.code == 535 => Err(SendError::Transport {
                step: Step::Auth,
                why: format!(
                    "SMTP auth rejected (is SMTP AUTH enabled for this mailbox?): \
                     the server answered {reply}"
                ),
            }),
            Credential::Bearer(_) | Credential::Password(_) => {
                judge(Step::Auth, reply, Expect::Completion).map(|_| ())
            }
        }
    }
}

/// Only a 4xx or 5xx says no; after the message, any other reply that is not the expected one is
/// no answer for it.
fn judge(step: Step, reply: Reply, expect: Expect) -> Result<Reply, SendError> {
    if expect.accepts(reply.code) {
        Ok(reply)
    } else if reply.code >= 400 {
        Err(SendError::Transport {
            step,
            why: format!("the server answered {reply}"),
        })
    } else {
        Err(lost(step, &format!("the server answered {reply}")))
    }
}

impl Conversation<TcpStream> {
    /// The socket back, for the TLS handshake. Bytes buffered past STARTTLS's reply are refused,
    /// since they would be read as if they came over TLS (STARTTLS command injection).
    fn into_stream(self) -> Result<TcpStream, SendError> {
        if self.stream.buffer().is_empty() {
            Ok(self.stream.into_inner())
        } else {
            Err(SendError::Transport {
                step: Step::Tls,
                why: "the server sent data after its STARTTLS reply, before TLS".to_owned(),
            })
        }
    }
}

/// The connection failed at `step` with no reply saying no: before the
/// message a failed step, after DATA's go-ahead a message nobody answered for.
fn lost(step: Step, why: &str) -> SendError {
    match step {
        Step::Message => SendError::Unanswered(why.to_owned()),
        Step::Credentials
        | Step::Connect
        | Step::Tls
        | Step::Auth
        | Step::Mail
        | Step::Rcpt
        | Step::Data => SendError::Transport {
            step,
            why: why.to_owned(),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::thread::JoinHandle;
    use std::time::Duration;

    use rustls::ServerConnection;
    use rustls_pki_types::PrivateKeyDer;
    use rustls_pki_types::pem::PemObject as _;
    use suzatary_base::capability::Secret;
    use suzatary_grant::Flow;
    use suzatary_health::health::plugin::PluginName;
    use suzatary_mail::mail::send::Delivery;
    use suzatary_plugin::Pin;
    use suzatary_plugin::imap::{Endpoint, Reach, Trust};
    use suzatary_plugin::submission::Submission;
    use suzatary_services::plugin::{Grant, Places};

    use super::*;

    /// Self-signed, `CA:TRUE`, CN and IP SAN 127.0.0.1: the Bridge's certificate's shape.
    const BRIDGE_CERT: &[u8] = include_bytes!("../../tests/fixtures/bridge-cert.pem");
    const BRIDGE_KEY: &[u8] = include_bytes!("../../tests/fixtures/bridge-key.pem");
    /// Another certificate of the same shape, whose key was thrown away.
    const OTHER_CERT: &[u8] = include_bytes!("../../tests/fixtures/other-cert.pem");

    const SECRET: &str = "hunter2-fake-secret";
    const TIMEOUT: Duration = Duration::from_secs(10);
    fn device() -> Flow {
        Flow::DeviceCode(suzatary_grant::DeviceCode::replayed())
    }

    fn flows() -> [Flow; 2] {
        [Flow::Password, device()]
    }

    /// What the host reads for a grant of `flow`: [`SECRET`] as its password or as its bearer.
    fn credential(flow: &Flow) -> Credential {
        match flow {
            Flow::Password => Credential::Password(Secret::new(SECRET)),
            Flow::DeviceCode(_) => Credential::Bearer(Secret::new(SECRET)),
            Flow::AuthCode(_) | Flow::JwtBearer(_) => {
                unreachable!("the fixtures sign in with a password or a device code")
            }
        }
    }

    fn cert(pem: &[u8]) -> rustls_pki_types::CertificateDer<'static> {
        rustls_pki_types::CertificateDer::from_pem_slice(pem).expect("the fixture parses")
    }

    fn envelope() -> Envelope {
        Envelope::new(
            Some("her@example.test".parse().expect("an address")),
            vec![
                "him@example.test".parse().expect("an address"),
                "third@example.test".parse().expect("an address"),
            ],
        )
        .expect("an envelope")
    }

    fn base64(text: String) -> String {
        base64::engine::general_purpose::STANDARD.encode(text)
    }

    /// The AUTH line the flow's mechanism writes for `her@example.test` and [`SECRET`].
    fn auth_line(flow: &Flow) -> String {
        match flow {
            Flow::Password => format!(
                "AUTH PLAIN {}",
                base64(format!("\0her@example.test\0{SECRET}"))
            ),
            Flow::DeviceCode(_) => format!(
                "AUTH XOAUTH2 {}",
                base64(format!(
                    "user=her@example.test\x01auth=Bearer {SECRET}\x01\x01"
                ))
            ),
            Flow::AuthCode(_) | Flow::JwtBearer(_) => {
                unreachable!("the fixtures sign in with a password or a device code")
            }
        }
    }

    /// What the fake server saw: every command line, and the message with dot-stuffing undone.
    #[derive(Debug, Default)]
    struct Seen {
        commands: Vec<String>,
        message: Vec<u8>,
    }

    type Fail = Box<dyn std::error::Error + Send + Sync>;

    fn line<S: Read>(reader: &mut BufReader<S>, seen: &mut Seen) -> Result<String, Fail> {
        let mut raw = Vec::new();
        reader.read_until(b'\n', &mut raw)?;
        let text = String::from_utf8(raw)?.trim_end_matches("\r\n").to_owned();
        seen.commands.push(text.clone());
        Ok(text)
    }

    fn say<S: Read + Write>(reader: &mut BufReader<S>, text: &str) -> Result<(), Fail> {
        reader.get_mut().write_all(text.as_bytes())?;
        Ok(reader.get_mut().flush()?)
    }

    /// Where the fake server ends the conversation, or how it misbehaves.
    #[derive(Debug, Clone, Copy)]
    enum Stop {
        Nowhere,
        Refuse(Step),
        Drop(Step),
        /// Sends a second reply in the same write as STARTTLS's, as a man in the middle would.
        Smuggle,
    }

    /// One conversation's script: how it ends, how the connection is secured, and the EHLO lines
    /// that follow the one for AUTH.
    #[derive(Debug, Clone, Copy)]
    struct Script {
        ending: Stop,
        security: Security,
        offers: &'static [&'static str],
    }

    impl Script {
        const fn new(ending: Stop) -> Self {
            Self {
                ending,
                security: Security::Starttls,
                offers: &["8BITMIME"],
            }
        }
    }

    /// `true` when the conversation ends here.
    fn answer<S: Read + Write>(
        reader: &mut BufReader<S>,
        ending: Stop,
        step: Step,
        ok: &str,
    ) -> Result<bool, Fail> {
        match ending {
            Stop::Refuse(at) if at == step => {
                let no = if step == Step::Auth {
                    "535 5.7.8 Authentication failed\r\n"
                } else {
                    "554 5.0.0 not today\r\n"
                };
                say(reader, no)?;
                Ok(true)
            }
            Stop::Drop(at) if at == step => Ok(true),
            Stop::Smuggle if step == Step::Tls => {
                say(reader, &format!("{ok}250 smuggled\r\n"))?;
                Ok(true)
            }
            _ => {
                say(reader, ok)?;
                Ok(false)
            }
        }
    }

    type Tls<S> = BufReader<rustls::StreamOwned<ServerConnection, S>>;

    fn upgrade<S: Read + Write>(stream: S) -> Result<Tls<S>, Fail> {
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(
            vec![cert(BRIDGE_CERT)],
            PrivateKeyDer::from_pem_slice(BRIDGE_KEY)?,
        )?;
        let connection = ServerConnection::new(Arc::new(config))?;
        Ok(BufReader::new(rustls::StreamOwned::new(connection, stream)))
    }

    /// One conversation, scripted: a multi-line EHLO each time, ending where the script says.
    /// `taken` sees the message once it is read whole, before the reply that accepts it.
    fn converse(
        listener: &TcpListener,
        script: Script,
        taken: &dyn Fn(&Seen),
    ) -> Result<Seen, Fail> {
        let Script {
            ending,
            security,
            offers,
        } = script;
        let mut seen = Seen::default();
        let (tcp, _) = listener.accept()?;
        tcp.set_read_timeout(Some(TIMEOUT))?;
        let greeting = "220 fake.server ESMTP\r\n";
        let mut tls = match security {
            Security::Starttls => {
                let mut plain = BufReader::new(tcp);
                if answer(&mut plain, ending, Step::Connect, greeting)? {
                    return Ok(seen);
                }
                line(&mut plain, &mut seen)?;
                say(&mut plain, "250-fake.server\r\n250 STARTTLS\r\n")?;
                line(&mut plain, &mut seen)?;
                if answer(
                    &mut plain,
                    ending,
                    Step::Tls,
                    "220 2.0.0 Ready to start TLS\r\n",
                )? {
                    return Ok(seen);
                }
                upgrade(plain.into_inner())?
            }
            Security::Tls => {
                let mut tls = upgrade(tcp)?;
                if answer(&mut tls, ending, Step::Connect, greeting)? {
                    return Ok(seen);
                }
                tls
            }
        };
        line(&mut tls, &mut seen)?;
        say(&mut tls, &ehlo(offers))?;
        transfer(tls, ending, seen, taken)
    }

    /// AUTH through QUIT, over the secured stream.
    fn transfer<S: Read + Write>(
        mut tls: Tls<S>,
        ending: Stop,
        mut seen: Seen,
        taken: &dyn Fn(&Seen),
    ) -> Result<Seen, Fail> {
        line(&mut tls, &mut seen)?;
        if answer(
            &mut tls,
            ending,
            Step::Auth,
            "235 2.7.0 Authentication successful\r\n",
        )? {
            return Ok(seen);
        }
        line(&mut tls, &mut seen)?;
        if answer(&mut tls, ending, Step::Mail, "250 2.1.0 Ok\r\n")? {
            return Ok(seen);
        }
        while line(&mut tls, &mut seen)?.starts_with("RCPT") {
            if answer(&mut tls, ending, Step::Rcpt, "250 2.1.5 Ok\r\n")? {
                return Ok(seen);
            }
        }
        if answer(
            &mut tls,
            ending,
            Step::Data,
            "354 End data with <CR><LF>.<CR><LF>\r\n",
        )? {
            return Ok(seen);
        }
        loop {
            let mut raw = Vec::new();
            tls.read_until(b'\n', &mut raw)?;
            if raw == b".\r\n" {
                break;
            }
            let unstuffed = raw.strip_prefix(b".").unwrap_or(&raw);
            seen.message.extend_from_slice(unstuffed);
        }
        taken(&seen);
        if answer(&mut tls, ending, Step::Message, "250 2.0.0 Ok: queued\r\n")? {
            return Ok(seen);
        }
        line(&mut tls, &mut seen)?;
        say(&mut tls, "221 2.0.0 Bye\r\n")?;
        Ok(seen)
    }

    /// An EHLO reply of the greeting, the AUTH line and `offers`, one extension a line.
    fn ehlo(offers: &[&str]) -> String {
        let lines = ["fake.server", "AUTH PLAIN LOGIN XOAUTH2"]
            .into_iter()
            .chain(offers.iter().copied())
            .collect::<Vec<_>>();
        let (last, first) = lines.split_last().expect("a greeting");
        first
            .iter()
            .map(|text| format!("250-{text}\r\n"))
            .chain([format!("250 {last}\r\n")])
            .collect::<Vec<_>>()
            .concat()
    }

    fn fake(script: Script) -> (u16, JoinHandle<Result<Seen, Fail>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
        let port = listener.local_addr().expect("its address").port();
        (
            port,
            std::thread::spawn(move || converse(&listener, script, &|_| {})),
        )
    }

    /// A submission to 127.0.0.1:`port`, which `flow` signs in to and `pin` is the certificate of.
    fn submission(port: u16, pin: &[u8], flow: Flow, script: Script, reach: Reach) -> Submission {
        let at = format!("127.0.0.1:{port}");
        let places = Places::parse("G", Some(&at), None, &[]).expect("places");
        let send = ["send".to_owned()];
        let grant = Grant::declare(
            &PluginName::known("mail"),
            "PLUGIN_MAIL_SMTP",
            flow,
            &send,
            &[],
            places,
        )
        .expect("a grant");
        let trust = Trust::Pinned(Pin::new(cert(pin)));
        let endpoint = Endpoint::new("127.0.0.1", port, reach, trust).expect("an endpoint");
        Submission::smtp(endpoint, script.security, &grant).expect("a send is admitted")
    }

    fn smtp(submission: &Submission) -> &Smtp {
        match submission {
            Submission::Smtp(smtp) => smtp,
            Submission::RawPost(_) => panic!("a test submission is SMTP"),
        }
    }

    const MIME: &[u8] = b"From: her@example.test\r\nSubject: dots\r\n\r\n\
        .one leading dot\r\n..two leading dots\r\n.\r\nplain\r\n";

    /// One send of [`MIME`] to a fake server, then what the fake saw.
    fn sent_to(
        script: Script,
        flow: Flow,
        pin: &[u8],
        mime: &[u8],
    ) -> (Result<(), SendError>, Result<Seen, Fail>) {
        let (port, server) = fake(script);
        let credential = credential(&flow);
        let submission = submission(port, pin, flow, script, Reach::Loopback);
        let sent = submit(
            smtp(&submission),
            "her@example.test",
            &credential,
            &envelope(),
            mime,
        );
        (sent, server.join().expect("the fake ran"))
    }

    #[test]
    fn the_pinned_ca_certificate_is_accepted_and_the_message_arrives_intact() {
        for flow in flows() {
            let (sent, seen) = sent_to(Script::new(Stop::Nowhere), flow.clone(), BRIDGE_CERT, MIME);
            assert_eq!(sent, Ok(()), "{flow:?}");
            let seen = seen.expect("it conversed");
            assert_eq!(seen.message, MIME, "{flow:?}");
            assert_eq!(
                seen.commands,
                vec![
                    "EHLO localhost".to_owned(),
                    "STARTTLS".to_owned(),
                    "EHLO localhost".to_owned(),
                    auth_line(&flow),
                    "MAIL FROM:<her@example.test>".to_owned(),
                    "RCPT TO:<him@example.test>".to_owned(),
                    "RCPT TO:<third@example.test>".to_owned(),
                    "DATA".to_owned(),
                    "QUIT".to_owned(),
                ],
                "{flow:?}"
            );
        }
    }

    #[test]
    fn tls_from_the_first_byte_sends_no_starttls() {
        let script = Script {
            security: Security::Tls,
            ..Script::new(Stop::Nowhere)
        };
        let (sent, seen) = sent_to(script, Flow::Password, BRIDGE_CERT, MIME);
        assert_eq!(sent, Ok(()));
        let seen = seen.expect("it conversed");
        assert_eq!(
            seen.commands[..2],
            ["EHLO localhost".to_owned(), auth_line(&Flow::Password)]
        );
        assert_eq!(seen.message, MIME);
    }

    #[test]
    fn a_different_certificate_is_refused_by_name() {
        let (sent, seen) = sent_to(Script::new(Stop::Nowhere), Flow::Password, OTHER_CERT, MIME);
        match sent {
            Err(SendError::Transport { step, why }) => {
                assert_eq!(step, Step::Tls);
                assert!(why.contains("TLS handshake"), "{why}");
                assert!(why.contains("not the pinned certificate"), "{why}");
            }
            other => panic!("expected a refused handshake, got {other:?}"),
        }
        assert!(seen.is_err());
    }

    #[test]
    fn an_auth_failure_names_the_step_and_never_the_secret() {
        for flow in flows() {
            let (sent, seen) = sent_to(
                Script::new(Stop::Refuse(Step::Auth)),
                flow.clone(),
                BRIDGE_CERT,
                MIME,
            );
            let Err(SendError::Transport { step, why }) = sent else {
                panic!("{flow:?}: expected a refused AUTH, got {sent:?}");
            };
            assert_eq!(step, Step::Auth);
            assert!(why.contains("535 5.7.8 Authentication failed"), "{why}");
            let hinted = why.contains("is SMTP AUTH enabled");
            assert_eq!(
                hinted,
                matches!(flow, Flow::DeviceCode(_)),
                "{flow:?}: {why}"
            );
            for leak in [SECRET.to_owned(), auth_line(&flow)] {
                assert!(!why.contains(&leak), "{why}");
            }
            seen.expect("it conversed");
        }
    }

    #[test]
    fn a_failure_at_each_step_says_whether_the_message_may_have_gone() {
        let cases = [
            (Stop::Refuse(Step::Connect), Some(Step::Connect)),
            (Stop::Drop(Step::Connect), Some(Step::Connect)),
            (Stop::Refuse(Step::Tls), Some(Step::Tls)),
            (Stop::Drop(Step::Tls), Some(Step::Tls)),
            (Stop::Refuse(Step::Auth), Some(Step::Auth)),
            (Stop::Drop(Step::Auth), Some(Step::Auth)),
            (Stop::Refuse(Step::Mail), Some(Step::Mail)),
            (Stop::Refuse(Step::Rcpt), Some(Step::Rcpt)),
            (Stop::Refuse(Step::Data), Some(Step::Data)),
            (Stop::Drop(Step::Data), Some(Step::Data)),
            (Stop::Refuse(Step::Message), Some(Step::Message)),
            (Stop::Drop(Step::Message), None),
        ];
        for flow in flows() {
            for (ending, refused_at) in cases {
                let (sent, seen) = sent_to(Script::new(ending), flow.clone(), BRIDGE_CERT, MIME);
                let failed = sent.expect_err("the server stopped it");
                seen.expect("it conversed");
                match (refused_at, &failed) {
                    (Some(at), SendError::Transport { step, .. }) => {
                        assert_eq!(*step, at, "{flow:?} {ending:?}: {failed}");
                        assert_eq!(failed.delivery(), Delivery::NotSent, "{ending:?}");
                    }
                    (None, SendError::Unanswered(_)) => {
                        assert_eq!(failed.delivery(), Delivery::Unknown, "{ending:?}");
                    }
                    _ => panic!("{flow:?} {ending:?}: {failed:?}"),
                }
            }
        }
    }

    /// A security boundary: bytes that arrive with STARTTLS's reply would be read as if TLS
    /// carried them, so the connection is refused before the handshake.
    #[test]
    fn data_smuggled_in_with_the_starttls_reply_is_refused() {
        let (sent, _) = sent_to(
            Script::new(Stop::Smuggle),
            Flow::Password,
            BRIDGE_CERT,
            MIME,
        );
        let Err(SendError::Transport { step, why }) = sent else {
            panic!("expected a refusal, got {sent:?}");
        };
        assert_eq!(step, Step::Tls);
        assert!(why.contains("after its STARTTLS reply"), "{why}");
    }

    #[test]
    fn a_mail_parameter_is_sent_only_when_the_server_offers_it_and_the_message_needs_it() {
        let eight_bit = b"Subject: caf\xc3\xa9\r\n\r\ncaf\xc3\xa9\r\n";
        let mail = |offers: &'static [&'static str], mime: &[u8]| {
            let script = Script {
                offers,
                ..Script::new(Stop::Nowhere)
            };
            let (sent, seen) = sent_to(script, device(), BRIDGE_CERT, mime);
            assert_eq!(sent, Ok(()));
            seen.expect("it conversed")
                .commands
                .into_iter()
                .find(|command| command.starts_with("MAIL"))
                .expect("a MAIL line")
        };
        assert_eq!(
            mail(&["8BITMIME"], eight_bit),
            "MAIL FROM:<her@example.test> BODY=8BITMIME"
        );
        assert_eq!(
            mail(&["8bitmime", "SMTPUTF8"], eight_bit),
            "MAIL FROM:<her@example.test> BODY=8BITMIME"
        );
        assert_eq!(
            mail(&["SIZE 100"], eight_bit),
            "MAIL FROM:<her@example.test>"
        );
        assert_eq!(mail(&["8BITMIME"], MIME), "MAIL FROM:<her@example.test>");
    }

    /// A security boundary: an endpoint declared public never reaches a service on this box, so a
    /// name that resolves here is refused before the server sees a connection.
    #[test]
    fn a_public_endpoint_that_resolves_to_this_box_is_refused_before_the_greeting() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
        let port = listener.local_addr().expect("its address").port();
        listener.set_nonblocking(true).expect("non-blocking");
        let script = Script::new(Stop::Nowhere);
        let submission = submission(port, BRIDGE_CERT, Flow::Password, script, Reach::Public);
        let sent = submit(
            smtp(&submission),
            "her@example.test",
            &credential(&Flow::Password),
            &envelope(),
            MIME,
        );
        let Err(SendError::Transport { step, why }) = sent else {
            panic!("expected a refusal, got {sent:?}");
        };
        assert_eq!(step, Step::Connect);
        assert!(why.contains("service on this box"), "{why}");
        assert!(listener.accept().is_err(), "nothing connected");
    }

    #[test]
    fn every_transport_law_holds_behind_a_fake_server_for_each_flow() {
        use suzatary_connect::conformance::transport::{Case, check};
        use suzatary_mail::mail::send::{Composed, Outgoing};
        use suzatary_mail::mail::transport::Delivered;

        for flow in flows() {
            let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
            let port = listener.local_addr().expect("its address").port();
            let delivered = Arc::new(std::sync::Mutex::new(Vec::new()));
            let kept = Arc::clone(&delivered);
            std::thread::spawn(move || {
                let take = |seen: &Seen| {
                    let after = |prefix: &str| {
                        seen.commands
                            .iter()
                            .filter_map(|line| line.strip_prefix(prefix))
                            .map(|rest| rest.trim_end_matches('>').to_owned())
                            .collect::<Vec<_>>()
                    };
                    kept.lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push(Delivered {
                            from: after("MAIL FROM:<").concat(),
                            to: after("RCPT TO:<"),
                            message: seen.message.clone(),
                        });
                };
                while converse(&listener, Script::new(Stop::Nowhere), &take).is_ok() {}
            });
            let submission = submission(
                port,
                BRIDGE_CERT,
                flow.clone(),
                Script::new(Stop::Nowhere),
                Reach::Loopback,
            );
            let submit = crate::smtp::Submit {
                submission: &submission,
                user: "her@example.test",
                identity: crate::smtp::Identity::Aliases,
                credential: &|| Ok(credential(&flow)),
            };
            let case = |to: &[&str], cc: &[&str], body: &str| Case {
                out: Outgoing::new(Composed {
                    sender: "her@example.test".to_owned(),
                    to: to.iter().map(|one| (*one).to_owned()).collect(),
                    cc: cc.iter().map(|one| (*one).to_owned()).collect(),
                    subject: "Re: the lease".to_owned(),
                    body: body.to_owned(),
                    ..Composed::default()
                })
                .expect("a sendable message"),
                message_id: format!("{}@example.test", to.len() + cc.len()),
                at: 1_790_000_000,
            };
            let cases = [
                case(&["him@example.test"], &[], "One line.\n"),
                case(
                    &["him@example.test", "third@example.test"],
                    &["copy@example.test"],
                    ".a leading dot\n..two\n.\nand a last line",
                ),
            ];
            let read = || {
                delivered
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone()
            };
            // A message refused by the guards never connects, so the fake sees only the sends.
            assert_eq!(check(&submit, read, &cases), Ok(()), "{flow:?}");
        }
    }
}
