//! The plugins' stores on disk that no declared plugin owns.

/// Remove each directory under `root` that none of `names` names (an undeclared plugin's store,
/// which no sync begins again); answers how many.
///
/// # Errors
/// `root` unlisted, or a directory not removed.
pub(super) fn remove_unowned(root: &std::path::Path, names: &[&str]) -> Result<usize, String> {
    let failed = |why: std::io::Error| format!("{}: {why}", root.display());
    let Some(entries) =
        suzatary_os::present::Present::present(std::fs::read_dir(root)).map_err(failed)?
    else {
        return Ok(0);
    };
    let mut removed = 0;
    for entry in entries {
        let entry = entry.map_err(failed)?;
        let owned = names.iter().any(|name| entry.file_name() == **name);
        if !owned && entry.file_type().map_err(failed)?.is_dir() {
            std::fs::remove_dir_all(entry.path()).map_err(failed)?;
            removed += 1;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_undeclared_plugins_store_is_removed() {
        let dir = suzatary_testkit::scratch("plugin-stores");
        for account in ["ada-at-example-test", "bo-at-example-test"] {
            std::fs::create_dir_all(dir.path().join(account).join("store/objects"))
                .expect("a store");
        }
        std::fs::write(dir.path().join("note"), b"not a store").expect("writes");
        assert_eq!(remove_unowned(dir.path(), &["ada-at-example-test"]), Ok(1));
        assert!(dir.path().join("ada-at-example-test/store").exists());
        assert!(!dir.path().join("bo-at-example-test").exists());
        assert!(
            dir.path().join("note").exists(),
            "only directories are stores"
        );
        assert_eq!(
            remove_unowned(&dir.path().join("none"), &[]),
            Ok(0),
            "no directory, nothing to remove"
        );
    }
}
