//! `train adopt-signatures`: device signatures adopted on this box (SPEC law 42), one checked
//! step at a time. The owner runs it on the fetcher after deploying a revision that signs; every
//! verb runs from the deployed binary. Each step is checked and idempotent, so a stopped run is
//! run again. The writers are stopped for the adoption and started again however it ends.

use crate::{Error, process};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Everything that writes a chain, as nix/services.nix names the units.
pub const WRITERS: [&str; 3] = [
    "suzatary-web.service",
    "suzatary-triage.timer",
    "suzatary-mail-idle.service",
];
/// The pass the timer starts, which a stopped timer lets finish.
const TRIAGE_PASS: &str = "suzatary-triage.service";
const PASS_WAITS: u32 = 120;
const KEYS_RESOLVE: &str = "the box's and the agent's keys resolve";

/// The box as the adoption touches it: the deployed binary, systemd and the data repository.
pub(crate) trait Fetcher {
    /// The deployed binary's verb; its status and what it said, stdout and stderr.
    fn app(&mut self, args: &[&str]) -> Result<Said, Error>;
    fn units(&mut self, verb: &str, units: &[&str]) -> Result<(), Error>;
    fn active(&mut self, unit: &str) -> Result<bool, Error>;
    /// The instance file committed in the data repository.
    fn commit_instance(&mut self, message: &str) -> Result<(), Error>;
    /// Five seconds, between two looks at a pass that has not ended.
    fn pause(&mut self);
}

/// What a verb said and whether it succeeded.
pub(crate) struct Said {
    pub(crate) ok: bool,
    /// Stdout.
    pub(crate) text: String,
    /// Stderr.
    pub(crate) errors: String,
}

impl Said {
    /// Passed on to the terminal as the verb said it.
    fn show(&self) {
        print!("{}", self.text);
        eprint!("{}", self.errors);
    }
}

fn say(text: &str) {
    eprintln!("adopt-signatures: {text}");
}

fn step(text: &str) {
    println!("==> {text}");
}

fn said(text: impl Into<String>) -> Error {
    Error::Said(format!("adopt-signatures: {}", text.into()))
}

/// The first 64 hex digits of `text`: the key a `device init` names.
fn root_of(text: &str) -> Option<&str> {
    text.split(|c: char| !c.is_ascii_hexdigit())
        .find(|word| word.len() == 64)
}

/// The root the instance declares, if it declares one.
fn declared(host: &mut impl Fetcher) -> Result<Option<String>, Error> {
    let said = host.app(&["instance", "get", "signatures.root"])?;
    let root = said.text.trim();
    Ok((said.ok && !root.is_empty()).then(|| root.to_owned()))
}

/// The adoption. A writer that is not running when it ends is named with the command that starts
/// it; the adoption's own failure comes first.
pub(crate) fn adopt(host: &mut impl Fetcher, bin: &Path, instance: &Path) -> Result<(), Error> {
    step("the deployed binary signs");
    let help = host.app(&["device", "--help"])?;
    if !help.text.contains("sign-unsigned") {
        return Err(said(format!(
            "{} predates device signatures: deploy this branch's rev first",
            bin.display()
        )));
    }
    step("the box's and the agent's keys, minted into secretspec or kept");
    let minted = host.app(&["device", "init"])?;
    minted.show();
    let root = root_of(&minted.text)
        .ok_or_else(|| said("device init named no root"))?
        .to_owned();
    let was = declared(host)?;
    if let Some(was) = was.as_ref().filter(|was| *was != &root) {
        return Err(said(format!(
            "the instance declares the root {was} and SUZATARY_BOX_KEY is {root}: one is not this box's"
        )));
    }
    let ran = stopped(host, |host| {
        declare_and_sign(host, bin, instance, &root, was.as_deref())
    });
    let down = started(host)?;
    ran?;
    if let Some(first) = down.first() {
        return Err(said(format!("{first} did not start")));
    }
    step("the deployment signs");
    let doctor = host.app(&["doctor"])?;
    if !doctor.text.contains(KEYS_RESOLVE) && !doctor.errors.contains(KEYS_RESOLVE) {
        return Err(said(format!(
            "doctor does not say both keys resolve:\n{}",
            doctor.text
        )));
    }
    host.app(&["device", "list"])?.show();
    let verified = host.app(&["verify"])?;
    verified.show();
    if !verified.ok {
        return Err(said(
            "verify refuses what adoption left (above): the push path would too",
        ));
    }
    step("done");
    println!("Enrol the first phone: Settings → This device → Ask to trust this device, then");
    println!(
        "  {} --instance {} device trust <the key the page shows>",
        bin.display(),
        instance.display()
    );
    println!("Every later device: ask, then tap its card in the Inbox on a phone already trusted.");
    Ok(())
}

/// `run` with every writer stopped. The writers are started again by [`started`], whether `run`
/// ended or not, which the caller owes.
fn stopped<F: Fetcher, T>(
    host: &mut F,
    run: impl FnOnce(&mut F) -> Result<T, Error>,
) -> Result<T, Error> {
    step("stop every writer");
    host.units("stop", &WRITERS)?;
    for _ in 0..PASS_WAITS {
        if !host.active(TRIAGE_PASS)? {
            break;
        }
        host.pause();
    }
    for unit in WRITERS.into_iter().chain([TRIAGE_PASS]) {
        if host.active(unit)? {
            return Err(said(format!("{unit} is still running")));
        }
    }
    run(host)
}

/// The writers started, the ones not running named on stderr with the command that starts them.
fn started(host: &mut impl Fetcher) -> Result<Vec<&'static str>, Error> {
    step("start the writers");
    let _ = host.units("start", &WRITERS);
    let mut down = Vec::new();
    for unit in WRITERS {
        if !host.active(unit)? {
            down.push(unit);
        }
    }
    if !down.is_empty() {
        say("these writers are still stopped; start them with:");
        for unit in &down {
            eprintln!("  systemctl --user start {unit}");
        }
    }
    Ok(down)
}

fn declare_and_sign(
    host: &mut impl Fetcher,
    bin: &Path,
    instance: &Path,
    root: &str,
    was: Option<&str>,
) -> Result<(), Error> {
    step(&format!("declare the root in {}", instance.display()));
    if was.is_none() {
        host.app(&["instance", "set", "signatures.root", root])?;
        host.commit_instance("instance: declare the signing root")?;
    }
    if declared(host)?.as_deref() != Some(root) {
        return Err(said(format!(
            "the instance does not declare the root {root}"
        )));
    }
    step("adopt every chain: the keys registered, the epoch taken, pending batches signed");
    host.app(&["device", "init"])?.show();
    let signed = host.app(&["device", "sign-unsigned"])?;
    signed.show();
    if !signed.ok {
        return Err(said(format!(
            "a write since the epoch is unsigned (listed above): check it, then run\n  {} --instance {} device sign-unsigned --yes\nand this again",
            bin.display(),
            instance.display()
        )));
    }
    Ok(())
}

/// The deployed binary, systemd's user manager and the data repository on this box.
struct Here {
    bin: PathBuf,
    instance: PathBuf,
    repo: PathBuf,
    /// The signal that arrived, if one has: it stops the adoption at its next verb, and the
    /// writers are started again.
    signal: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl Fetcher for Here {
    fn app(&mut self, args: &[&str]) -> Result<Said, Error> {
        let mut cmd = Command::new(&self.bin);
        cmd.arg("--instance").arg(&self.instance).args(args);
        cmd.env("SUZATARY_REPO", &self.repo);
        let out = process::output(&mut cmd)?;
        if let Ok(signal) = i32::try_from(self.signal.load(std::sync::atomic::Ordering::Relaxed))
            && signal != 0
        {
            return Err(Error::Stopped(signal));
        }
        Ok(Said {
            ok: out.status.success(),
            text: String::from_utf8_lossy(&out.stdout).into_owned(),
            errors: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }

    fn units(&mut self, verb: &str, units: &[&str]) -> Result<(), Error> {
        let mut cmd = Command::new("systemctl");
        cmd.args(["--user", verb]).args(units);
        if process::succeeds(&mut cmd, std::process::Stdio::inherit())? {
            Ok(())
        } else {
            Err(said(format!(
                "systemctl --user {verb} {} failed (above)",
                units.join(" ")
            )))
        }
    }

    fn active(&mut self, unit: &str) -> Result<bool, Error> {
        process::succeeds(
            Command::new("systemctl").args(["--user", "is-active", "--quiet", unit]),
            std::process::Stdio::null(),
        )
    }

    fn commit_instance(&mut self, message: &str) -> Result<(), Error> {
        let data = self.instance.parent().unwrap_or(Path::new("."));
        let name = self.instance.file_name().unwrap_or_default();
        let git = |args: &[&std::ffi::OsStr]| {
            process::out(Command::new("git").arg("-C").arg(data).args(args)).map(|_| ())
        };
        let name = std::ffi::OsStr::new(name);
        let dash = std::ffi::OsStr::new("--");
        git(&[std::ffi::OsStr::new("add"), dash, name])?;
        git(&[
            std::ffi::OsStr::new("commit"),
            std::ffi::OsStr::new("--quiet"),
            std::ffi::OsStr::new("-m"),
            std::ffi::OsStr::new(message),
            dash,
            name,
        ])
    }

    fn pause(&mut self) {
        std::thread::sleep(std::time::Duration::from_secs(5));
    }
}

fn env(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name).filter(|value| !value.is_empty())
}

/// Adopts signatures on this box: the deployed tree and binary under `SUZATARY_ROOTS` and the
/// instance the units read, `SUZATARY_INSTANCE`.
pub fn run() -> Result<u8, Error> {
    // `systemctl --user` with no runtime directory answers empty rather than failing, so every
    // check would pass while asking nothing.
    if env("XDG_RUNTIME_DIR").is_none() {
        return Err(said(
            "XDG_RUNTIME_DIR is unset, so systemctl --user reaches no manager: run this from the owner's login session",
        ));
    }
    let roots = env("SUZATARY_ROOTS").map(PathBuf::from).or_else(|| {
        let state = env("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(env("HOME")?).join(".local/state")))?;
        Some(state.join("suzatary/roots"))
    });
    let roots = roots.ok_or_else(|| said("neither SUZATARY_ROOTS nor HOME is set"))?;
    let instance = env("SUZATARY_INSTANCE").ok_or_else(|| {
        Error::Usage("SUZATARY_INSTANCE names the instance file the units read".into())
    })?;
    let instance = std::fs::canonicalize(&instance).map_err(|source| Error::Io {
        path: instance.into(),
        source,
    })?;
    // The deployed tree, whose secretspec.toml declares the keys, never a checkout that may lag it.
    let repo = std::fs::canonicalize(roots.join("app")).map_err(|_| {
        said(format!(
            "no deployed tree at {}/app: deploy first (scripts/deploy.sh <rev>)",
            roots.display()
        ))
    })?;
    let bin = roots.join("lock-bin/bin/suzatary");
    if !bin.is_file() {
        return Err(said(format!(
            "no deployed binary at {}: deploy first (scripts/deploy.sh <rev>)",
            bin.display()
        )));
    }
    let signal = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    for number in [
        signal_hook::consts::SIGHUP,
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGTERM,
    ] {
        signal_hook::flag::register_usize(
            number,
            signal.clone(),
            usize::try_from(number).unwrap_or(1),
        )
        .map_err(|e| said(format!("a signal could not be caught: {e}")))?;
    }
    let mut here = Here {
        bin: bin.clone(),
        instance: instance.clone(),
        repo,
        signal,
    };
    adopt(&mut here, &bin, &instance)?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Fake;

    fn adopted(host: &mut Fake) -> Result<(), Error> {
        host.says
            .insert("device --help".into(), "sign-unsigned".into());
        host.says.insert("doctor".into(), KEYS_RESOLVE.into());
        adopt(
            host,
            Path::new("bin/suzatary"),
            Path::new("data/instance.toml"),
        )
    }

    /// The writers are stopped before the root is declared and the writes signed, started after,
    /// and what adoption left is verified after they run.
    #[test]
    fn the_root_is_declared_between_stopping_and_starting_the_writers() {
        let mut host = Fake::fetcher();
        adopted(&mut host).expect("adopted");
        let log = host.logged().join("\n");
        let at = |what: &str| log.find(what).unwrap_or_else(|| panic!("{what} in {log}"));
        assert!(at("systemctl stop") < at("commit instance: declare the signing root"));
        assert!(at("commit instance") < at("app device sign-unsigned"));
        assert!(at("app device sign-unsigned") < at("systemctl start"));
        assert!(at("systemctl start") < at("app verify"));
        assert_eq!(host.running, WRITERS.map(str::to_owned).into());
    }

    /// A writer that does not start again is named, whether the run reached its end or failed
    /// after the writers stopped; the others are started again.
    #[test]
    fn a_writer_that_did_not_start_again_is_named() {
        for (unsigned, wont) in [
            (false, "suzatary-triage.timer"),
            (true, "suzatary-mail-idle.service"),
        ] {
            let mut host = Fake::fetcher();
            host.wont_start.insert(wont.to_owned());
            if unsigned {
                host.fails.insert("device sign-unsigned".into());
            }
            let said = adopted(&mut host).expect_err("refused").to_string();
            assert_eq!(unsigned, said.contains("unsigned"), "{said}");
            assert_eq!(
                !unsigned,
                said.contains(&format!("{wont} did not start")),
                "{said}"
            );
            assert!(!host.running.contains(wont));
            assert!(
                WRITERS
                    .into_iter()
                    .filter(|unit| *unit != wont)
                    .all(|unit| host.running.contains(unit))
            );
        }
    }

    /// The adoption stops every writer the module runs, the IMAP watcher among them.
    #[test]
    fn it_stops_the_writers_the_module_runs() {
        let services = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../nix/services.nix"
        ))
        .expect("the module reads");
        for unit in WRITERS {
            let name = unit.split('.').next().expect("a unit name");
            assert!(
                services.contains(&format!("name = \"{name}\"")),
                "{name} is no unit of nix/services.nix"
            );
        }
    }
}
