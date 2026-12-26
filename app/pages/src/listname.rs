//! The owner's words for a chain and its list.

/// `chain` as the owner speaks of it.
#[must_use]
pub(crate) fn said(chain: &str) -> String {
    suzatary_base::chains::spoken(chain).to_owned()
}

/// The list's title: "Todos" on the first chain served, else the chain as the owner speaks of it.
#[must_use]
pub(crate) fn title(chain: &str, served: &[String]) -> String {
    match served.first() {
        Some(first) if served.len() > 1 && first != chain => {
            suzatary_base::chains::spoken(chain).to_owned()
        }
        _ => "Todos".to_owned(),
    }
}
