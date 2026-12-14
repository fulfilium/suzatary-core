/// Whether a server files the cards it owes, and closes cards of its own accord, once it has
/// started and as readings move. `State` holds it, and `State::notice` and the patch sweep read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noticing {
    Files,
    /// A server over a copy of a deployment: the cards it owes are for the copy's missing secrets.
    Silent,
}
