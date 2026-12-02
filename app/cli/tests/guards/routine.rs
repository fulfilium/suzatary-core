//! The coding routine's saved prompt, `docs/CODINGSESSION-ROUTINE.md`: the sessions it starts
//! push to a public repository, so the prompt names that repository, tells the session to name
//! its branch by the fire's link, and asks for no session link anywhere.

use suzatary_inbox::coding::{BRANCH_PREFIX, LINK_LINE};

use super::repo;

/// The repository every session works in, and the only one.
const REPOSITORY: &str = "fulfilium/suzatary-core";

/// The doc whole, and the saved prompt: the text between its two `---` rules.
fn routine() -> (String, String) {
    let doc = std::fs::read_to_string(repo().join("docs/CODINGSESSION-ROUTINE.md"))
        .expect("the routine's doc reads");
    let parts: Vec<&str> = doc.split("\n---\n").collect();
    assert_eq!(parts.len(), 3, "the prompt stands between two `---` rules");
    let prompt = parts[1].to_owned();
    (doc, prompt)
}

/// No line of the doc points at a session's page, so no prompt it holds can ask a session to
/// write one; the prompt names this repository and the branch the poll reads by the link.
#[test]
fn routine_prompt_names_this_repository_and_no_session_link() {
    let (doc, prompt) = routine();
    for page in ["claude.ai/code/session", "claude.ai/code/cse"] {
        assert!(!doc.contains(page), "the routine's doc names {page:?}");
    }
    assert!(prompt.contains(REPOSITORY), "the prompt names {REPOSITORY}");
    assert!(
        prompt.contains("PUBLIC"),
        "the prompt says the repository is public"
    );
    assert!(
        prompt.contains(LINK_LINE.trim_end()),
        "the prompt names the payload's {LINK_LINE:?} line"
    );
    let branch = format!("{BRANCH_PREFIX}<link>-<slug>");
    assert!(prompt.contains(&branch), "the prompt names {branch}");
    assert!(
        !prompt.contains("docs/reports"),
        "the prompt asks for no report file"
    );
}
