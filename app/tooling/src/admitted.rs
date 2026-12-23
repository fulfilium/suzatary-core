//! A person's word at a terminal.

use std::io::IsTerminal;

/// Proof that the tool's standard input is a terminal. It stops cron, CI and an unattended
/// verb, but not a shell on the box, which can open a pseudo-terminal (SECURITY.md).
///
/// Law 8: nothing else makes one.
///
/// ```compile_fail,E0603
/// let terminal = suzatary_tooling::admitted::Terminal(());
/// ```
#[derive(Debug)]
pub(crate) struct Terminal(());

impl Terminal {
    #[must_use]
    pub(crate) fn stdin() -> Option<Terminal> {
        std::io::stdin().is_terminal().then_some(Terminal(()))
    }
}
