//! The names every Suzatary crate shares: ids, references, chains, zones, refusals and ports.

#![forbid(unsafe_code)]

pub mod answer;
#[cfg(feature = "arbitrary")]
pub mod arbitrary;
pub mod backoff;
pub mod call_log;
pub mod capability;
pub mod chains;
pub mod conversation_id;
pub mod day;
pub mod drive_path;
pub mod effect_name;
pub mod escape;
pub mod finite;
pub mod form;
pub mod interned;
mod literals;
// The file is hashed into every kept render's name (`rendering.rs`), so its link to the
// renderer, a crate above this one, stays as written.
#[allow(rustdoc::broken_intra_doc_links)]
pub mod narrowing;
pub mod offsets;
pub mod opaque;
#[cfg(any(test, feature = "nothing"))]
pub mod own;
pub mod page_build;
pub mod persona;
pub mod reference;
pub mod refusal;
pub mod repo_ids;
pub mod rule_version;
pub mod sender;
pub mod spelling;
pub mod spoken;
pub mod stamp;
pub mod table;
pub mod term_json;
pub mod thirty;
pub mod topic_target;
pub mod tripwire;
pub mod wire {
    //! The web's payloads that every crate names.
    pub mod base;
}
pub mod wording;
pub mod words;
pub mod writer;
pub mod zone;
