//! What the tool asks git, as a subprocess in the working directory: one reading of the
//! repository, git's own.

use crate::oid::Oid;
use crate::{Error, process};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// `git <args>`, ready for an environment or a directory before `process::out` runs it.
pub fn cmd<S: AsRef<OsStr>>(args: &[S]) -> Command {
    let mut cmd = Command::new("git");
    cmd.args(args);
    cmd
}

/// `git <args>`'s stdout; a failure names the command and git's words.
pub fn out<S: AsRef<OsStr>>(args: &[S]) -> Result<String, Error> {
    process::out(&mut cmd(args))
}

/// Whether `git <args>` exits 0, for a question git answers by its status alone (`rev-parse
/// --verify`, `cat-file -e`, `remote get-url`).
pub fn holds<S: AsRef<OsStr>>(args: &[S]) -> Result<bool, Error> {
    process::succeeds(&mut cmd(args), Stdio::null())
}

/// Whether `git <args>` did what it was asked, git's words on stderr shown: a fetch or a push.
pub fn act<S: AsRef<OsStr>>(args: &[S]) -> Result<bool, Error> {
    process::succeeds(&mut cmd(args), Stdio::inherit())
}

/// The repository's `.git`, shared by its worktrees.
pub fn common_dir() -> Result<PathBuf, Error> {
    out(&["rev-parse", "--path-format=absolute", "--git-common-dir"]).map(PathBuf::from)
}

pub fn top() -> Result<PathBuf, Error> {
    out(&["rev-parse", "--show-toplevel"]).map(PathBuf::from)
}

pub fn commit(name: &str) -> Result<Oid, Error> {
    Oid::parse(&out(&[
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("{name}^{{commit}}"),
    ])?)
}

pub fn tree(name: &str) -> Result<Oid, Error> {
    Oid::parse(&out(&[
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("{name}^{{tree}}"),
    ])?)
}

/// The name git gives the file at `path` as a blob, its bytes as they are.
pub fn hash_object(path: &Path) -> Result<Oid, Error> {
    Oid::parse(&out(&[
        OsStr::new("hash-object"),
        OsStr::new("--no-filters"),
        path.as_os_str(),
    ])?)
}

/// The name git gives `text` as a blob, written nowhere.
pub(crate) fn hash_text(text: &str) -> Result<Oid, Error> {
    Oid::parse(fed(&["hash-object", "--stdin"], text)?.trim())
}

/// `git <args>`'s stdout, `text` its stdin.
fn fed(args: &[&str], text: &str) -> Result<String, Error> {
    let mut git = cmd(args);
    git.stdin(Stdio::piped()).stdout(Stdio::piped());
    let failed = |why: String| Error::Run {
        command: format!("git {}", args.join(" ")),
        why,
    };
    let mut child = git.spawn().map_err(|e| failed(e.to_string()))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| failed("no stdin".into()))?;
    let text = text.to_owned();
    let writer = std::thread::spawn(move || std::io::Write::write_all(&mut stdin, text.as_bytes()));
    let out = child
        .wait_with_output()
        .map_err(|e| failed(e.to_string()))?;
    let _ = writer.join();
    if !out.status.success() {
        return Err(failed(format!("exited {}", out.status)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The repository on GitHub that the remote `core` names, `owner/name`.
pub fn core_repo() -> Result<String, Error> {
    out(&["config", "--get", "remote.core.url"])
        .ok()
        .as_deref()
        .and_then(github_repo)
        .ok_or_else(|| Error::Said("the remote `core` is not a GitHub repository.".into()))
}

/// `owner/name` of a GitHub remote's address.
pub(crate) fn github_repo(url: &str) -> Option<String> {
    let path = url.split_once("github.com")?.1.strip_prefix([':', '/'])?;
    let path = path.strip_suffix(".git").unwrap_or(path);
    let plain = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
    };
    match path.split('/').collect::<Vec<_>>()[..] {
        [owner, name] if plain(owner) && plain(name) => Some(path.to_owned()),
        _ => None,
    }
}
