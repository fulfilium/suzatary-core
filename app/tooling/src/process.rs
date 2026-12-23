//! A program the tool runs and reads.

use crate::Error;
use std::process::{Command, ExitStatus, Output, Stdio};

/// The command as a person would type it, for an error that names it.
fn shown(cmd: &Command) -> String {
    std::iter::once(cmd.get_program())
        .chain(cmd.get_args())
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

fn failed(cmd: &Command, why: String) -> Error {
    Error::Run {
        command: shown(cmd),
        why,
    }
}

/// The command's output whatever its status; only a program that did not start is an error.
pub(crate) fn output(cmd: &mut Command) -> Result<Output, Error> {
    cmd.output().map_err(|e| failed(cmd, e.to_string()))
}

/// The command's stdout without its last newline; a failure names the command and its words.
pub(crate) fn out(cmd: &mut Command) -> Result<String, Error> {
    let out = output(cmd)?;
    let text = String::from_utf8(answer(cmd, out)?)
        .map_err(|_| failed(cmd, "its answer is not UTF-8".into()))?;
    Ok(text.strip_suffix('\n').unwrap_or(&text).to_owned())
}

fn answer(cmd: &Command, out: Output) -> Result<Vec<u8>, Error> {
    if out.status.success() {
        return Ok(out.stdout);
    }
    let said = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    Err(failed(
        cmd,
        if said.is_empty() {
            format!("exited {}", out.status)
        } else {
            said
        },
    ))
}

/// The bytes the command answers when `text` is its stdin: written while it answers, since a
/// command may fill its stdout before it has read everything. Stdout and stderr go where the
/// command sends them, and only a piped one is read here. A command that leaves part of `text`
/// unread failed, whatever its status.
pub(crate) fn fed(cmd: &mut Command, text: &str) -> Result<Vec<u8>, Error> {
    use std::io::Write as _;
    let ran = (|| {
        let mut child = cmd.stdin(Stdio::piped()).spawn()?;
        let stdin = child.stdin.take();
        std::thread::scope(|scope| {
            let written = scope.spawn(move || match stdin {
                Some(mut stdin) => stdin.write_all(text.as_bytes()),
                None => Ok(()),
            });
            let out = child.wait_with_output()?;
            let written = written
                .join()
                .unwrap_or_else(|p| std::panic::resume_unwind(p));
            Ok::<_, std::io::Error>((out, written))
        })
    })();
    let (out, written) = ran.map_err(|e| failed(cmd, e.to_string()))?;
    let bytes = answer(cmd, out)?;
    written.map_err(|e| failed(cmd, e.to_string()))?;
    Ok(bytes)
}

/// Whether the command exits 0, its stdout dropped and its stderr where `stderr` sends it.
pub(crate) fn succeeds(cmd: &mut Command, stderr: Stdio) -> Result<bool, Error> {
    cmd.stdout(Stdio::null())
        .stderr(stderr)
        .status()
        .map(|status| status.success())
        .map_err(|e| failed(cmd, e.to_string()))
}

/// The command's status and its stdout and stderr as one text, in the order it wrote them.
pub(crate) fn said(cmd: &mut Command) -> Result<(ExitStatus, String), Error> {
    use std::io::Read as _;
    let spawned = (|| {
        let (mut read, write) = std::io::pipe()?;
        cmd.stdout(write.try_clone()?).stderr(write);
        let mut child = cmd.spawn()?;
        // The command holds the pipe's write ends until it is dropped: the read must see its end.
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
        let mut text = Vec::new();
        read.read_to_end(&mut text)?;
        Ok::<_, std::io::Error>((child.wait()?, text))
    })();
    let (status, text) = spawned.map_err(|e| failed(cmd, e.to_string()))?;
    Ok((
        status,
        String::from_utf8_lossy(&text)
            .trim_end_matches('\n')
            .to_owned(),
    ))
}

/// The command's status, its output left where the tool's own goes.
pub(crate) fn status(cmd: &mut Command) -> Result<ExitStatus, Error> {
    cmd.status().map_err(|e| failed(cmd, e.to_string()))
}
