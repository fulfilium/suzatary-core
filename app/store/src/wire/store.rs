use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A `since` the box does not hold is answered as a replica holding nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum SinceRead {
    Known,
    Unknown,
}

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

        impl From<$crate::wire::skeleton::Parts<$header>> for $node {
            fn from(parts: $crate::wire::skeleton::Parts<$header>) -> Self {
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
            pub heads: $crate::wire::store::Heads,
            /// Sorted.
            pub geneses: Vec<String>,
            #[ts(type = "number")]
            pub epoch: u64,
            /// Parents first.
            pub nodes: Vec<$node>,
            pub since: $crate::wire::store::SinceRead,
            /// To name as the next `since`.
            pub frontier: $crate::wire::store::Frontier,
            $($(#[$extra_meta])* pub $extra: $extra_ty,)*
            pub rest: usize,
            /// The bytes of the nodes lacked, by a piece's weight.
            pub size: usize,
            /// By the same weight, so `size` less this is what is left.
            pub weight: usize,
        }

        impl From<$payload> for $crate::replica::skeletal::Answer<$header> {
            fn from(payload: $payload) -> Self {
                Self {
                    heads: payload.heads,
                    geneses: payload.geneses,
                    epoch: payload.epoch,
                    nodes: payload
                        .nodes
                        .into_iter()
                        .map(|node| $crate::wire::skeleton::Parts {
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
