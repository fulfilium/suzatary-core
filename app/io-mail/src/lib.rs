//! The mail transports: SMTP over rustls, the host's IMAP session dialled, the Gmail API and the
//! OAuth grants, the pullers and the sync that runs them, the lander, the junk sweep, the search of
//! older mail, and the notmuch corpus with its mailbox reads. `smtp` is the only path that sends
//! mail, and only the binary's `send` and the tap reach it.

#![forbid(unsafe_code)]

pub mod calendar;
pub mod compare;
pub mod corpus;
pub mod dial;
pub mod gmail;
pub mod google;
pub mod graph;
pub mod junk;
pub mod mail_sync;
pub mod mailbox;
pub mod move_grants;
pub mod oauth;
pub mod older;
pub mod plugged;
pub mod pullers;
pub mod server;
pub mod signing;
pub mod smtp;
pub mod sync;
pub mod tables;
