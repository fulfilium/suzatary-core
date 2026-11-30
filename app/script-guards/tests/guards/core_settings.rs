//! `scripts/core-settings.sh --dry`: it sends `gh` only the calls that read, and prints every other
//! one. The wrapper's own `reads` is run over calls of each kind, and the whole script is run
//! against a `gh` stand-in on `PATH` that records what it was sent.

use super::{Scratch, repo};
use std::process::Command;

fn script() -> String {
    std::fs::read_to_string(repo().join("scripts/core-settings.sh")).expect("core-settings.sh")
}

/// The script's `reads` function, from its first line to the first `}` line.
fn reads_function(text: &str) -> String {
    let from = text.find("\nreads() {\n").expect("reads()") + 1;
    let to = from + text[from..].find("\n}\n").expect("its end") + 3;
    text[from..to].to_owned()
}

/// `gh api` with a field, a body or a method other than GET writes, and `--dry` sends none of
/// them; only a view, a secret list and a plain `api` read go out.
#[test]
fn the_dry_run_sends_only_the_calls_that_read() {
    let function = reads_function(&script());
    let cases: [(&[&str], bool); 15] = [
        (&["repo", "view", "a/b", "--json", "visibility"], true),
        (&["secret", "list", "--repo", "a/b"], true),
        (&["api", "repos/a/b/rulesets", "--jq", ".[]"], true),
        (&["api", "-X", "GET", "repos/a/b"], true),
        (&["api", "--method=GET", "repos/a/b"], true),
        (
            &["api", "repos/a/b/statuses/c", "-f", "state=success"],
            false,
        ),
        (&["api", "-F", "enabled=true", "repos/a/b"], false),
        (&["api", "--field=a=1", "repos/a/b"], false),
        (&["api", "--raw-field", "a=1", "repos/a/b"], false),
        (&["api", "--input", "-", "repos/a/b"], false),
        (&["api", "-X", "PUT", "repos/a/b"], false),
        (&["api", "-XDELETE", "repos/a/b"], false),
        (&["api", "--method", "POST", "repos/a/b"], false),
        (&["secret", "set", "TOKEN", "--env", "e"], false),
        (&["secret", "delete", "TOKEN"], false),
    ];
    for (call, read) in cases {
        let status = Command::new("bash")
            .args(["-c", &format!("{function}reads \"$@\""), "reads"])
            .args(call)
            .status()
            .expect("bash runs");
        assert_eq!(status.success(), read, "{call:?}");
    }

    let scratch = Scratch::new("core-settings");
    let log = scratch.join("sent");
    let stub = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\ncase \"$*\" in \"repo view\"*) echo PUBLIC ;; esac\n",
        log.display()
    );
    let _ = suzatary_testkit::fake_program(&scratch, "gh", &stub);
    let out = Command::new(repo().join("scripts/core-settings.sh"))
        .args(["--dry", "example/core"])
        .env(
            "PATH",
            format!(
                "{}:{}",
                scratch.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .stdin(std::process::Stdio::null())
        .output()
        .expect("the script runs");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{out:?}");
    assert!(said.contains("would run: gh api --silent -X PUT"), "{said}");
    let sent = std::fs::read_to_string(&log).expect("gh was asked");
    for call in sent.lines() {
        let words: Vec<&str> = call.split(' ').collect();
        let writes = words.iter().any(|w| {
            ["-f", "-F", "--input", "--field", "--raw-field"].contains(w)
                || ["PUT", "POST", "PATCH", "DELETE"].contains(w)
        }) || call.starts_with("secret set")
            || call.starts_with("secret delete");
        assert!(!writes, "--dry sent {call}");
    }
}
