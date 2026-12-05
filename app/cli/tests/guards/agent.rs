//! `AGENT.md`, the guide a coding agent follows to set up a deployment: its generated sections
//! are the program's own output to the byte.

use super::repo;

use suzatary_cli::commands::init::options;
use suzatary_cli::commands::outbound;

/// Each section the program prints (the options of `suzatary init --options`, the codes of
/// `suzatary doctor --outbound`) is its output between the section's markers.
#[test]
fn the_guides_generated_sections_are_the_programs_own() {
    let text = std::fs::read_to_string(repo().join("AGENT.md")).expect("AGENT.md reads");
    for (begin, end, printed) in [
        (options::BEGIN, options::END, options::markdown()),
        (outbound::BEGIN, outbound::END, outbound::markdown()),
    ] {
        let from = text
            .find(begin)
            .expect("AGENT.md holds a section's first marker");
        let to = text[from..]
            .find(end)
            .map(|at| from + at + end.len() + 1)
            .expect("AGENT.md holds a section's last marker");
        assert_eq!(
            &text[from..to],
            printed,
            "AGENT.md's section {begin} is not the program's output; paste it between the markers"
        );
    }
}
