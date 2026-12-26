//! A store's skeleton on the wire: the frontier and heads every piece carries, and
//! `skeleton_wire!`, which declares a store's node and payload from its header.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use suzatary_store::replica::pulled::Piece;
pub use suzatary_store::wire::store::SinceRead;

/// The digest the box recorded its heads under, named back as `since`, and its object count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Frontier {
    /// 64 hex digits.
    pub digest: String,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "are", rename_all = "lowercase")]
pub enum Heads {
    /// The heads the asker's `since` names, so they are not sent again.
    Held,
    These {
        /// Sorted.
        heads: Vec<String>,
    },
}

/// A store's skeleton as its route answers it: `$node`, an object without its literal, and
/// `$payload`, one piece of the pull of such nodes. The store gives the `$header`, which says what
/// a fold of that store reads of an object; `$extra` are the fields only that store's pieces
/// carry. The TypeScript generator reads concrete types, so each store's pair is declared here
/// by one macro and not by a generic.
#[macro_export]
macro_rules! skeleton_wire {
    (
        $(#[$node_doc:meta])* $node:ident, $(#[$payload_doc:meta])* $payload:ident, $header:ty
        $(, $(#[$extra_meta:meta])* $extra:ident: $extra_ty:ty)* $(,)?
    ) => {
        $(#[$node_doc])*
        #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
        pub struct $node {
            pub hash: String,
            /// Its prodrome's genesis included, sorted.
            pub parents: Vec<String>,
            /// The bytes of its literal, so a tab can ask for content in answers of a bounded size.
            pub size: usize,
            pub header: $header,
        }

        impl From<$crate::node::Parts<$header>> for $node {
            fn from(parts: $crate::node::Parts<$header>) -> Self {
                Self {
                    hash: parts.hash,
                    parents: parts.parents,
                    size: parts.size,
                    header: parts.header,
                }
            }
        }

        $(#[$payload_doc])*
        #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
        pub struct $payload {
            pub heads: $crate::wire::Heads,
            /// Sorted.
            pub geneses: Vec<String>,
            #[ts(type = "number")]
            pub epoch: u64,
            /// Parents first.
            pub nodes: Vec<$node>,
            pub since: $crate::wire::SinceRead,
            /// To name as the next `since`.
            pub frontier: $crate::wire::Frontier,
            $($(#[$extra_meta])* pub $extra: $extra_ty,)*
            pub rest: usize,
            /// The bytes of the nodes lacked, by a piece's weight.
            pub size: usize,
            /// By the same weight, so `size` less this is what is left.
            pub weight: usize,
        }

        impl TryFrom<$payload> for $crate::wire::Piece<$payload> {
            type Error = $crate::replica::NotAnAnswer;

            fn try_from(answer: $payload) -> Result<Self, Self::Error> {
                Ok(Self {
                    epoch: answer.epoch,
                    since: answer.since,
                    rest: answer.rest as u64,
                    size: answer.size as u64,
                    weight: answer.weight as u64,
                    // The heads the asker names: no move of the box's to compare a refusal against.
                    heads: answer.heads.read(Default::default)?,
                    answer,
                })
            }
        }

        impl From<$payload> for $crate::replica::Answer<$header> {
            fn from(payload: $payload) -> Self {
                Self {
                    heads: payload.heads,
                    geneses: payload.geneses,
                    epoch: payload.epoch,
                    nodes: payload
                        .nodes
                        .into_iter()
                        .map(|node| $crate::node::Parts {
                            hash: node.hash,
                            parents: node.parents,
                            size: node.size,
                            header: node.header,
                        })
                        .collect(),
                    since: payload.since,
                    frontier: payload.frontier,
                }
            }
        }
    };
}
