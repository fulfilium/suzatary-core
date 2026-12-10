//! The data tree a gate hands the live half: the instance file parsed once, at the edge.

use crate::Error;
use crate::gate_run::said;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// An instance file whose data root is a git repository holding at least one declared store. The
/// root is the file's `data` key under the file's directory, as the box reads it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DataTree {
    instance: PathBuf,
    root: PathBuf,
}

#[derive(Deserialize)]
struct Declared {
    data: Option<PathBuf>,
    #[serde(default)]
    chains: Vec<Chain>,
}

#[derive(Deserialize)]
struct Chain {
    events: PathBuf,
}

impl DataTree {
    /// The tree `instance` declares, or the refusal naming what is missing.
    pub fn parse(instance: &Path) -> Result<DataTree, Error> {
        let io = |path: &Path| {
            let path = path.to_owned();
            move |source| Error::Io { path, source }
        };
        let instance = instance.canonicalize().map_err(io(instance))?;
        let text = std::fs::read_to_string(&instance).map_err(io(&instance))?;
        let declared: Declared = toml::from_str(&text)
            .map_err(|e| Error::Malformed(format!("{}: {e}", instance.display())))?;
        let here = instance.parent().unwrap_or(Path::new("/"));
        let root = here.join(declared.data.unwrap_or_default());
        let stores: Vec<PathBuf> = declared
            .chains
            .iter()
            .map(|chain| root.join(&chain.events))
            .collect();
        let mut missing = Vec::new();
        if !root.join(".git").exists() {
            missing.push(format!("no git repository at {}", root.display()));
        }
        if !stores.iter().any(|store| store.is_dir()) {
            let named: Vec<_> = stores
                .iter()
                .map(|store| store.display().to_string())
                .collect();
            missing.push(format!("none of its stores exists ({})", named.join(", ")));
        }
        if missing.is_empty() {
            Ok(DataTree { instance, root })
        } else {
            Err(said(format!(
                "{} is not a data tree: {}. A gate's live half reads the owner's stores, so it \
                 would fail later and the failure would read as a finding of the change under \
                 test. Name the instance file of a data tree (SUZATARY_INSTANCE, or --instance).",
                instance.display(),
                missing.join("; ")
            )))
        }
    }

    /// The tree a gate in the checkout at `checkout` judges against: the file `asked` names, else
    /// `SUZATARY_INSTANCE`, else the checkout's `instance.toml` link; nothing when none is there.
    pub fn asked(checkout: &Path, asked: Option<&Path>) -> Result<Option<DataTree>, Error> {
        let link = checkout.join("instance.toml");
        let named = std::env::var_os("SUZATARY_INSTANCE").filter(|named| !named.is_empty());
        let instance = asked
            .map(Path::to_owned)
            .or_else(|| named.map(PathBuf::from))
            .or_else(|| link.symlink_metadata().is_ok().then_some(link));
        instance.as_deref().map(DataTree::parse).transpose()
    }

    /// The instance file, absolute.
    #[must_use]
    pub fn instance(&self) -> &Path {
        &self.instance
    }

    /// The data root the instance file declares, absolute.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }
}
