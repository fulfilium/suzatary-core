//! A message as proposed.

use serde::{Deserialize, Serialize};

/// A message as proposed: exactly the fields `suzatary send` takes, with no Bcc because there is
/// none anywhere. An attachment is recorded by source and digest, never its bytes.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Default,
    Serialize,
    Deserialize,
    prodrome_data::literal::codec::Literal,
)]
#[literal(crate = prodrome_data, rename = "Email")]
pub struct Draft {
    /// The address to send as, one of this deployment's; the roster picks the transport at tap
    /// time.
    pub account: String,
    /// The visible recipients.
    pub to: Vec<String>,
    /// The visible copies.
    pub cc: Vec<String>,
    pub subject: String,
    /// The body, as plain text, like every outgoing message this program builds.
    pub body: String,
    /// The files it carries; omitted from the serde form when none, as every draft proposed
    /// before attachments was stored.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<suzatary_held::secretary::attached::Attached>,
}
