use prodrome_data::event::Actor;

use suzatary_base::capability::{Login, NodeId};

/// Who got through the door; the box's own arm carries no login, so it can never write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admitted {
    /// A named tailnet peer, in this deployment's viewer roster, on its node.
    Peer { login: Login, node: NodeId },
    /// This box's own node, as whois names it by its stable identity, and therefore nameless.
    Local,
    /// This box's node naming the root key and an actor: the operator at its terminal. The gate
    /// does not prove the claim; the door proves the root's signature before any write
    /// (`suzatary_server::gate::writer_of`), and `actor_of` refuses it for reads.
    Operator(Actor),
}

impl Admitted {
    /// The login, for a log line.
    #[must_use]
    pub fn login(&self) -> Option<&Login> {
        match self {
            Admitted::Peer { login, .. } => Some(login),
            Admitted::Local | Admitted::Operator(_) => None,
        }
    }
}

/// Where a request the gate admitted was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seat {
    /// A trusted device on the tailnet.
    Device,
    /// The box's terminal, signing with the root key.
    Operator,
}

impl Seat {
    /// The seat a signature by `signer` speaks from: the operator's for the deployment's `root` key,
    /// a device's for any other.
    #[must_use]
    pub fn of_signer(
        signer: &prodrome_data::sign::PublicKey,
        root: &prodrome_data::sign::PublicKey,
    ) -> Self {
        if signer == root {
            Seat::Operator
        } else {
            Seat::Device
        }
    }

    #[must_use]
    pub fn of(admitted: &Admitted) -> Self {
        match admitted {
            Admitted::Operator(_) => Seat::Operator,
            Admitted::Peer { .. } | Admitted::Local => Seat::Device,
        }
    }
}
