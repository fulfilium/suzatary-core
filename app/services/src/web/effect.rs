//! Reading the web, for the secretary.
//!
//! Whether to ask before a request is the verb's decision over [`Web::allow_rules`],
//! never this trait's.

pub use crate::web::{AllowRule, WebRequest, WebUrl};

/// What one request answered, already text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebAnswer {
    /// The URL the page is at, after the redirects within its site.
    pub url: String,
    /// The HTTP status.
    pub status: u16,
    /// The page as text, or the search results listed; capped, and saying so when cut.
    pub text: String,
}

/// Why a request produced no page.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WebFailure {
    /// The network, DNS, TLS or a timeout.
    #[error("the site did not answer ({0})")]
    Unreachable(String),
    /// Refused before connecting: an address, asked for or redirected to, that is not a public one.
    #[error("refused: {0}")]
    Refused(String),
    /// A redirect this request may not follow: to another site, or to a host no rule allows.
    #[error("the site moved to {to}; that address is a new request")]
    Moved { to: WebUrl },
    #[error("the site answered HTTP {0}")]
    Status(u16),
    #[error("the site redirected more than {0} times")]
    Redirects(usize),
    /// What it answered is not text.
    #[error("{0} is not a page this box reads as text")]
    NotText(String),
    /// No `[[plugins]]` table pins a lookup, so a search has nowhere to go.
    #[error("web search is not set up: no [[plugins]] table declares a lookup")]
    NotSetUp,
}

/// The web, as the secretary may read it.
pub trait Web: Sync {
    /// The rules that let a request run without a tap, read fresh each time
    /// so an "Always allow" counts at once.
    fn allow_rules(&self) -> Vec<AllowRule>;

    /// Perform a request the caller has already decided may go out.
    ///
    /// # Errors
    /// [`WebFailure`], in the fetcher's own words.
    fn perform(&self, request: &WebRequest) -> Result<WebAnswer, WebFailure>;
}
