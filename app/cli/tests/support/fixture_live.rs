//! `suzatary-dev fixture-live`: a copy of a deployment's data tree that the browser suite's server
//! reads, so a scene draws the owner's real readings while nothing it does reaches the data tree.

use std::path::{Path, PathBuf};

use anyhow::Context as _;

use super::fixture::HOST;
use crate::instance::File;

/// The login the copy's whois fixture answers with: a viewer that acts as nobody.
pub const LIVE_LOGIN: &str = "e2e-live@example.invalid";

/// The login the copy world's journey device browses as: the deployment's owner, over the copy.
pub const COPY_LOGIN: &str = "e2e-copy@example.invalid";

#[derive(Debug, clap::Args)]
pub struct Args {
    #[arg(long)]
    from: PathBuf,
    #[arg(long)]
    root: PathBuf,
    #[arg(long)]
    port: u16,
    #[arg(long)]
    repo: PathBuf,
}

/// Copy the data root and write the copy's instance file; print what the suite needs.
///
/// # Errors
/// The instance unreadable, the root not empty, or a copy or a write failing.
pub fn run(args: &Args) -> anyhow::Result<()> {
    let file = File::read(&args.from)?;
    let here = args.from.parent().unwrap_or_else(|| Path::new("."));
    let data = here.join(&file.data);
    if args.root.exists() && std::fs::read_dir(&args.root)?.next().is_some() {
        anyhow::bail!("{} is not empty", args.root.display());
    }
    // The deployment's certificate, where it lies in the data tree, is not copied: the copy names none.
    let certificate = data.join(&file.web.serving.tls_dir);
    copy_tree(&data, &args.root, &certificate)
        .with_context(|| format!("copying {} to {}", data.display(), args.root.display()))?;
    let text = std::fs::read_to_string(&args.from)
        .with_context(|| format!("reading {}", args.from.display()))?;
    let instance = args.root.join("instance.toml");
    // The copied file may be a link into the data tree, and a write through it would reach it.
    if instance.symlink_metadata().is_ok() {
        std::fs::remove_file(&instance)?;
    }
    let place = Place {
        root: &args.root,
        port: args.port,
        repo: &args.repo,
    };
    std::fs::write(&instance, retarget(&text, &place, &Who::Viewer)?)
        .with_context(|| format!("writing {}", instance.display()))?;
    println!(
        "{}",
        serde_json::json!({
            "base": format!("http://{HOST}:{}", args.port),
            "root": args.root.display().to_string(),
            "instance": instance.display().to_string(),
            "login": LIVE_LOGIN,
        })
    );
    Ok(())
}

/// Where a copy lives and is served.
pub(super) struct Place<'a> {
    pub(super) root: &'a Path,
    pub(super) port: u16,
    pub(super) repo: &'a Path,
}

/// The one login of a copy, and what it may do.
pub(super) enum Who {
    /// A viewer that acts as nobody.
    Viewer,
    /// The deployment's owner: the actor its first `act_as` login has.
    Owner,
}

/// The instance file's text, every byte kept but the data root, the address, the certificate
/// directory, the logins (one login, `who`) and the signatures' root, which is the fixture's: a
/// copy's server signs with the fixture's keys, so the deployment's own stay out of it.
pub(super) fn retarget(text: &str, place: &Place<'_>, who: &Who) -> anyhow::Result<String> {
    let mut doc: toml_edit::DocumentMut = text.parse().context("parsing the instance file")?;
    let repo = std::path::absolute(place.repo)?;
    doc["repo"] = toml_edit::value(repo.display().to_string());
    doc["data"] = toml_edit::value(".");
    let login = match who {
        Who::Viewer => LIVE_LOGIN,
        Who::Owner => COPY_LOGIN,
    };
    let web = doc["web"]
        .as_table_mut()
        .context("the instance file has no [web] table")?;
    web["viewers"] = toml_edit::value(toml_edit::Array::from_iter([login]));
    web["app_url"] = toml_edit::value(format!("http://{HOST}:{}", place.port));
    let owner = web["act_as"]
        .as_table()
        .and_then(|logins| logins.iter().find_map(|(_, actor)| actor.as_str()))
        .map(str::to_owned);
    web["act_as"] = toml_edit::table();
    if matches!(who, Who::Owner) {
        let owner = owner.context("the instance file's [web.act_as] names no actor")?;
        web["act_as"][login] = toml_edit::value(owner);
        // A writer keeps how models, sources and phones answer beside the heartbeat, which a
        // deployment may name outside its data tree: a writing copy keeps its own.
        let beside = std::path::absolute(place.root)?.join(".copy-box");
        std::fs::create_dir_all(&beside)?;
        doc["mail"]["heartbeat"] =
            toml_edit::value(beside.join("triage-heartbeat").display().to_string());
    }
    doc["signatures"]["root"] = toml_edit::value(super::fixture::fixture_root().as_str());
    let serving = doc["web"]["serving"]
        .as_table_mut()
        .context("the instance file has no [web.serving] table")?;
    serving["host"] = toml_edit::value(HOST);
    serving["port"] = toml_edit::value(i64::from(place.port));
    // A loopback viewer serves plain http, and `serve` refuses its whois fixture beside a
    // certificate: so the copy's certificate directory is one that holds none.
    serving["tls_dir"] = toml_edit::value(no_certificate(place.root)?.display().to_string());
    Ok(doc.to_string())
}

/// The copy's certificate directory: a path under it that nothing holds, absolute, since the
/// deployment's own may be absolute or a directory of the data tree the copy holds.
fn no_certificate(root: &Path) -> anyhow::Result<PathBuf> {
    let dir = std::path::absolute(root)?.join(".no-certificate");
    anyhow::ensure!(!dir.exists(), "{} exists in the copy", dir.display());
    Ok(dir)
}

/// `from`'s tree copied under `to`, its symbolic links as links, without the repository's `.git`,
/// without the directory `except`, and without any store's record of heads: the copy takes no
/// store's lock, so a record copied beside objects copied at another instant could name another
/// history, and a store with no record derives its heads.
pub(super) fn copy_tree(from: &Path, to: &Path, except: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(&source)?, &target)?;
        } else if kind.is_dir() {
            if entry.file_name() != ".git" && source != except {
                copy_tree(&source, &target, except)?;
            }
        } else if entry.file_name() != ".heads" {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}
