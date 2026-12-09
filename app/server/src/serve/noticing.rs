/// Whether a server files the cards it owes once it has started and each time a reading moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noticing {
    Files,
    /// A server that reads a copy of a deployment's data: what it would owe is about the copy's
    /// own missing secrets, and a card filed while a page is checked moves the reading under it.
    Silent,
}
