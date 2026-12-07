use prodrome_json::{At, Claimed, FromJson, FromMembers, Refused, Unknown, View as Members};
use ts_rs::TS;

/// A page's flags: the host's context, and where the page was opened, which flattens beside it.
#[derive(Debug, Clone)]
pub struct Opened<C, A> {
    pub context: C,
    pub at: A,
}

impl<C: FromJson, A: FromMembers> FromJson for Opened<C, A> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let object = at.object()?;
        let mut slots = [None];
        object.slots(
            &["context"],
            &mut slots,
            Unknown::Pass,
            Members::Whole(Claimed::Empty),
        )?;
        let [context] = slots;
        Ok(Opened {
            context: object.get(context, "context")?,
            at: A::read_in(
                object,
                Members::Flattened(Claimed::Also(&["context"], &Claimed::Empty)),
            )?,
        })
    }
}

/// The flags of a page opened at no address.
#[derive(Debug, Clone, FromJson, TS)]
pub struct Nothing {}
