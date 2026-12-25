//! Why the host did not send a plugin's request, or did not hand back its answer.

use super::{CredentialName, HeaderName, MAX_HEADER_VALUE, Origin, Said};

/// A refusal names an origin or a credential's NAME, never a credential's value or a secret
/// URL's path; whatever it repeats of the plugin's own text is [`Said`], so bounded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// Not a URL the host's grammar reads.
    #[error("not a URL this host reads: {0:?}")]
    BadUrl(Said),
    /// An origin the manifest does not allow.
    #[error("{0} is not an origin this plugin may reach")]
    OriginNotAllowed(Origin),
    /// An origin the plugin reaches only under path prefixes, and this path is under none.
    #[error("{0} is reached only under declared paths, and this is under none of them")]
    PathNotAllowed(Origin),
    /// A header name the manifest does not declare: unknown, forbidden or not a name at all.
    #[error("{0:?} is not a header this plugin declares")]
    HeaderNotDeclared(Said),
    /// A header sent twice.
    #[error("the header {0} is sent twice")]
    HeaderTwice(HeaderName),
    /// A header value outside printable ASCII or past its length.
    #[error(
        "the value of the header {0} is not printable ASCII of at most {MAX_HEADER_VALUE} bytes"
    )]
    BadHeaderValue(HeaderName),
    /// A grant name the manifest does not declare.
    #[error("{0:?} is not a grant this plugin declares")]
    GrantNotDeclared(Said),
    /// A grant whose purpose leaves out reading.
    #[error("{0} is not granted to read")]
    GrantNotForReading(CredentialName),
    /// A grant whose purpose leaves out sending.
    #[error("{0} is not granted to send")]
    GrantNotForSending(CredentialName),
    /// A grant that does not reach the requested URL.
    #[error("{0} does not reach this URL")]
    GrantNotReaching(CredentialName),
    /// A grant whose flow mints no bearer token: a password.
    #[error("{0} signs in with a flow that gives no bearer token for a fetch")]
    GrantNoBearer(CredentialName),
    /// The grant's sign-in has ended, or what is kept for it is nothing a sign-in can use: only
    /// the owner's sign-in replaces it.
    #[error("{0} needs its sign-in again")]
    SignInNeeded(CredentialName),
    /// The sign-in of a grant failed; the text is the provider's own `error`, never a secret.
    #[error("{grant} could not sign in: {why}")]
    SignInFailed {
        /// The grant.
        grant: CredentialName,
        /// What the provider or the host said.
        why: Said,
    },
    /// The provider refused the sign-in of a grant until an administrator of the account's
    /// organisation approves the app, which no new sign-in mends.
    #[error(
        "{grant} could not sign in until an administrator approves the app ({code}: {description})"
    )]
    NeedsAdministrator {
        /// The grant.
        grant: CredentialName,
        /// The provider's error code.
        code: Said,
        /// The provider's own words.
        description: Said,
    },
    /// A grant whose kept consent lacks parts this plugin's use of it needs: a sign-in that asks
    /// for them mends it.
    #[error("{grant} does not hold the parts {parts}: sign in again to grant them")]
    GrantLacksParts {
        /// The grant.
        grant: CredentialName,
        /// The parts it lacks, by comma.
        parts: String,
    },
    /// A name the manifest does not declare.
    #[error("{0:?} is not a credential this plugin declares")]
    CredentialNotDeclared(Said),
    /// Declared, and not set on this box.
    #[error("{0} is declared and not set")]
    CredentialUnset(CredentialName),
    /// Declared, and the secret store could not say what it holds (locked, gone or broken).
    #[error("the secret store could not answer for {0}")]
    CredentialUnavailable(CredentialName),
    /// A credential whose value is not a URL the host reads.
    #[error("the value of {0} is not a URL this host reads")]
    CredentialNotAUrl(CredentialName),
    /// A credential whose value is neither https nor loopback: it would travel in the clear.
    #[error("the value of {0} is not an https or loopback URL, and is never sent in the clear")]
    InTheClear(CredentialName),
    /// The answer contained a credential's value, and is withheld.
    #[error("the answer contained the value of {0}, and is withheld")]
    Echoed(CredentialName),
    /// Past the most fetches one call may make.
    #[error("past the {} fetches one call may make", super::MAX_FETCHES)]
    TooManyFetches,
    /// A sink rendered more requests for one object than the host sends.
    #[error("past the {} requests one object may render", super::MAX_REQUESTS)]
    TooManyRequests,
    /// A request whose body is past what the host sends.
    #[error("a request body is past {} bytes", super::MAX_BODY)]
    BodyTooLarge,
    /// The request never left.
    #[error("unreachable")]
    Unreachable,
    /// No answer before the call's deadline.
    #[error("timed out")]
    TimedOut,
    /// The answer was lost, or larger than the host reads.
    #[error("lost")]
    Lost,
}
