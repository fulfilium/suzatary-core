use crate::common::*;

/// The page listens for the end of its day, one instant until the page hears it, and hearing it
/// moves the page to the next day: a page left open over midnight does not keep yesterday.
fn moves_at_midnight<P>(
    flags: P::Flags,
    day: &P::Slot,
    heard: impl Fn(Answer) -> P::Msg,
    same_day: P::Msg,
) where
    P: viewtree::Program<Sub = Sub>,
{
    let (mut rt, _) = Runtime::<P>::start(flags);
    let ends = |rt: &Runtime<P>| match rt.active().get(day) {
        Some(Sub::At { instant }) => *instant,
        other => panic!("the day ends at an instant: {other:?}"),
    };
    let first = ends(&rt);
    rt.send(same_day);
    assert_eq!(ends(&rt), first, "a step in the same day moves no boundary");
    rt.send(heard(Answer::Done {
        body: Text::printed(&first),
    }));
    assert_eq!(ends(&rt), first + 86_400_000, "the next midnight");
}

#[test]
fn a_page_that_names_a_day_moves_to_the_next_at_midnight() {
    let now = 1_788_000_000_000;
    moves_at_midnight::<inbox::Inbox>(
        inbox::Flags {
            context: context(true),
            open: String::new(),
            now,
        },
        &Slot::Asked(inbox::Ask::Day),
        |answer| {
            inbox::Msg::Host(Box::new(Input::Answered {
                ask: inbox::Ask::Day,
                answer,
            }))
        },
        inbox::Msg::Host(Box::new(Input::Context(context(false)))),
    );
    moves_at_midnight::<conversations::Conversations>(
        conversations::Flags {
            context: context(true),
            now,
        },
        &Slot::Asked(conversations::Ask::Day),
        |answer| {
            conversations::Msg::Host(Box::new(Input::Answered {
                ask: conversations::Ask::Day,
                answer,
            }))
        },
        conversations::Msg::Host(Box::new(Input::Context(context(false)))),
    );
    moves_at_midnight::<todo::Todo>(
        todo::Flags {
            context: context(true),
            chain: "life".to_owned(),
            id: "renewcard".to_owned(),
            now,
        },
        &Slot::Asked(todo::Ask::Day),
        |answer| {
            todo::Msg::Host(Box::new(Input::Answered {
                ask: todo::Ask::Day,
                answer,
            }))
        },
        todo::Msg::Host(Box::new(Input::Context(context(false)))),
    );
}
