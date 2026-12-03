//! A server a grant may be sent to over a protocol other than HTTP: a host and a port.

use std::fmt;
use std::net::Ipv6Addr;

use super::ManifestError;
use super::origin::{canonical_host, parse_port};

/// `host:port`, canonical as an [`super::Origin`]'s host and port are: the host lowercased, an
/// IPv6 address bracketed. There is no default port, so the text always names one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Server {
    host: String,
    port: u16,
}

impl Server {
    /// Parse a server as a manifest writes it, `host:port`.
    ///
    /// # Errors
    /// [`ManifestError::BadServer`] for any other text.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let bad = || ManifestError::BadServer(text.to_owned());
        let (host, port) = text.rsplit_once(':').ok_or_else(bad)?;
        Ok(Self {
            host: canonical_host(host).ok_or_else(bad)?,
            port: parse_port(port).ok_or_else(bad)?,
        })
    }

    /// The server a connection names by its parts, where an IPv6 address comes unbracketed.
    ///
    /// # Errors
    /// [`ManifestError::BadServer`] for a host [`Server::parse`] would refuse.
    pub fn of(host: &str, port: u16) -> Result<Self, ManifestError> {
        let bracketed = match host.parse::<Ipv6Addr>() {
            Ok(address) => format!("[{address}]"),
            Err(_) => host.to_owned(),
        };
        Self::parse(&format!("{bracketed}:{port}"))
    }

    /// The host, lowercased; an IPv6 address in brackets.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }
}

impl fmt::Display for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.host, self.port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_names_its_port_and_has_one_spelling() {
        let plain = Server::parse("imap.example.test:993").expect("a server");
        assert_eq!(Server::parse("IMAP.Example.test:993"), Ok(plain.clone()));
        assert_eq!(Server::of("imap.example.test", 993), Ok(plain.clone()));
        assert_eq!(plain.to_string(), "imap.example.test:993");
        let loopback = Server::of("::1", 1143).expect("a server");
        assert_eq!(loopback, Server::parse("[::1]:1143").expect("a server"));
        for bad in [
            "imap.example.test",
            "imap.example.test:",
            "imap.example.test:0993",
            "imap.example.test:70000",
            "user@imap.example.test:993",
            "imaps://imap.example.test:993",
            "::1:1143",
            "",
        ] {
            assert!(Server::parse(bad).is_err(), "{bad:?}");
        }
    }
}
