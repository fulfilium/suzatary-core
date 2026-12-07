//! The asks store as a replica the tab pulls: the box's refusals of what the tab posted, and the asks
//! and answers.

use suzatary_stores::asks::AskEvent;

crate::object_rows::objects_store!(Asks = AskEvent, asked);
