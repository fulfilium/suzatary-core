//! A source plugin that tries to break the plugin host's fences, one mode per call, and stands in
//! for a connector in the tests that need a source.
//!
//! The cursor names the mode and its argument, `<mode> <argument>`, so one component carries
//! every attack and `app/plugin/tests/fence.rs` picks one per test. With no cursor the mode is
//! `emit`: each lent credential's body, line by line, is the items, so a test's fixture feed holds
//! the events of a published reading schema (`app/wit/schemas/`) and no connector is built. Its world adds the WASI
//! monotonic clock to the source world, so one mode can sleep. Built with the `escapee`
//! feature it targets a world that also imports a filesystem and a network, which the host must
//! refuse to load at all. Built with `mailbox` it is a mailbox whose modes try the provenance law (`mailbox.rs`), and with `sink`
//! a sink whose object is the requests to render (`sink.rs`), and with `lookup` a lookup whose query is a URL
//! and whose hits are the lines it answers (`lookup.rs`).
//!
//! The component-model glue `wit-bindgen` generates, and its `export!` expands where it is
//! called, is `unsafe`, so this crate cannot forbid `unsafe` as the app's crates do. It is the
//! adversary in these tests and never loaded by the app: what its unsafety could do is exactly
//! what the host's fences are tested to contain.

#[cfg(not(any(feature = "mailbox", feature = "sink", feature = "lookup")))]
mod source;

#[cfg(feature = "mailbox")]
mod mailbox;

#[cfg(feature = "sink")]
mod sink;

#[cfg(feature = "lookup")]
mod lookup;
