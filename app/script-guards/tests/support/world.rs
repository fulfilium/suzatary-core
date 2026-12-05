//! What the guards that run a script in a throwaway repository share: git as one fixed identity
//! that reads no configuration of the machine, files written under a directory, and a `PATH`
//! with a directory of stubs ahead of the real one.

use std::path::Path;
use std::process::Command;

/// A command that reads no global or system git configuration and commits as one fixed
/// identity.
pub fn isolated(mut cmd: Command) -> Command {
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t");
    cmd
}

/// What `git <args>` prints in `cwd`, trimmed; it fails the test when git does.
pub fn git(cwd: &Path, args: &[&str]) -> String {
    let mut cmd = isolated(Command::new("git"));
    let out = cmd
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    assert!(out.status.success(), "git {args:?}: {}", text(&out.stderr));
    text(&out.stdout).trim().to_owned()
}

pub fn write(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("parent dirs");
    std::fs::write(&path, content).unwrap_or_else(|e| panic!("{rel}: {e}"));
}

pub fn text(out: &[u8]) -> String {
    String::from_utf8_lossy(out).into_owned()
}

/// The `PATH` with `dir` ahead of the inherited one, never instead of it.
pub fn path_ahead(dir: &Path) -> String {
    format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}
