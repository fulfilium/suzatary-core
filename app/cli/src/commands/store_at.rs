//! `--store <DIR>`, one flag on `decision`, `todo show`, `todos open` and `verify`.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use prodrome_data::policy::Untrusted;
use suzatary_base::chains::ChainName;
use suzatary_base::zone::Zone;
use suzatary_plan::wait::Kept;
use suzatary_signatures::chain_set::Read;
use suzatary_store::store::Reads as _;

use crate::instance::Instance;

#[derive(Debug, Clone, clap::Args)]
pub struct StoreAt {
    /// The store at this directory, read with no instance file; absent is the instance's.
    #[arg(long = "store", global = true, value_name = "DIR")]
    store: Option<PathBuf>,
}

impl StoreAt {
    /// Refuses `--store`, for a verb that works on the whole instance.
    pub(crate) fn unnamed(&self) -> anyhow::Result<()> {
        match &self.store {
            Some(dir) => bail!(
                "--store {} names one store, and this verb takes every chain of the instance file",
                dir.display()
            ),
            None => Ok(()),
        }
    }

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
                let name = Self::mounted_chain(&instance, chain)?;
                let read = if instance
                    .follows
                    .iter()
                    .any(|followed| followed.name == name)
                {
                    super::plan_read(&instance)
                } else {
                    super::chains_read(&instance)
                };
                Ok((read, name))
            },
        )
    }

    /// The name of the chain `chain` picks in `instance` (else its first), or of the followed
    /// store it names.
    pub(crate) fn mounted_chain(
        instance: &Instance,
        chain: Option<&str>,
    ) -> anyhow::Result<ChainName> {
        match instance
            .follows
            .iter()
            .find(|followed| Some(followed.name.as_str()) == chain)
        {
            Some(followed) => Ok(followed.name.clone()),
            None => Ok(instance.chain(chain)?.policy.name.clone()),
        }
    }
}

impl StoreAt {
    /// Every store read once, followed stores beside the chains; or the path's store alone.
    pub(crate) fn every(&self, path: &Path) -> anyhow::Result<Every> {
        self.or_instance(
            path,
            |dir| {
                let (read, name) = by_path(dir)?;
                Ok(Every {
                    read,
                    stores: vec![(name, Kept::Followed)],
                    zone: Zone::UTC,
                })
            },
            |instance| {
                Ok(Every {
                    read: super::plan_read(&instance),
                    stores: super::todos::kept(&instance),
                    zone: instance.persona.zone,
                })
            },
        )
    }
}

/// Every store a deployment reads, and the names they are read under.
pub(crate) struct Every {
    pub read: Read,
    pub stores: Vec<(ChainName, Kept)>,
    /// Whose days a reading prints: the owner's, or UTC for a store read by its path.
    pub zone: Zone,
}

/// The store at `dir` read alone, believing every writer, and the name it is read under.
pub(crate) fn by_path(dir: &Path) -> anyhow::Result<(Read, ChainName)> {
    let name = ChainName::new("store")?;
    let objects = super::unlisted(dir)
        .objects()
        .context("reading the store")?;
    Ok((
        Read::of_objects([(name.clone(), Untrusted::none(), objects)]),
        name,
    ))
}
