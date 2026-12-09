/// Whether a server files the cards it owes once it has started and as readings move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noticing {
    Files,
    /// A server over a copy of a deployment: the cards it owes are for the copy's missing secrets.
    Silent,
}
