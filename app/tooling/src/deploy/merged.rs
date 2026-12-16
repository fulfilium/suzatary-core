//! The deploy log: one `<time> live <number>` line for each pull request a deploy made live.

use super::found::Site;
use super::host::git;
use super::{Deploy, say};
use crate::Error;
use crate::instant::Instant;
use crate::oid::Oid;
use std::collections::HashSet;
use std::fmt::Write as _;
use std::io::Write;
use std::path::PathBuf;

const LIVE: &str = "live";

impl Site {
    pub(super) fn deploy_log(&self) -> PathBuf {
        self.roots.with_file_name("deploy.log")
    }
}

/// The pull requests whose merge commits `subjects` name and `log` does not yet hold, in order.
fn unlogged(subjects: &str, log: &str) -> Vec<u64> {
    let logged: HashSet<u64> = log
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            (fields.nth(1)? == LIVE).then_some(fields.next()?.parse().ok()?)
        })
        .collect();
    subjects
        .lines()
        .filter_map(|subject| {
            subject
                .strip_prefix("Merge pull request #")?
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        })
        .filter(|number| !logged.contains(number))
        .collect()
}

fn lines(at: Instant, numbers: &[u64]) -> String {
    let mut text = String::new();
    for number in numbers {
        let _ = writeln!(text, "{at} {LIVE} {number}");
    }
    text
}

impl Deploy {
    /// Appends a line for each pull request merged into `core` since `previous`, the app the lock
    /// named before this deploy. Called once the journeys passed: a deploy that reverts never
    /// gets here. A pull request already in the log is not written again, so a rollback followed
    /// by a deploy forward does not repeat the ones it passed over. A previous app the followed
    /// clone never fetched has no range, so nothing is written.
    pub(super) fn log_live(&mut self, site: &Site, previous: &Oid, core: &Oid) {
        if let Err(why) = self.append_live(site, previous, core) {
            say(format!(
                "the pull requests of {} were not written to {}: {why}",
                self.short(),
                site.deploy_log().display()
            ));
            self.late = true;
        }
    }

    fn append_live(&self, site: &Site, previous: &Oid, core: &Oid) -> Result<(), Error> {
        let mirror = site.git_dir.join("suzatary-followed.git");
        let held = self.host.run(
            git(
                &mirror,
                &["cat-file", "-e", &format!("{previous}^{{commit}}")],
            )
            .stderr(std::process::Stdio::null()),
        )?;
        if !held.success() {
            return Ok(());
        }
        let range = format!("{previous}..{core}");
        let subjects = self.host.text(&mut git(
            &mirror,
            &[
                "log",
                "--first-parent",
                "--merges",
                "--reverse",
                "--format=%s",
                &range,
            ],
        ))?;
        let path = site.deploy_log();
        let io = |source| Error::Io {
            path: path.clone(),
            source,
        };
        let log = match std::fs::read_to_string(&path) {
            Err(source) if source.kind() != std::io::ErrorKind::NotFound => return Err(io(source)),
            Err(_) => String::new(),
            Ok(log) => log,
        };
        let new = lines(Instant::now(), &unlogged(&subjects, &log));
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut file| file.write_all(new.as_bytes()))
            .map_err(io)?;
        say(format!(
            "{} pull request(s) written to {}",
            new.lines().count(),
            path.display()
        ));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUBJECTS: &str =
        "Merge pull request #7 from example/a\nMerge pull request #9 from example/b\n";

    #[test]
    fn a_release_of_two_pull_requests_writes_two_lines_and_a_rollback_none() {
        let at = Instant::parse("2026-12-16T10:00:00Z").unwrap();
        let first = lines(at, &unlogged(SUBJECTS, ""));
        assert_eq!(
            first,
            "2026-12-16T10:00:00Z live 7\n2026-12-16T10:00:00Z live 9\n"
        );
        // The same release again, or a rollback (an empty range) followed by a deploy forward.
        assert_eq!(unlogged(SUBJECTS, &first), Vec::<u64>::new());
        assert_eq!(unlogged("", &first), Vec::<u64>::new());
    }
}
