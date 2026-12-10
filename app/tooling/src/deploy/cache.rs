use super::host::Wait;
use super::revision::Revision;
use super::{Deploy, refused, say};
use crate::Error;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

/// How one `scripts/app-builds.sh --cached` ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Fetched {
    /// Every output is in the store.
    Held,
    /// A cache lacks an output (75).
    Missed,
    /// Nix's own failure, in its words above.
    Failed,
}

impl Fetched {
    pub(super) fn of(status: ExitStatus) -> Fetched {
        match status.code() {
            Some(0) => Fetched::Held,
            Some(75) => Fetched::Missed,
            Some(_) | None => Fetched::Failed,
        }
    }
}

/// How the publication run of a commit ended, as `scripts/publication-run.sh` prints it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Publication {
    Success {
        url: String,
    },
    /// Its build step failed: the tree's builds failed.
    Unbuilt {
        url: String,
    },
    /// It ended otherwise, `conclusion` (an install, a fetch or the push).
    Failed {
        url: String,
        conclusion: String,
    },
    /// No run within the bound for one to appear.
    None,
    /// Still `status` after the bound.
    Running {
        url: String,
        status: String,
    },
    /// GitHub could not be asked.
    Unasked,
}

impl Publication {
    pub(super) fn parse(line: &str) -> Result<Publication, Error> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let owned = |word: &str| word.to_owned();
        Ok(match words[..] {
            ["success", url] => Publication::Success { url: owned(url) },
            ["unbuilt", url] => Publication::Unbuilt { url: owned(url) },
            ["failed", url, conclusion] => Publication::Failed {
                url: owned(url),
                conclusion: owned(conclusion),
            },
            ["none"] => Publication::None,
            ["running", url, status] => Publication::Running {
                url: owned(url),
                status: owned(status),
            },
            ["unasked"] => Publication::Unasked,
            _ => {
                return Err(Error::Malformed(format!(
                    "publication-run.sh answered \"{line}\""
                )));
            }
        })
    }
}

impl Deploy {
    /// Every output a unit start needs, from the binary cache, waiting for the publication run
    /// where it lacks one.
    pub(super) fn fetch_builds(&self, revision: &Revision, roots: &Path) -> Result<(), Error> {
        let fetch = || -> Result<Fetched, Error> {
            Ok(Fetched::of(
                self.host.run(
                    self.script("app-builds.sh")
                        .arg("--cached")
                        .arg(&revision.app)
                        .arg(roots.join("deploy-")),
                )?,
            ))
        };
        let unfetched = || {
            format!(
                "could not fetch the builds of {}; see nix's message above. Nothing moved.",
                self.short()
            )
        };
        match fetch()? {
            Fetched::Held => {
                say(format!(
                    "the binary cache held every build of {}",
                    self.short()
                ));
                return Ok(());
            }
            Fetched::Failed => return refused(unfetched()),
            Fetched::Missed => self.published(revision)?,
        }
        // The first fetch's miss stays in the nix-daemon's narinfo cache for its own TTL, and an
        // untrusted user cannot lower that per fetch, so the fetch is repeated until the TTL passes.
        let (bound, retry) = (self.environment.fetch_bound, self.environment.fetch_retry);
        let mut wait = Wait::new();
        let mut fetched = fetch()?;
        while fetched == Fetched::Missed && wait.again(&self.host, bound, retry)? {
            say(format!(
                "the binary cache still lacks a build of {}, perhaps from the nix-daemon's memory \
                 of the first miss: fetching again after {}s of at most {bound}s",
                self.short(),
                wait.slept
            ));
            fetched = fetch()?;
        }
        match fetched {
            Fetched::Held => Ok(()),
            Fetched::Failed => refused(unfetched()),
            Fetched::Missed => {
                let (status, ttl) = self.host.out(
                    Command::new("nix")
                        .args(["config", "show", "narinfo-cache-negative-ttl"])
                        .stderr(Stdio::null()),
                )?;
                let ttl = if status.success() {
                    ttl
                } else {
                    "unknown".into()
                };
                refused(format!(
                    "the publication run of {} succeeded, but the binary cache still lacked a \
                     build of {} after {bound}s of fetching every {retry}s. The host's \
                     narinfo-cache-negative-ttl is {ttl} seconds: a miss stays remembered that \
                     long (docs/OPERATOR.md). Nothing moved.",
                    revision.core.short(),
                    self.short()
                ))
            }
        }
    }

    /// The publication run of the pinned commit, of either event, waited for until it filled the
    /// cache: a commit no push run built (inside a train's push, or on a --ref branch) is built by
    /// a dispatched one.
    fn published(&self, revision: &Revision) -> Result<(), Error> {
        let e = &self.environment;
        let (remote, core) = (&revision.remote, &revision.core);
        let Some(publications) = e.publications.clone().or_else(|| github(remote)) else {
            return refused(format!(
                "no binary cache holds the builds of {}, and no publication run fills it: {remote} \
                 is not on GitHub (see SUZATARY_DEPLOY_PUBLICATIONS). Nothing moved.",
                self.short()
            ));
        };
        let at = core.short();
        say(format!(
            "no binary cache holds every build of {} yet: waiting for the publication run of {at} \
             in {publications} (at most {}s)",
            self.short(),
            e.cache_timeout
        ));
        let (_, line) = self.host.out(self.script("publication-run.sh").args([
            "gh",
            &publications,
            "any",
            &core.to_string(),
            &e.cache_appear.to_string(),
            &e.cache_timeout.to_string(),
            &e.cache_poll.to_string(),
        ]))?;
        match Publication::parse(&line)? {
            Publication::Success { url } => {
                say(format!(
                    "the publication run of {at} succeeded ({url}): fetching its builds"
                ));
                Ok(())
            }
            Publication::Unbuilt { url } => refused(format!(
                "the publication run of {at} failed in its build step ({url}). Nothing moved."
            )),
            Publication::Failed { url, conclusion } => refused(format!(
                "the publication run of {at} ended {conclusion} ({url}) without filling the binary \
                 cache. Re-run it (gh run rerun {} --repo {publications} --failed), then deploy \
                 again. Nothing moved.",
                url.rsplit('/').next().unwrap_or(&url)
            )),
            Publication::None => refused(format!(
                "no publication run of {at} appeared within {}s. Start one (gh workflow run \
                 publication.yml --repo {publications} --ref master -f commit={core}), then \
                 deploy again. Nothing moved.",
                e.cache_appear
            )),
            Publication::Running { url, status } => refused(format!(
                "the publication run of {at} was still {status} after {}s ({url}). Deploy again \
                 once it has ended. Nothing moved.",
                e.cache_timeout
            )),
            Publication::Unasked => refused(format!(
                "could not ask GitHub for the publication run of {at} (gh's words above). Nothing \
                 moved."
            )),
        }
    }
}

/// `owner/name` of a GitHub repository's URL, as its publication runs are asked by.
fn github(remote: &str) -> Option<String> {
    let (owner, name) = remote
        .strip_prefix("https://github.com/")?
        .split_once('/')?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    (!owner.is_empty() && !name.is_empty() && !name.contains('/'))
        .then(|| format!("{owner}/{name}"))
}
