//! What a plugin is named and may name, and why the host refused it.

mod credential;
mod header;
mod name;
mod origin;
mod refusal;
mod said;
mod server;
mod url;

pub use credential::CredentialName;
pub use header::{HeaderName, MAX_HEADER_VALUE, printable};
pub use name::PluginName;
pub use origin::{Origin, Scheme};
pub use refusal::Refusal;
pub use said::{MAX_SAID, Said};
pub use server::Server;
pub use url::PluginUrl;

/// The most fetches one call may make; past it each is refused unsent.
pub const MAX_FETCHES: usize = 64;

/// The most requests a sink may render for one object; past it the whole set is refused.
pub const MAX_REQUESTS: usize = 64;

/// The most bytes of the body of one request a sink renders.
pub const MAX_BODY: usize = 256 * 1024;

/// Why a `[[plugins]]` table was refused; it names the offending text, and a manifest holds no
/// secret to leak.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ManifestError {
    /// Not `[a-z][a-z0-9]{0,31}`.
    #[error("{0:?} is not a plugin name (a lowercase letter, then lowercase letters or digits)")]
    BadName(String),
    /// Not a relative `.wasm` path of plain segments.
    #[error("{0:?} is not a component path (relative, plain segments, ending in .wasm)")]
    BadComponent(String),
    /// Not a relative `.schema` path of plain segments.
    #[error("{0:?} is not a schema path (relative, plain segments, ending in .schema)")]
    BadSchema(String),
    /// A table with no `schema`, which only a search plugin's had.
    #[error(
        "the [[plugins]] table {0:?} pins no schema: search plugins are gone and the box searches \
         through its model, so remove that whole table"
    )]
    NoSchema(String),
    /// A table's `account` that is no address.
    #[error("the account of a [[plugins]] table: {0}")]
    BadAccount(String),
    /// A table that names whose sign-in it holds and declares none.
    #[error("the [[plugins]] table {0:?} names an account and has no sign-in to hold")]
    AccountNoSignIn(String),
    /// Not `release:<bundle>`, `plugins:<commit>` or `data:<path>`.
    #[error(
        "{0:?} is not where a bundle comes from (release:<bundle>, plugins:<40-hex commit> or \
         data:<relative path>)"
    )]
    BadFrom(String),
    /// Not `sha256:` and 64 lower-case hex digits.
    #[error("{0:?} is not a digest (sha256: and 64 lower-case hex digits)")]
    BadDigest(String),
    /// Not `http(s)://host[:port]`.
    #[error("{0:?} is not an origin (http(s)://host[:port], nothing after it)")]
    BadOrigin(String),
    /// An origin named twice, whole or under prefixes.
    #[error("{0} is allowed twice")]
    DuplicateOrigin(String),
    /// Not a header name a plugin may declare: a token of letters, digits and `-`, and none of the
    /// headers that carry an identity or frame the message.
    #[error("{0:?} is not a header a plugin may declare")]
    BadHeader(String),
    /// A header declared twice.
    #[error("the header {0} is declared twice")]
    DuplicateHeader(String),
    /// A credential outside `PLUGIN_<NAME>_`.
    #[error("{name:?} is not a credential this plugin may name: it must start with {prefix}")]
    CredentialOutsideNamespace {
        /// The name the manifest gave.
        name: String,
        /// The namespace it had to be in.
        prefix: String,
    },
    /// A credential or a grant declared twice, or under one name as both.
    #[error("{0} is declared twice")]
    DuplicateCredential(String),
    /// Not `host:port`.
    #[error("{0:?} is not a server (host:port, nothing before or after it)")]
    BadServer(String),
    /// A server named twice.
    #[error("{0} is declared twice as a server")]
    DuplicateServer(String),
    /// Not a flow the host signs in with.
    #[error(
        "{0:?} is not a flow the host signs in with (password, device-code, auth-code, jwt-bearer)"
    )]
    BadFlow(String),
    /// A flow's table that is missing a part or holds one the flow cannot use.
    #[error("the flow of {grant} is refused: {why}")]
    FlowData {
        /// The grant's name.
        grant: String,
        /// What is wrong, naming no secret.
        why: String,
    },
    /// A grant for nothing.
    #[error("{0} declares no purpose: a grant reads, sends, or both")]
    EmptyPurpose(String),
    /// A purpose word other than `read` and `send`, or one of them twice.
    #[error("{0:?} is not a purpose (read or send, each at most once)")]
    BadPurpose(String),
    /// A grant whose `parts` its flow cannot hold: none for an authorization code, any for a
    /// flow that declares no parts, or a part its flow does not declare.
    #[error("the parts of {grant} are refused: {why}")]
    GrantParts {
        /// The grant's name.
        grant: String,
        /// What is wrong.
        why: String,
    },
    /// A grant table with no flow, which names a grant no other plugin of the instance declares.
    #[error("{0} declares no flow, and no other plugin of this instance declares it")]
    NoSuchGrant(String),
    /// Two `[[plugins]]` tables of one name, which is a store's directory and a namespace.
    #[error("the plugin {0:?} is declared twice")]
    DuplicatePlugin(String),
    /// A grant that names no place, or a server and an origin both.
    #[error("{0} must name one server, or one origin with its paths")]
    GrantPlaces(String),
    /// A `[submission]` whose `grant` the manifest does not declare.
    #[error("the [submission] names the grant {0}, which this manifest does not declare")]
    SubmissionGrant(String),
    /// A `[submission]` whose grant cannot send, or does not reach the server or url it names.
    #[error("the [submission] is refused: {0}")]
    SubmissionRefused(String),
    /// A `[submission]` `endpoint` or `url` that is not one.
    #[error("the [submission]'s {key} {text:?} is not {wanted}")]
    BadSubmission {
        /// `endpoint` or `url`.
        key: &'static str,
        /// What the manifest wrote.
        text: String,
        /// What the key must be.
        wanted: &'static str,
    },
    /// A `[submission]` `field` that is empty.
    #[error("the [submission]'s field is empty")]
    EmptySubmissionField,
    /// Not a path prefix: `/`, plain segments, and `/` at the end.
    #[error("{0:?} is not a path prefix (starts and ends with /, plain segments between)")]
    BadPath(String),
    /// A grant whose flow sends a bearer token, aimed at an origin that is neither https nor
    /// loopback: the token would travel in the clear.
    #[error("{grant} sends a bearer token to {origin}, which is neither https nor loopback")]
    GrantInTheClear {
        /// The grant's name.
        grant: String,
        /// The origin it named.
        origin: String,
    },
    /// A grant reaching a place its plugin does not declare among its servers or origins.
    #[error("{grant} reaches {place}, which the plugin does not declare")]
    UndeclaredPlace {
        /// The grant's name.
        grant: String,
        /// The server or origin it named.
        place: String,
    },
    /// Words for what a plugin does that are no one line of at most [`MAX_DOES`] bytes.
    #[error(
        "`does` is {0:?}: it must be one line of at most {MAX_DOES} bytes, with no brace but \
         {{label}}"
    )]
    BadDoes(String),
    /// A key, or a value of a closed list, that `[setup]` or one of its parts does not hold.
    #[error("{0:?} is not something a bundle's [setup] holds there")]
    SetupKey(String),
    /// A part `[setup]` must hold, missing or of another type.
    #[error("the setup has no {0}")]
    SetupMissing(&'static str),
    /// Not one of the closed groups.
    #[error("{0:?} is not a group of the overview")]
    SetupGroup(String),
    /// A table a setup writes that the manifest parser refuses for one option of its choice.
    #[error("the table the setup writes is refused: {0}")]
    SetupTable(String),
    /// A text over [`MAX_SETUP_TEXT`] bytes, named by what it is.
    #[error("the setup's {0} is over {MAX_SETUP_TEXT} bytes")]
    SetupText(&'static str),
    /// A step, a parameter or a purpose the host does not host yet, named by its kind.
    #[error("the setup's {0} is not hosted yet")]
    SetupUnhosted(String),
    /// A secret step's name in the plugin's namespace that is not the link its label names, the
    /// one secret this stage hosts.
    #[error("{name:?} is not a secret a step may name here: it must be {link}")]
    SetupSecret {
        /// The name the manifest gave.
        name: String,
        /// The one spelling a step may give in this stage.
        link: String,
    },
}

/// The most bytes of a bundle's `does`, which a page draws as a heading.
pub const MAX_DOES: usize = 96;

/// The most bytes of one text a bundle's `[setup]` holds: a title, a label or a step's text.
pub const MAX_SETUP_TEXT: usize = 2048;
