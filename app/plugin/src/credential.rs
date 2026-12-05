use suzatary_base::capability::Secret;

/// What a mail server's door signs in with. The door picks the mechanism by this alone: a
/// password by `LOGIN` or `AUTH PLAIN`, a bearer by `XOAUTH2`, so a bearer is never sent as a
/// password. A grant's stored value becomes one only through [`crate::credential`].
#[derive(Debug)]
pub enum Credential {
    Password(Secret),
    Bearer(Secret),
}
