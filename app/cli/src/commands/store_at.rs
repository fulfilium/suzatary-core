//! `--store <DIR>`, one flag on `decision`, `todo show`, `todos open` and `verify`.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use prodrome_data::policy::Untrusted;
use suzatary_base::chains::ChainName;
use suzatary_plan::wait::Kept;
use suzatary_signatures::chain_set::Read;
use suzatary_store::store::Reads as _;

use super::todos::Declared;
use crate::instance::{Instance, Mounts};

#[derive(Debug, Clone, clap::Args)]
pub struct StoreAt {
    /// The store at this directory, read with no instance file; absent is the instance's.
    #[arg(long = "store", global = true, value_name = "DIR")]
    store: Option<PathBuf>,
}

impl StoreAt {
    /// `by_path` of the named directory, else `mounted` of the instance file, opened only then.
    pub(crate) fn or_instance<T>(
        &self,
        path: &Path,
        by_path: impl FnOnce(&Path) -> anyhow::Result<T>,
        mounted: impl FnOnce(Instance) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        match &self.store {
            Some(dir) => by_path(dir),
            None => mounted(Instance::open(path)?),
        }
    }

    /// Every chain read once, and the name of the one read: the instance's `chain` (else its
    /// first) beside the others, a followed store's beside the chains, or the path's store
    /// alone, believing every writer.
    pub(crate) fn todos(
        &self,
        path: &Path,
        chain: Option<&str>,
    ) -> anyhow::Result<(Read, ChainName)> {
        self.or_instance(
            path,
            |dir| {
                if let Some(name) = chain {
                    bail!("--chain {name} names a chain of an instance file; --store reads none");
                }
                by_path(dir)
            },
            |instance| {
                if let Some(followed) = instance
                    .follows
                    .iter()
                    .find(|followed| Some(followed.name.as_str()) == chain)
                {
                    return Ok((super::plan_read(&instance), followed.name.clone()));
                }
                let name = instance.chain(chain)?.policy.name.clone();
                Ok((super::chains_read(&instance), name))
            },
        )
    }
}

impl StoreAt {
    /// Every store read once, followed stores beside the chains; or the path's store alone.
    pub(crate) fn every(&self, path: &Path) -> anyhow::Result<Every> {
        self.or_instance(
            path,
            |dir| {
                let (read, name) = by_path(dir)?;
                let declared = Declared::of(&Mounts(vec![(name.clone(), dir.to_owned())]));
                Ok(Every {
                    read,
                    stores: vec![(name, Kept::Followed)],
                    declared,
                })
            },
            |instance| {
                Ok(Every {
                    read: super::plan_read(&instance),
                    stores: super::todos::kept(&instance),
                    declared: Declared::of(&instance.mounts()),
                })
            },
        )
    }
}

/// Every store a deployment reads, the names they are read under, and the objectives declared
/// beside them.
pub(crate) struct Every {
    pub read: Read,
    pub stores: Vec<(ChainName, Kept)>,
    pub declared: Declared,
}

/// The store at `dir` read alone, believing every writer, and the name it is read under.
pub(crate) fn by_path(dir: &Path) -> anyhow::Result<(Read, ChainName)> {
    let name = ChainName::new("store")?;
    let objects = super::chain_at(dir.to_owned(), Untrusted::none())
        .objects()
        .context("reading the store")?;
    Ok((
        Read::of_objects([(name.clone(), Untrusted::none(), objects)]),
        name,
    ))
}
