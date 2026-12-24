//! `train cache-unserved`: what a publication run sends to the binary cache, measured in both of
//! publication.yml's jobs.
//!
//! The upstream cache is asked about every path, the project's cache about those upstream does
//! not hold; a path is unserved only when both said so. A path either cache could not be asked
//! about fails the run by name and writes no list, so no list that may be wrong reaches the push.
//!
//! `closure` (the build job): served is what either cache serves. `list` (the push job): the list
//! named no served path when the build job took it, so a path upstream serves now is an error (the
//! list was made wrongly or forged, and sending it would sign the build job's bytes for a path the
//! box also trusts from upstream). A path the project's cache serves now was pushed since by
//! another publication run, whose tree shares it: it is skipped.

use crate::{Error, process};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const ROOT: &str = "/nix/store/";
const HASH: usize = 32;
/// Nix's base-32 digits, which leave out `e`, `o`, `u` and `t`.
const DIGITS: &str = "0123456789abcdfghijklmnpqrsvwxyz";
const WIDTH: usize = 16;
const TRIES: u32 = 5;
/// One cache's measure ends this long after its first question, whatever the number of paths.
const CUT_OFF: Duration = Duration::from_mins(5);
const SIZES_AT_ONCE: usize = 500;
/// Failed questions the error shows.
const SHOWN: usize = 5;

/// `/nix/store/<hash>-<name>`, the hash 32 characters of nix's base-32.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct StorePath(String);

impl StorePath {
    pub(crate) fn parse(text: &str) -> Result<StorePath, Error> {
        let named = text
            .strip_prefix(ROOT)
            .and_then(|rest| rest.split_at_checked(HASH))
            .filter(|(hash, rest)| {
                hash.chars().all(|c| DIGITS.contains(c))
                    && rest.strip_prefix('-').is_some_and(|name| !name.is_empty())
            });
        match named {
            Some(_) => Ok(StorePath(text.to_owned())),
            None => Err(Error::Malformed(format!("\"{text}\" is no store path"))),
        }
    }

    fn hash(&self) -> &str {
        &self.0[ROOT.len()..][..HASH]
    }
}

/// Which job asks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    Closure,
    List,
}

/// What a cache said when asked about a path, short of an answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Reply {
    Status(u16),
    CurlExit(i32),
}

impl std::fmt::Display for Reply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Reply::Status(status) => write!(f, "{status}"),
            Reply::CurlExit(code) => write!(f, "curl-exit-{code}"),
        }
    }
}

/// A cache's answer about one path: its own "yes" (status 200), its own "no" (404, the "no" of
/// cache.nixos.org and of Cachix alike), or the last thing it said instead, if it was asked at
/// all before the cut-off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Answer {
    Held,
    Absent,
    Unknown(Option<Reply>),
}

/// A cache that answers about store paths.
pub(crate) trait Cache: Sync {
    fn name(&self) -> &str;

    /// The answer, the question not begun at or after `until`.
    fn ask(&self, path: &StorePath, until: Instant) -> Answer;
}

/// A cache served over HTTP, asked through `curl` for the path's narinfo.
pub(crate) struct Narinfo(pub(crate) String);

impl Narinfo {
    fn probe(&self, path: &StorePath) -> Reply {
        let mut curl = Command::new("curl");
        curl.args([
            "-sI",
            "-o",
            "/dev/null",
            "--connect-timeout",
            "5",
            "--max-time",
            "10",
        ])
        .args(["-w", "%{http_code}"])
        .arg(format!("{}/{}.narinfo", self.0, path.hash()));
        match process::output(&mut curl) {
            Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
                .parse()
                .map_or(Reply::Status(0), Reply::Status),
            Ok(out) => Reply::CurlExit(out.status.code().unwrap_or(-1)),
            Err(_) => Reply::CurlExit(-1),
        }
    }
}

impl Cache for Narinfo {
    fn name(&self) -> &str {
        &self.0
    }

    fn ask(&self, path: &StorePath, until: Instant) -> Answer {
        asked_again(until, || self.probe(path), std::thread::sleep)
    }
}

/// A question asked up to five times, with pauses of 1, 2, 4 and 8 seconds, whatever failed: an
/// answer on any try is the path's answer. No try starts at or past `until` and no pause ends
/// past it.
pub(crate) fn asked_again(
    until: Instant,
    mut probe: impl FnMut() -> Reply,
    mut pause: impl FnMut(Duration),
) -> Answer {
    let mut last = None;
    let mut wait = Duration::from_secs(1);
    for attempt in 1..=TRIES {
        if Instant::now() >= until {
            break;
        }
        match probe() {
            Reply::Status(200) => return Answer::Held,
            Reply::Status(404) => return Answer::Absent,
            reply => last = Some(reply),
        }
        if attempt == TRIES || Instant::now() + wait >= until {
            break;
        }
        pause(wait);
        wait *= 2;
    }
    Answer::Unknown(last)
}

/// Each path of `paths` split by what `cache` said, in `paths`' order.
struct Asked<'a> {
    held: Vec<&'a StorePath>,
    absent: Vec<&'a StorePath>,
}

/// `cache`'s answers about `paths`, sixteen questions at a time. A path left unknown fails.
fn ask_all<'a>(cache: &dyn Cache, paths: &'a [StorePath]) -> Result<Asked<'a>, Error> {
    let until = Instant::now() + CUT_OFF;
    let next = AtomicUsize::new(0);
    let mut answers: Vec<(usize, Answer)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..WIDTH)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let at = next.fetch_add(1, Ordering::Relaxed);
                        let Some(path) = paths.get(at) else {
                            break mine;
                        };
                        mine.push((at, cache.ask(path, until)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|p| std::panic::resume_unwind(p))
            })
            .collect()
    });
    answers.sort_by_key(|(at, _)| *at);
    let mut asked = Asked {
        held: Vec::new(),
        absent: Vec::new(),
    };
    let mut unknown = Vec::new();
    for (at, answer) in answers {
        match answer {
            Answer::Held => asked.held.push(&paths[at]),
            Answer::Absent => asked.absent.push(&paths[at]),
            Answer::Unknown(last) => unknown.push((&paths[at], last)),
        }
    }
    if unknown.is_empty() {
        return Ok(asked);
    }
    let shown = unknown
        .iter()
        .take(SHOWN)
        .map(|(path, last)| {
            let last = last.map_or("not asked before the cut-off".to_owned(), |r| r.to_string());
            format!("{} ({last})", path.0)
        })
        .collect::<Vec<_>>()
        .join("\n");
    Err(Error::Said(format!(
        "{} could not be asked about {} paths ({TRIES} tries each): nothing pushed\n{shown}",
        cache.name(),
        unknown.len()
    )))
}

/// What a publication run does with its paths.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Partition {
    /// Served by a cache, sorted.
    pub(crate) served: BTreeSet<StorePath>,
    /// Held by none, in the input's order.
    pub(crate) unserved: Vec<StorePath>,
}

/// `input` partitioned by what the two caches hold. `size` is the NAR size in bytes of the
/// unserved paths, and a sum over `limit` fails.
pub(crate) fn partition(
    mode: Mode,
    input: &[StorePath],
    upstream: &dyn Cache,
    cache: &dyn Cache,
    size: impl FnOnce(&[StorePath]) -> Result<u64, Error>,
    limit: u64,
) -> Result<Partition, Error> {
    let upstream_said = ask_all(upstream, input)?;
    if mode == Mode::List && !upstream_said.held.is_empty() {
        let held = upstream_said
            .held
            .iter()
            .map(|path| path.0.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        return Err(Error::Said(format!(
            "the list names paths {} serves, so the build job made it wrongly: nothing pushed\n{held}",
            upstream.name()
        )));
    }
    let absent_upstream: Vec<StorePath> = upstream_said.absent.into_iter().cloned().collect();
    let cache_said = ask_all(cache, &absent_upstream)?;
    let mut served: BTreeSet<StorePath> = cache_said.held.into_iter().cloned().collect();
    if mode == Mode::Closure {
        served.extend(upstream_said.held.into_iter().cloned());
    }
    let absent: BTreeSet<&StorePath> = cache_said.absent.into_iter().collect();
    let unserved: Vec<StorePath> = input
        .iter()
        .filter(|path| absent.contains(path))
        .cloned()
        .collect();
    let bytes = if unserved.is_empty() {
        0
    } else {
        size(&unserved)?
    };
    println!(
        "the push adds {} paths, {} MB uncompressed",
        unserved.len(),
        bytes / 1_000_000
    );
    if bytes > limit {
        return Err(Error::Said(format!(
            "this publication would add {} MB to {}, over the {} MB one publication may add to \
             its 5 GB: nothing pushed",
            bytes / 1_000_000,
            cache.name(),
            limit / 1_000_000
        )));
    }
    Ok(Partition { served, unserved })
}

/// The NAR sizes of `paths` in bytes, summed, from `nix path-info --size`.
fn nix_size(paths: &[StorePath]) -> Result<u64, Error> {
    let mut total = 0;
    for chunk in paths.chunks(SIZES_AT_ONCE) {
        let mut nix = Command::new("nix");
        nix.args(["path-info", "--size"])
            .args(chunk.iter().map(|path| &path.0));
        for line in process::out(&mut nix)?.lines() {
            let bytes = line
                .split_whitespace()
                .nth(1)
                .and_then(|bytes| bytes.parse::<u64>().ok());
            total += bytes.ok_or_else(|| {
                Error::Malformed(format!("nix path-info --size answered \"{line}\""))
            })?;
        }
    }
    Ok(total)
}

fn env(name: &str) -> Result<String, Error> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| Error::Usage(format!("{name} is not set")))
}

fn lines(paths: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    paths.into_iter().fold(String::new(), |mut text, path| {
        text.push_str(path.as_ref());
        text.push('\n');
        text
    })
}

fn write(path: PathBuf, text: String) -> Result<(), Error> {
    std::fs::write(&path, text).map_err(|source| Error::Io { path, source })
}

/// Measures the paths listed in `input` and writes `served.txt` and `unserved.txt` in `dir`. The
/// environment names `UPSTREAM`, `CACHE` and `LIMIT`, the bytes one publication may add.
pub(crate) fn run(mode: Mode, input: &Path, dir: &Path) -> Result<u8, Error> {
    let (upstream, cache) = (Narinfo(env("UPSTREAM")?), Narinfo(env("CACHE")?));
    let limit = env("LIMIT")?
        .parse()
        .map_err(|_| Error::Usage("LIMIT is no number of bytes".into()))?;
    let text = std::fs::read_to_string(input).map_err(|source| Error::Io {
        path: input.to_owned(),
        source,
    })?;
    let paths = text
        .lines()
        .filter(|line| !line.is_empty())
        .map(StorePath::parse)
        .collect::<Result<Vec<_>, _>>()?;
    let split = partition(mode, &paths, &upstream, &cache, nix_size, limit)?;
    if mode == Mode::List {
        for path in &split.served {
            println!("skipped, pushed since the list was taken: {}", path.0);
        }
    }
    std::fs::create_dir_all(dir).map_err(|source| Error::Io {
        path: dir.to_owned(),
        source,
    })?;
    write(
        dir.join("served.txt"),
        lines(split.served.iter().map(|p| &p.0)),
    )?;
    write(
        dir.join("unserved.txt"),
        lines(split.unserved.iter().map(|p| &p.0)),
    )?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Fake, path};

    fn caches(held_upstream: &[&StorePath], held_here: &[&StorePath]) -> (Fake, Fake) {
        let mut upstream = Fake::named("upstream");
        let mut cache = Fake::named("cache");
        for (fake, held) in [(&mut upstream, held_upstream), (&mut cache, held_here)] {
            for path in held {
                fake.says.insert(format!("{path:?}"), "held".into());
            }
        }
        (upstream, cache)
    }

    /// The push job skips what another publication run pushed since the build job's measure, and
    /// the cache is asked only about what upstream does not hold.
    #[test]
    fn the_push_skips_what_another_run_pushed() {
        let (a, b, c) = (path(1, "a"), path(2, "b"), path(3, "c"));
        let (upstream, cache) = caches(&[], &[&b]);
        let input = [a.clone(), b.clone(), c.clone()];
        let split = partition(
            Mode::List,
            &input,
            &upstream,
            &cache,
            |paths| Ok(paths.len() as u64 * 100),
            1000,
        )
        .expect("a split");
        assert_eq!(split.served, BTreeSet::from([b]));
        assert_eq!(split.unserved, [a, c]);
    }

    /// A list that names a path upstream serves was made wrongly or forged: sending it would sign
    /// the build job's bytes for a path the box also trusts from upstream.
    #[test]
    fn a_list_naming_a_path_upstream_serves_is_refused() {
        let a = path(1, "a");
        let (upstream, cache) = caches(&[&a], &[]);
        let said = partition(
            Mode::List,
            &[a],
            &upstream,
            &cache,
            |paths| Ok(paths.len() as u64 * 100),
            1000,
        )
        .expect_err("refused");
        assert!(
            said.to_string().contains("built the list wrongly")
                || said.to_string().contains("made it wrongly"),
            "{said}"
        );
        assert!(
            cache.logged().is_empty(),
            "nothing was asked of the project's cache"
        );
    }

    /// The build job measures what either cache serves, asking the project's cache only about what
    /// upstream does not hold, and refuses a publication over its limit.
    #[test]
    fn the_build_serves_either_caches_paths_and_stops_at_the_limit() {
        let (a, b, c) = (path(1, "a"), path(2, "b"), path(3, "c"));
        let (upstream, cache) = caches(&[&a], &[&b]);
        let input = [a.clone(), b.clone(), c.clone()];
        let split = partition(
            Mode::Closure,
            &input,
            &upstream,
            &cache,
            |paths| Ok(paths.len() as u64 * 100),
            1000,
        )
        .expect("a split");
        assert_eq!(split.served, BTreeSet::from([a.clone(), b]));
        assert_eq!(split.unserved, [c]);
        assert!(
            !cache
                .logged()
                .iter()
                .any(|asked| asked.contains(&format!("{a:?}")))
        );
        let over = partition(
            Mode::Closure,
            &input,
            &upstream,
            &cache,
            |paths| Ok(paths.len() as u64 * 100),
            99,
        )
        .expect_err("over");
        assert!(over.to_string().contains("nothing pushed"), "{over}");
    }

    /// A cache that cannot be asked about a path fails the run by name and the project's cache is
    /// not asked: no list that may be wrong reaches the push.
    #[test]
    fn a_path_a_cache_cannot_answer_about_fails_the_run_by_name() {
        let a = path(1, "a");
        let mut upstream = Fake::named("upstream");
        upstream.says.insert(format!("{a:?}"), "unknown".into());
        let cache = Fake::named("cache");
        let said = partition(
            Mode::Closure,
            std::slice::from_ref(&a),
            &upstream,
            &cache,
            |paths| Ok(paths.len() as u64 * 100),
            1000,
        )
        .expect_err("fails");
        let said = said.to_string();
        assert!(
            said.contains("upstream could not be asked about 1 paths") && said.contains("(503)"),
            "{said}"
        );
        assert!(cache.logged().is_empty());
    }

    /// A question that fails is asked again, five tries in all with pauses of 1, 2, 4 and 8
    /// seconds, and an answer on any try is the path's answer.
    #[test]
    fn a_failed_question_is_asked_again_with_growing_pauses() {
        let far = Instant::now() + Duration::from_hours(1);
        let mut pauses = Vec::new();
        let mut replies = [Reply::Status(503), Reply::CurlExit(28), Reply::Status(404)].into_iter();
        let answer = asked_again(
            far,
            || replies.next().expect("asked again"),
            |p| pauses.push(p),
        );
        assert_eq!(answer, Answer::Absent);
        assert_eq!(pauses, [Duration::from_secs(1), Duration::from_secs(2)]);
        pauses.clear();
        let answer = asked_again(far, || Reply::CurlExit(28), |p| pauses.push(p));
        assert_eq!(answer, Answer::Unknown(Some(Reply::CurlExit(28))));
        assert_eq!(
            pauses.iter().map(Duration::as_secs).collect::<Vec<_>>(),
            [1, 2, 4, 8]
        );
    }
}
