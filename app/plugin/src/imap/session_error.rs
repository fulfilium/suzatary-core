use suzatary_health::health::plugin::CredentialName;
use suzatary_mail::mail::imap::ImapError;
use suzatary_services::plugin::Unadmitted;

/// Why a session could not be opened, or why the server refused a command. No variant carries
/// the bearer token.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// The grant does not admit the use at the endpoint, so nothing was resolved or dialled.
    #[error("{endpoint}: {why}")]
    Ungranted { endpoint: String, why: Unadmitted },
    #[error("{host:?} is not a server name: {why}")]
    Name { host: String, why: String },
    #[error("{endpoint} could not be resolved: {why}")]
    Unresolved { endpoint: String, why: String },
    /// The endpoint reaches this box, and the account did not declare a loopback endpoint.
    #[error("{endpoint} is a service on this box, which the account does not declare")]
    UndeclaredLoopback { endpoint: String },
    /// The account declared a service on this box, and the name resolves elsewhere.
    #[error("{endpoint} is declared on this box and resolves elsewhere")]
    NotLoopback { endpoint: String },
    #[error("connecting to {endpoint}: {why}")]
    Connect { endpoint: String, why: String },
    /// The handshake failed, a certificate that is not the declared pin among the causes.
    #[error("the TLS handshake with {endpoint} failed: {why}")]
    Tls { endpoint: String, why: String },
    #[error("reading the server's greeting: {0}")]
    Greeting(String),
    /// The secret store could not answer for the grant's value.
    #[error("{0}'s value could not be read")]
    CredentialUnavailable(CredentialName),
    #[error("{0} holds no value")]
    CredentialUnset(CredentialName),
    /// The grant's flow signs in over HTTPS, and no flow of that kind signs in to a mail server.
    #[error("the flow of {0} signs in over HTTPS, not to a mail server")]
    NotASocketFlow(CredentialName),
    #[error("signing {user} in: {why}")]
    Unauthorised { user: String, why: String },
    #[error("the mail server refused {what}: {why}")]
    Refused { what: String, why: String },
    #[error("{0} reported no UIDVALIDITY")]
    NoUidValidity(String),
    #[error("{0}'s UIDVALIDITY changed during the pull")]
    Generation(String),
}

impl From<SessionError> for ImapError {
    fn from(failed: SessionError) -> Self {
        match failed {
            SessionError::Refused { what, why } => ImapError::Server { what, why },
            SessionError::NoUidValidity(folder) => ImapError::NoUidValidity(folder),
            SessionError::Generation(folder) => ImapError::Generation(folder),
            unauthorised @ (SessionError::Unauthorised { .. }
            | SessionError::CredentialUnavailable(_)
            | SessionError::CredentialUnset(_)
            | SessionError::NotASocketFlow(_)) => ImapError::Unauthorised(unauthorised.to_string()),
            unopened @ (SessionError::Ungranted { .. }
            | SessionError::Name { .. }
            | SessionError::Unresolved { .. }
            | SessionError::UndeclaredLoopback { .. }
            | SessionError::NotLoopback { .. }
            | SessionError::Connect { .. }
            | SessionError::Tls { .. }
            | SessionError::Greeting(_)) => ImapError::Unopened(unopened.to_string()),
        }
    }
}
