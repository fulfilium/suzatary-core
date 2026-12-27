//! A keeper's refusal for good of a request a replica posted, keyed by the request's name.
//! Two refusals of one request are both read.

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::fmt::Debug;

use prodrome_data::event::{Actor, Envelope, Hash};
use prodrome_data::fold::sole::{One, Only, Whole};
use prodrome_data::literal::codec::{Constructor, Fields, Literal};
use prodrome_data::literal::{Datetime, ProdromeError, Value};
use prodrome_data::schema::Schema as _;
use prodrome_data::schema::headed::{Body, Constructors, Event, Stored};

/// What an answer that is no receipt means for the post it answers, by the answer's HTTP status
/// (`None`: no HTTP answer at all, or a 200 whose receipt does not read).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreceipted {
    /// No answer, or a 5xx: the post goes with the next sync, unsaid.
    Unanswered,
    /// 426: a newer box, so the tab reloads.
    Outdated,
    /// Who posts or how often (401, 403, 429), or a box of another build (its 409, an older box's
    /// 404 or 400). No verdict on the post, so its writes stay unsent.
    Later,
    /// 413 or 422: a function of the post alone, since the box answers a body over the cap 413
    /// and every other fault of a post 422. Posting again gets the same answer, so its writes are
    /// refused for good.
    Refused,
}

impl Unreceipted {
    #[must_use]
    pub fn of(status: Option<u16>) -> Self {
        match status {
            None => Unreceipted::Unanswered,
            Some(status) if status >= 500 => Unreceipted::Unanswered,
            Some(426) => Unreceipted::Outdated,
            Some(413 | 422) => Unreceipted::Refused,
            Some(_) => Unreceipted::Later,
        }
    }
}

/// The request `key` refused for good.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused<S> {
    pub store: S,
    pub grounds: Grounds,
    /// The keeper's sentence, shown verbatim.
    pub reason: String,
}

/// Each grounds is a constructor of its own, since a shipped constructor's fields are frozen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grounds {
    /// `Refused(…)`.
    Final,
    /// Sealed under older rules, so a newer writer seals it again: `Outdated(…)`.
    Outdated,
}

impl Grounds {
    #[must_use]
    pub fn kind(self) -> crate::replica::writes::Refusal {
        match self {
            Grounds::Final => crate::replica::writes::Refusal::Final,
            Grounds::Outdated => crate::replica::writes::Refusal::Outdated,
        }
    }
}

/// A refusal event: `Refused(request, at, actor, store, reason)`.
pub type RefusalEvent<S> = Event<Refused<S>>;

pub type RefusalVocabulary<S> = Constructors<Refused<S>>;

const REFUSED: Constructor = ("Refused", &["request", "at", "actor", "store", "reason"]);
const OUTDATED: Constructor = ("Outdated", &["request", "at", "actor", "store", "reason"]);

#[must_use]
pub fn refused<S>(
    request: Hash,
    at: Datetime,
    actor: Actor,
    (store, grounds): (S, Grounds),
    reason: String,
) -> RefusalEvent<S>
where
    S: Literal + Clone + PartialEq + Debug + Send + Sync + 'static,
{
    Event::of(
        request,
        at,
        actor,
        Refused {
            store,
            grounds,
            reason,
        },
    )
}

impl<S> Stored for Refused<S>
where
    S: Literal + Clone + PartialEq + Debug + Send + Sync + 'static,
{
    const NAME: &'static str = "Refused";

    const EVENTS: &'static [Constructor] = &[REFUSED, OUTDATED];

    fn fields(&self) -> (Constructor, Vec<Value>) {
        let constructor = match self.grounds {
            Grounds::Final => REFUSED,
            Grounds::Outdated => OUTDATED,
        };
        (
            constructor,
            vec![self.store.to_value(), self.reason.to_value()],
        )
    }

    fn parse(fields: &mut Fields) -> Result<(<Self as Body>::Key, Self), ProdromeError> {
        let grounds = match fields.name() {
            "Refused" => Grounds::Final,
            "Outdated" => Grounds::Outdated,
            other => return Err(prodrome_data::literal::codec::no_arm(Self::NAME, other)),
        };
        Ok((
            fields.get("request")?,
            Refused {
                store: fields.get("store")?,
                grounds,
                reason: fields.get("reason")?,
            },
        ))
    }
}

impl<S> Body for Refused<S>
where
    S: Literal + Clone + PartialEq + Debug + Send + Sync + 'static,
{
    type Key = Hash;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<RefusalEvent<S>>>;
    type Refusal = Infallible;

    fn writes(&self) -> impl Iterator<Item = Only> {
        std::iter::once(Only)
    }
}

/// Every request of `store` that `objects` refuse; two refusals of one join in name order, on
/// the first's grounds.
pub fn refusals<'a, S>(
    objects: impl IntoIterator<Item = (&'a Hash, &'a Envelope<RefusalEvent<S>>)>,
    store: &S,
) -> BTreeMap<Hash, (Grounds, String)>
where
    S: Literal + Clone + PartialEq + Debug + Send + Sync + 'static,
{
    let mut named: BTreeMap<&Hash, &RefusalEvent<S>> = BTreeMap::new();
    for (name, envelope) in objects {
        if let Some(event) = envelope.event()
            && event.body().store == *store
        {
            named.insert(name, event);
        }
    }
    let mut said: BTreeMap<Hash, (Grounds, String)> = BTreeMap::new();
    for event in named.into_values() {
        let body = event.body();
        said.entry(*event.key())
            .and_modify(|(_, reason)| {
                reason.push_str("; ");
                reason.push_str(&body.reason);
            })
            .or_insert_with(|| (body.grounds, body.reason.clone()));
    }
    said
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::{Envelope, canonical, parse_event};

    use super::*;

    /// Every answer reads as exactly one meaning, and only 413 and 422 refuse a post's writes.
    #[test]
    fn every_status_reads_as_one_meaning() {
        assert_eq!(Unreceipted::of(None), Unreceipted::Unanswered);
        for status in 0..600u16 {
            let expected = match status {
                500.. => Unreceipted::Unanswered,
                426 => Unreceipted::Outdated,
                413 | 422 => Unreceipted::Refused,
                _ => Unreceipted::Later,
            };
            assert_eq!(Unreceipted::of(Some(status)), expected, "{status}");
        }
    }

    /// Each grounds prints under its own constructor and reads back to itself.
    #[test]
    fn each_grounds_reads_back_under_its_own_constructor() {
        let request = Hash::new("a".repeat(64)).expect("a name");
        let at = Datetime::new(2026, 11, 17, 9, 0, 0, 0).expect("an instant");
        let actor = Actor::new("box").expect("an actor");
        for (grounds, constructor) in [
            (Grounds::Final, "Refused("),
            (Grounds::Outdated, "Outdated("),
        ] {
            let event = refused(
                request,
                at,
                actor.clone(),
                ("lines".to_owned(), grounds),
                "older rules".to_owned(),
            );
            let print = canonical(&event);
            assert!(print.starts_with(constructor), "{print}");
            let back: RefusalEvent<String> =
                parse_event(&RefusalVocabulary::<String>::default(), &print).expect("parses");
            assert_eq!(back, event);
            let genesis = Hash::new("b".repeat(64)).expect("a name");
            let change =
                prodrome_data::change::mk_change(genesis, Vec::new(), back).expect("a change");
            let objects = [(request, Envelope::Change(change))];
            let said = refusals(objects.iter().map(|(n, o)| (n, o)), &"lines".to_owned());
            assert_eq!(
                said.get(&request),
                Some(&(grounds, "older rules".to_owned()))
            );
        }
    }
}
