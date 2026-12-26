//! The machine that only climbs: proposals, the box's acts, taps and their phases.

#![forbid(unsafe_code)]

pub mod coding;
pub mod content_id;
pub mod priced;
pub mod situations;
pub mod secretary {
    pub mod act_vocabulary;
    pub mod acts;
    pub mod addition;
    pub mod against;
    pub mod calendar_insert;
    pub mod card;
    pub mod card_key;
    pub mod changes;
    pub mod correction;
    pub mod decide;
    pub mod diff;
    pub mod episode;
    pub mod executor;
    pub mod fix;
    pub mod inbox;
    pub mod inbox_event;
    #[cfg(feature = "wasm")]
    mod inbox_json;
    pub mod inbox_reading;
    pub mod inbox_registers;
    pub mod inbox_replica;
    pub mod inbox_rule;
    pub mod need;
    pub mod own_round;
    pub mod phase;
    pub mod proposal;
    pub mod proposer;
    pub mod request;
    pub mod responded;
    pub mod revision;
    pub mod saying;
    pub mod sealed_value;
    pub mod sending;
    pub mod sign_in;
    pub mod slot_consent;
    pub mod stamp;
    pub mod tap_answer;
    pub mod tap_held;
    pub mod tapped;
}
pub mod verb {
    mod arguments;
    mod caught;

    pub use arguments::parse;
    pub use caught::Caught;
}
pub mod wire {
    pub mod inbox;
    pub mod skeleton;
}

// A proposal and every response to one, drawn for the schema's laws: test support.
#[cfg(any(test, feature = "nothing"))]
#[path = "../tests/support/drawn.rs"]
pub mod drawn;
