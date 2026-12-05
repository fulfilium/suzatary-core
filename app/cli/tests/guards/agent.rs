//! `AGENT.md`, the guide a coding agent follows to set up a deployment: its generated sections
//! are the program's own output to the byte.

use super::repo;

use suzatary_cli::commands::init::options;

fn guide() -> String {
    std::fs::read_to_string(repo().join("AGENT.md")).expect("AGENT.md reads")
}

#[test]
fn the_guides_options_are_inits_own() {
    let text = guide();
    let begin = text
        .find(options::BEGIN)
        .expect("AGENT.md holds the options' first marker");
    let end = text[begin..]
        .find(options::END)
        .map(|at| begin + at + options::END.len() + 1)
        .expect("AGENT.md holds the options' last marker");
    assert_eq!(
        &text[begin..end],
        options::markdown(),
        "AGENT.md's options are not `suzatary init --options`; paste its output between the markers"
    );
}

#[test]
fn the_guides_outbound_section_is_the_codes() {
    use suzatary_cli::commands::outbound;
    let text = guide();
    let begin = text
        .find(outbound::BEGIN)
        .expect("AGENT.md holds the outbound section's first marker");
    let end = text[begin..]
        .find(outbound::END)
        .map(|at| begin + at + outbound::END.len() + 1)
        .expect("AGENT.md holds the outbound section's last marker");
    assert_eq!(
        &text[begin..end],
        outbound::markdown(),
        "AGENT.md's outbound section is not `suzatary doctor --outbound`; paste its output \
         between the markers"
    );
}
