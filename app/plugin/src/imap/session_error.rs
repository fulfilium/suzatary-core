use suzatary_health::health::plugin::Refusal;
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
    /// The grant gave nothing to sign in with: its value, or the token its flow mints.
    #[error("{0}")]
    Credential(Refusal),
    #[error("signing {user} in: {why}")]
    Unauthorised { user: String, why: String },
    #[error("the mail server refused {what}: {why}")]
    Refused { what: String, why: String },
    #[error("{0} reported no UIDVALIDITY")]
    NoUidValidity(String),
}
