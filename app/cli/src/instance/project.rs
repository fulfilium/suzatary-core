//! A store's release plan: the file `releases.toml` beside its objects, which names the genesis
//! that store holds. The plan store is the one mount with that file; a deployment knows the
//! project's releases only by finding it there.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use suzatary_base::chains::ChainName;
use suzatary_release::release::Plan;

/// The file beside a store that declares its releases.
pub(crate) const PLAN: &str = "releases.toml";

/// Where a deployment mounts each chain's store, in the instance file's order.
#[derive(Debug, Clone, Default)]
pub struct Mounts(pub Vec<(ChainName, PathBuf)>);

/// The mount whose store holds the release plan's genesis, and the plan.
#[derive(Debug, Clone)]
pub struct Project {
    pub chain: ChainName,
    pub store: PathBuf,
    pub plan: Plan,
}

/// The plan beside `store`, or `None` where it has none; one naming a genesis `store` does not
/// hold is refused, since a plan copied beside another store is not that store's.
pub fn beside(store: &Path) -> anyhow::Result<Option<Plan>> {
    let path = store.join(PLAN);
    let text = match std::fs::read_to_string(&path) {
        Err(absent) if absent.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        read => read.with_context(|| format!("reading {}", path.display()))?,
    };
    let declared = Plan::parse(&text).with_context(|| path.display().to_string())?;
    let genesis = store
        .join("objects")
        .join(format!("{}.py", declared.genesis().to_hex()));
    let held = std::fs::read_to_string(&genesis).is_ok_and(|object| object.starts_with("Genesis("));
    if !held {
        bail!(
            "{} names the genesis {}, which the store beside it does not hold",
            path.display(),
            declared.genesis().to_hex()
        );
    }
    Ok(Some(declared))
}

impl Mounts {
    /// The plan store, `None` where no mount holds a plan; two mounts holding one is refused.
    pub fn project(&self) -> anyhow::Result<Option<Project>> {
        let mut found: Option<Project> = None;
        for (chain, store) in &self.0 {
            let Some(plan) = beside(store)? else {
                continue;
            };
            if let Some(first) = &found {
                bail!(
                    "chains {} and {chain} both hold a release plan, and a deployment counts one \
                     project's releases",
                    first.chain
                );
            }
            found = Some(Project {
                chain: chain.clone(),
                store: store.clone(),
                plan,
            });
        }
        Ok(found)
    }
}
