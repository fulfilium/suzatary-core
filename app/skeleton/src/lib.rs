//! A store pulled as a skeleton: its replica ([`replica`]), the literals held beside it
//! ([`prints`]), and the wire a store's nodes and pieces are declared in ([`wire`], [`node`]).

#![forbid(unsafe_code)]

pub mod node;
pub mod prints;
pub mod reading;
pub mod replica;
pub mod wire;
