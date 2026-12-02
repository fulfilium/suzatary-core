//! Who a peer is: the one door a [`Login`](super::Login) comes through, absent from the agent.

use super::Login;

/// The whois interpreter could not answer; an unresolved peer is a refusal, not an anonymous one.
#[derive(Debug, thiserror::Error)]
pub enum WhoisError {
    /// The local daemon is not answering, unlike [`Peer::Stranger`], which it answered.
    #[error("the tailnet daemon could not be asked who owns {peer}: {reason}")]
    Unreachable {
        peer: std::net::IpAddr,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Peer {
    /// No login owns it, so it can neither read nor write.
    Stranger,
    /// This box's own node at any address: it reads like loopback, never writes, and its login
    /// is not kept.
    ThisBox,
    /// Another node, owned by this login.
    Known { login: Login, node: NodeId },
}

/// A tailnet node's stable identity (`Node.StableID`), which outlives its addresses; the node
/// store names its file by the id's hex.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(String);

impl NodeId {
    /// Any printable text tailscaled names a node by, up to 128 characters.
    pub fn new(text: impl Into<String>) -> Result<Self, String> {
        let text = text.into();
        if !text.is_empty() && text.chars().count() <= 128 && !text.chars().any(char::is_control) {
            Ok(Self(text))
        } else {
            Err(format!(
                "a node's stable id is printable text, got {}",
                crate::refusal::shown(&text)
            ))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub trait Whois: Sync {
    fn peer(&self, address: std::net::IpAddr) -> Result<Peer, WhoisError>;
}
