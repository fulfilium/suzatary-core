//! A store's `.gitignore` in its present form: each of the store's files local to one machine
//! on a line of its own, as the Prodrome's `verify` asks from 85e5083 on.

/// The present `.gitignore` of a store the Prodrome begins.
pub const STORE: &str = "/.heads\n/.writes\n";
/// The present `.gitignore` of a store `suzatary prodrome init` charters private.
pub const PRIVATE_CHARTER: &str = "/.heads\n/.lock\n/.writes\n";
/// The present `.gitignore` of a store `suzatary prodrome init` charters public.
pub const PUBLIC_CHARTER: &str = "/.heads\n/.lock\n/_site\n/.writes\n";

/// The file `suzatary prodrome init` charters a store with.
pub const CHARTER: &str = "charter.toml";

#[cfg(test)]
mod tests {
    use super::*;

    /// LAW: the Prodrome writes [`STORE`] for a store it begins, and its `verify` reports a
    /// `.gitignore` that lacks `/.writes`.
    #[test]
    fn the_prodrome_writes_the_present_form_and_verify_finds_a_store_without_the_mark() {
        use prodrome_store::store::EventStore;
        use suzatary_record::record::{GENESIS, TodoEvent};
        let dir = suzatary_testkit::scratch("ignores");
        let fresh = dir.path().join("fresh");
        EventStore::<TodoEvent, _>::new(&fresh, prodrome_data::policy::Untrusted::none())
            .init(GENESIS)
            .expect("begins");
        assert_eq!(
            std::fs::read_to_string(fresh.join(".gitignore")).expect("written"),
            STORE
        );

        let old = dir.path().join("old");
        let store = EventStore::<TodoEvent, _>::new(&old, prodrome_data::policy::Untrusted::none());
        store.init(GENESIS).expect("begins");
        std::fs::write(old.join(".gitignore"), "/.heads\n").expect("the old form");
        assert!(
            store
                .verify()
                .iter()
                .any(|finding| matches!(finding, prodrome_dag::dag::Finding::Unignored(".writes"))),
            "{:?}",
            store.verify()
        );
    }
}
