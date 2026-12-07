//! The inbox as the tab's worker holds it: a store of objects at the inbox schema, its rows the
//! box's skeleton and its literals fetched by name (`inboxsync.ts`), beside the taps this tab
//! wrote. A reading is made of every object a fold reads, or it refuses with what it waits for.

use suzatary_inbox::secretary::inbox_event::InboxEvent;

crate::object_rows::objects_store!(Proposals = InboxEvent, inbox);
