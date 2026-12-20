//! The asks store's admission rule for what a tab posts: an ask, named by what it says, and
//! nothing else.
//!
//! The shared rule has proved the poster's actor and a signature of a key the history trusts for
//! it. A tab never answers or refuses: those are the box's own writes, which the door refuses for
//! good.

use prodrome_dag::dag::Dag;
use prodrome_data::change::Change;
use prodrome_data::event::Hash;
use suzatary_store::admission::{Admission, Inadmissible, Post};

use super::{AskEvent, Said};

const ANSWERS_ARE_THE_BOXS: &str = "a tab asks; the box alone answers and refuses";

#[derive(Debug, Clone, Copy)]
pub enum AskRule {}

impl Admission for AskRule {
    type Schema = AskEvent;
    type Beside = ();
    type Held<'e> = ();
    type World = ();

    fn held(_: &Dag<AskEvent>) {}

    fn refuses(change: &Change<AskEvent>, _: &Post<'_, '_, Self>) -> Option<Inadmissible> {
        use prodrome_data::schema::Schema as _;
        let event = change.event.as_ref();
        match event {
            AskEvent::Entry(entry) => match entry.said() {
                Said::Asked(ask) => (*event.key()
                    != AskEvent::name_of(ask, event.at(), event.actor()))
                .then(|| Inadmissible::finally("an ask is named by what it says")),
                Said::Answered(_) => Some(Inadmissible::finally(ANSWERS_ARE_THE_BOXS)),
            },
            AskEvent::Refusal(_) => Some(Inadmissible::finally(ANSWERS_ARE_THE_BOXS)),
        }
    }

    fn take((): &mut (), _: &Hash, _: &Change<AskEvent>) {}
}
