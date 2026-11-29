//! The release file reads as the cut prints it. What a cut reads of the changelog and its
//! fragments, the merge gate's `changelog` step reads with the cut's own code (`release dry-cut`).

use super::repo;

/// The release file's data lines are the cut's print under a header the cut keeps, so a binary of
/// an older revision cuts this tree without moving the header's words. No library crate reads the
/// release file, so a release moves no library's inputs.
#[test]
fn the_tree_s_release_reads_and_prints_as_itself() {
    let path = repo().join("app/release.toml");
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("skipped: no {}", path.display());
        return;
    };
    let released =
        suzatary_release::release::Released::parse(&text).expect("app/release.toml reads");
    assert_eq!(
        released.print_over(&text),
        text,
        "app/release.toml's data is the cut's print, under the header it holds"
    );
}
