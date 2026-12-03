//! Where `serve` listens and what it speaks there: https anywhere, plain http only on loopback.
//!
//! Plain http to a tailnet address carries mail in the clear and lets a page another name
//! resolves here speak to the app, so it does not construct.

use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::Context;

/// A bound address and its protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listening {
    /// Plain http, on a loopback address alone.
    Loopback(SocketAddr),
    /// https, with a certificate and its key (PEM).
    Tls {
        at: SocketAddr,
        cert: PathBuf,
        key: PathBuf,
    },
}

/// Plain http asked for on an address other than loopback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plain(pub SocketAddr);

impl std::fmt::Display for Plain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "plain http on {} is refused: serve https there (a certificate and its key), or bind \
             loopback",
            self.0
        )
    }
}

impl std::error::Error for Plain {}

impl Listening {
    pub fn new(at: SocketAddr, tls: Option<(PathBuf, PathBuf)>) -> Result<Self, Plain> {
        match tls {
            Some((cert, key)) => Ok(Listening::Tls { at, cert, key }),
            None if at.ip().is_loopback() => Ok(Listening::Loopback(at)),
            None => Err(Plain(at)),
        }
    }

    /// Whether another machine reaches it: https on an address other than loopback. A fixture
    /// runs only where nothing else reaches it, so on loopback over http or https alike.
    #[must_use]
    pub fn reachable(&self) -> bool {
        match self {
            Listening::Loopback(_) => false,
            Listening::Tls { at, .. } => !at.ip().is_loopback(),
        }
    }

    #[must_use]
    pub(crate) fn at(&self) -> SocketAddr {
        match self {
            Listening::Loopback(at) | Listening::Tls { at, .. } => *at,
        }
    }

    /// Binds the asked address; port 0 lets the system pick one. The [`Bound`] holds the
    /// address the socket was given, never the one asked.
    pub fn bind(self) -> anyhow::Result<Bound> {
        let asked = self.at();
        let listener =
            std::net::TcpListener::bind(asked).with_context(|| format!("binding {asked}"))?;
        listener.set_nonblocking(true)?;
        let at = listener.local_addr()?;
        let listening = match self {
            Listening::Loopback(_) => Listening::Loopback(at),
            Listening::Tls { cert, key, .. } => Listening::Tls { at, cert, key },
        };
        Ok(Bound {
            listener,
            listening,
        })
    }
}

/// A socket that listens, and what it speaks at the address it was bound to.
#[derive(Debug)]
pub struct Bound {
    pub(crate) listener: std::net::TcpListener,
    pub(crate) listening: Listening,
}

impl Bound {
    #[must_use]
    pub fn at(&self) -> SocketAddr {
        self.listening.at()
    }

    #[must_use]
    pub fn reachable(&self) -> bool {
        self.listening.reachable()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> SocketAddr {
        text.parse().expect("an address")
    }

    fn pair() -> (PathBuf, PathBuf) {
        (PathBuf::from("cert.pem"), PathBuf::from("key.pem"))
    }

    #[test]
    fn only_https_off_loopback_is_reachable() {
        assert!(
            !Listening::new(at("127.0.0.1:8787"), None)
                .expect("listens")
                .reachable()
        );
        assert!(
            !Listening::new(at("127.0.0.1:8787"), Some(pair()))
                .expect("listens")
                .reachable()
        );
        assert!(
            !Listening::new(at("[::1]:8787"), Some(pair()))
                .expect("listens")
                .reachable()
        );
        assert!(
            Listening::new(at("100.64.0.9:443"), Some(pair()))
                .expect("listens")
                .reachable()
        );
        assert!(
            Listening::new(at("0.0.0.0:8787"), Some(pair()))
                .expect("listens")
                .reachable()
        );
    }

    #[test]
    fn plain_http_listens_on_loopback_alone() {
        for loopback in ["127.0.0.1:8787", "[::1]:8787", "127.0.0.2:80"] {
            assert_eq!(
                Listening::new(at(loopback), None),
                Ok(Listening::Loopback(at(loopback)))
            );
        }
        for elsewhere in [
            "100.64.0.9:443",
            "0.0.0.0:8787",
            "[::]:8787",
            "192.0.2.1:80",
        ] {
            assert_eq!(
                Listening::new(at(elsewhere), None),
                Err(Plain(at(elsewhere))),
                "{elsewhere}"
            );
        }
    }

    #[test]
    fn https_listens_anywhere() {
        for anywhere in ["100.64.0.9:443", "127.0.0.1:8787"] {
            let listening = Listening::new(at(anywhere), Some(pair())).expect("https");
            assert!(matches!(listening, Listening::Tls { .. }));
            assert_eq!(listening.at(), at(anywhere));
        }
    }
}
