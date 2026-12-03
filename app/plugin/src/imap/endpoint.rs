//! Where a session connects, as the account declares it. [`Endpoint::connect`] makes every check
//! before the greeting: the grant's admission of a read here, the reach of each resolved address,
//! then the TLS handshake against the declared trust. It never reads the greeting;
//! [`super::Session::sign_in`] does.

use std::fmt;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs as _};
use std::sync::Arc;
use std::time::Duration;

use rustls_pki_types::ServerName;
use suzatary_health::health::plugin::Server;
use suzatary_services::plugin::{Admitted, Grant, Place, Reads, Use};

use super::SessionError;
use crate::Pin;

/// How long a read or write may block, so a stalled server is a failure rather than a hang.
const TIMEOUT: Duration = Duration::from_mins(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    server: Server,
    host: ServerName<'static>,
    reach: Reach,
    trust: Trust,
}

/// Where the account declares its server: a public host, or a service on this box (the Proton
/// Bridge). A name is judged by every address it resolves to, not by its spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Public,
    Loopback,
}

/// What the server's certificate is checked against: the web's roots (`webpki-roots`, never the
/// platform store), or one pinned certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trust {
    Roots,
    Pinned(Pin),
}

/// A stream whose TLS handshake is done and whose greeting is unread, with the grant that admitted
/// a read at its endpoint. Nothing outside this crate can write to it; only a session's sign-in
/// consumes it.
pub struct Connected<S> {
    pub(super) stream: S,
    pub(super) grant: Admitted<Reads>,
}

/// The workspace's own rustls under the `imap` crate, which would otherwise pin an older one.
pub struct TlsStream(rustls::StreamOwned<rustls::ClientConnection, TcpStream>);

impl Endpoint {
    pub fn new(host: &str, port: u16, reach: Reach, trust: Trust) -> Result<Self, SessionError> {
        let name = |why: String| SessionError::Name {
            host: host.to_owned(),
            why,
        };
        let server = Server::of(host, port).map_err(|error| name(error.to_string()))?;
        let host =
            ServerName::try_from(host.to_owned()).map_err(|error| name(error.to_string()))?;
        Ok(Self {
            server,
            host,
            reach,
            trust,
        })
    }

    /// Ask `grant` for a read here, resolve, refuse an address outside the declared reach,
    /// connect to exactly the admitted addresses, and complete the handshake.
    pub fn connect(&self, grant: &Grant) -> Result<Connected<TlsStream>, SessionError> {
        let grant = self.granted(grant)?;
        let stream = self.secure(self.dial()?)?;
        Ok(Connected { stream, grant })
    }

    /// Resolve, refuse an address outside the declared reach, and connect to exactly the admitted
    /// addresses, with no TLS yet. A caller has asked a grant first ([`Endpoint::granted`]).
    pub(crate) fn dial(&self) -> Result<TcpStream, SessionError> {
        let endpoint = self.to_string();
        let addresses: Vec<SocketAddr> = (self.host.to_str().as_ref(), self.server.port())
            .to_socket_addrs()
            .map_err(|error| SessionError::Unresolved {
                endpoint: endpoint.clone(),
                why: error.to_string(),
            })?
            .collect();
        self.admit(&addresses)?;
        let connect = |why: std::io::Error| SessionError::Connect {
            endpoint: endpoint.clone(),
            why: why.to_string(),
        };
        let tcp = connect_any(&addresses).map_err(connect)?;
        tcp.set_read_timeout(Some(TIMEOUT))
            .and_then(|()| tcp.set_write_timeout(Some(TIMEOUT)))
            .map_err(connect)?;
        Ok(tcp)
    }

    /// The handshake over `tcp` against the declared trust.
    pub(crate) fn secure(&self, mut tcp: TcpStream) -> Result<TlsStream, SessionError> {
        let tls = |why: String| SessionError::Tls {
            endpoint: self.to_string(),
            why,
        };
        let config = match &self.trust {
            Trust::Roots => roots(),
            Trust::Pinned(pin) => pin.client_config(),
        }
        .map_err(|error| tls(error.to_string()))?;
        let mut connection = rustls::ClientConnection::new(Arc::new(config), self.host.clone())
            .map_err(|error| tls(error.to_string()))?;
        while connection.is_handshaking() {
            connection
                .complete_io(&mut tcp)
                .map_err(|error| tls(error.to_string()))?;
        }
        Ok(TlsStream(rustls::StreamOwned::new(connection, tcp)))
    }

    /// `grant`'s admission of the use `U` at this endpoint, asked before anything is resolved.
    pub(crate) fn granted<U: Use>(&self, grant: &Grant) -> Result<Admitted<U>, SessionError> {
        grant
            .admit(Place::Server(&self.server))
            .map_err(|why| SessionError::Ungranted {
                endpoint: self.to_string(),
                why,
            })
    }

    fn admit(&self, addresses: &[SocketAddr]) -> Result<(), SessionError> {
        let endpoint = self.to_string();
        let here = |address: &SocketAddr| on_this_box(address.ip());
        match self.reach {
            Reach::Public if addresses.iter().any(here) => {
                Err(SessionError::UndeclaredLoopback { endpoint })
            }
            Reach::Loopback if !addresses.iter().all(here) => {
                Err(SessionError::NotLoopback { endpoint })
            }
            Reach::Public | Reach::Loopback => Ok(()),
        }
    }
}

/// A loopback address, an IPv4 one written as IPv6 among them, or the unspecified address, which
/// a connect also reaches on this box.
fn on_this_box(ip: IpAddr) -> bool {
    let ip = ip.to_canonical();
    ip.is_loopback() || ip.is_unspecified()
}

/// The first address that answers within [`TIMEOUT`], else the last failure.
fn connect_any(addresses: &[SocketAddr]) -> std::io::Result<TcpStream> {
    let mut failure = std::io::Error::new(std::io::ErrorKind::NotFound, "no address");
    for address in addresses {
        match TcpStream::connect_timeout(address, TIMEOUT) {
            Ok(tcp) => return Ok(tcp),
            Err(error) => failure = error,
        }
    }
    Err(failure)
}

/// The provider is passed, as the pin's is, so no process-wide default is installed or read.
fn roots() -> Result<rustls::ClientConfig, rustls::Error> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    Ok(rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_root_certificates(roots)
    .with_no_client_auth())
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.server)
    }
}

impl Read for TlsStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for TlsStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl imap::extensions::idle::SetReadTimeout for TlsStream {
    fn set_read_timeout(&mut self, timeout: Option<Duration>) -> imap::Result<()> {
        self.0
            .sock
            .set_read_timeout(timeout)
            .map_err(imap::Error::Io)
    }
}
