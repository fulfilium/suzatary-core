use super::io;
use crate::Error;
use crate::data_tree::DataTree;
use std::path::Path;

/// The served data tree under `to`, its instance file included as a file. `copy_file_range`
/// shares extents where the file system can. Left out: the repository, each store's record of
/// heads (the copy takes no lock), and the keys of the lines' words and the cards' values.
pub(super) fn copy_served(tree: &DataTree, to: &Path) -> Result<(), Error> {
    copy_tree(tree.root(), to)?;
    let instance = to.join("instance.toml");
    // A link into the served tree would carry a write back to it.
    if instance.symlink_metadata().is_ok() {
        std::fs::remove_file(&instance).map_err(io(&instance))?;
    }
    std::fs::copy(tree.instance(), &instance).map_err(io(&instance))?;
    Ok(())
}

fn left_out(name: &str) -> bool {
    matches!(name, ".git" | ".heads")
        || name.ends_with("-lines-keys")
        || name.ends_with("-card-keys")
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), Error> {
    std::fs::create_dir_all(to).map_err(io(to))?;
    for entry in std::fs::read_dir(from).map_err(io(from))? {
        let entry = entry.map_err(io(from))?;
        if entry.file_name().to_str().is_some_and(left_out) {
            continue;
        }
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type().map_err(io(&source))?;
        if kind.is_symlink() {
            let link = std::fs::read_link(&source).map_err(io(&source))?;
            std::os::unix::fs::symlink(link, &target).map_err(io(&target))?;
        } else if kind.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            std::fs::copy(&source, &target).map_err(io(&target))?;
        }
    }
    Ok(())
}
