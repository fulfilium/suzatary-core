//! One job as a file for paper.

use std::collections::BTreeSet;

use suzatary_base::capability::Rejected;

use crate::template::Job;

pub trait Print: Sync {
    fn print(&self, job: &Job) -> Result<Printed, Rejected>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printed {
    pub pdf: Vec<u8>,
    pub pages: usize,
    /// What no face holds, each a character with the marks written on it. The file shows an empty
    /// box for each.
    pub undrawn: BTreeSet<String>,
}
