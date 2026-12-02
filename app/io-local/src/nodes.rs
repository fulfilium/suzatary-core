//! Box-local: the node each trusted key last asked from (`seen/`), and each refused node with
//! every key revoked on it (`refused/`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use prodrome_data::sign::PublicKey;
use suzatary_base::capability::NodeId;
use suzatary_store::store::StoreError;

use suzatary_os::present::Present as _;

pub type Refused = BTreeMap<NodeId, BTreeSet<PublicKey>>;

#[derive(Debug, Clone)]
pub struct Nodes {
    seen: PathBuf,
    refused: PathBuf,
}

fn failed(path: &Path, why: impl std::fmt::Display) -> StoreError {
    StoreError::unreadable("node store", format!("{}: {why}", path.display()))
}

fn read(path: &Path) -> Result<Option<String>, StoreError> {
    std::fs::read_to_string(path)
        .present()
        .map_err(|e| failed(path, e))
}

fn write(path: &Path, text: &str) -> Result<(), StoreError> {
    suzatary_os::durable::replace(path, text.as_bytes(), suzatary_os::durable::Mode::Private)
        .map_err(|e| failed(path, e))
}

fn listed(dir: &Path) -> Result<Vec<PathBuf>, StoreError> {
    let entries = std::fs::read_dir(dir)
        .present()
        .map_err(|e| failed(dir, e))?;
    entries
        .into_iter()
        .flatten()
        .map(|entry| entry.map(|entry| entry.path()).map_err(|e| failed(dir, e)))
        .collect()
}

fn key_of(path: &Path, text: &str) -> Result<PublicKey, StoreError> {
    PublicKey::new(text.trim()).map_err(|e| failed(path, e))
}

impl Nodes {
    #[must_use]
    pub fn open(dir: &Path) -> Self {
        Self {
            seen: dir.join("seen"),
            refused: dir.join("refused"),
        }
    }

    /// `key` proved a write from `node`.
    pub fn saw(&self, key: &PublicKey, node: &NodeId) -> Result<(), StoreError> {
        if self.seen(key)?.as_ref() == Some(node) {
            return Ok(());
        }
        write(&self.seen.join(key.as_str()), node.as_str())
    }

    /// The node `key` last asked from.
    pub fn seen(&self, key: &PublicKey) -> Result<Option<NodeId>, StoreError> {
        let path = self.seen.join(key.as_str());
        read(&path)?
            .map(|text| NodeId::new(text.trim()).map_err(|e| failed(&path, e)))
            .transpose()
    }

    /// The other keys that last asked from `node`.
    pub fn beside(&self, node: &NodeId, key: &PublicKey) -> Result<Vec<PublicKey>, StoreError> {
        let mut beside = Vec::new();
        for path in listed(&self.seen)? {
            let other = key_of(
                &path,
                &path.file_name().unwrap_or_default().to_string_lossy(),
            )?;
            if other != *key && self.seen(&other)?.as_ref() == Some(node) {
                beside.push(other);
            }
        }
        Ok(beside)
    }

    /// When the refused nodes last changed.
    #[must_use]
    pub fn changed(&self) -> Option<std::time::SystemTime> {
        std::fs::metadata(&self.refused)
            .and_then(|meta| meta.modified())
            .ok()
    }

    /// Every node refused.
    pub fn refused(&self) -> Result<Refused, StoreError> {
        let mut refused = Refused::new();
        for path in listed(&self.refused)? {
            let text = read(&path)?.unwrap_or_default();
            let mut lines = text.lines();
            let node =
                NodeId::new(lines.next().unwrap_or_default()).map_err(|e| failed(&path, e))?;
            let keys = lines
                .map(|line| key_of(&path, line))
                .collect::<Result<_, _>>()?;
            refused.insert(node, keys);
        }
        Ok(refused)
    }

    /// Refuse `node`, `key` among its revoked keys.
    pub fn refuse(&self, node: &NodeId, key: &PublicKey) -> Result<(), StoreError> {
        let mut keys = self.refused()?.remove(node).unwrap_or_default();
        keys.insert(key.clone());
        let lines: Vec<&str> = std::iter::once(node.as_str())
            .chain(keys.iter().map(PublicKey::as_str))
            .collect();
        write(
            &self.refused.join(hex::encode(node.as_str())),
            &lines.join("\n"),
        )
    }

    /// Admit `node` again; whether it was refused.
    pub fn admit(&self, node: &NodeId) -> Result<bool, StoreError> {
        let path = self.refused.join(hex::encode(node.as_str()));
        suzatary_os::durable::remove(&path).map_err(|e| failed(&path, e))
    }
}
