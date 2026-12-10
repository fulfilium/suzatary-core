//! The owner's words for a chain. The first chain a deployment serves is the owner's own list; no
//! store keeps a name for any other, so another chain is said by its own name.

/// The chain the owner's own todos live in (`[[chains]]`'s first entry in every deployment).
const OWN: &str = "life";

/// `chain` as the owner speaks of it.
#[must_use]
pub(crate) fn said(chain: &str) -> String {
    if chain == OWN { "My todos" } else { chain }.to_owned()
}

/// The list's title: "Todos" on the first chain served, else the chain as the owner speaks of it.
#[must_use]
pub(crate) fn title(chain: &str, served: &[String]) -> String {
    match served.first() {
        Some(first) if served.len() > 1 && first != chain => said(chain),
        _ => "Todos".to_owned(),
    }
}
