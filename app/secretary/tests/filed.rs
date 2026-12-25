//! The filing door's laws, over the conversations and the inbox held in core's memory.

use suzatary_base::capability::Datetime;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::changes::Changeset;
use suzatary_inbox::secretary::episode::Episode;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_inbox::secretary::responded;
use suzatary_lines::secretary::transcript;
use suzatary_stores::stores::InMemory;
use suzatary_topics::secretary::filed::*;

fn at(minute: u32) -> Datetime {
    Datetime::new(2026, 10, 27, 9, minute, 0, 0).expect("an instant")
}

/// The ask that files every build card of this file.
fn asked() -> prodrome_data::event::Hash {
    prodrome_data::event::Hash::new("a".repeat(64)).expect("a name")
}

fn session<'a>(conversation: &'a ConversationId, proposer: Proposer, todo: &str) -> Filing<'a> {
    let serves: suzatary_base::reference::TodoRef = format!("todo:suzatary/{todo}")
        .parse()
        .expect("a todo reference");
    Filing {
        conversation,
        proposer,
        proposal: Proposal::Act(Act::CodingSession {
            task: suzatary_inbox::coding::Task::try_from(suzatary_topics::secretary::build::frame(
                &serves,
                &asked(),
            ))
            .expect("a task"),
        }),
        reasons: Reasons::new(
            "asked",
            vec![suzatary_base::reference::Reference::Todo(serves.clone())],
        )
        .expect("reasons"),
        serves: Some(serves),
        revises: None,
    }
}

/// `todo` asked for as a new todo (0), an update that names a price (1) or a reprice (2), at
/// `percent`, with a rationale that differs on every pass.
fn priced(
    shape: u8,
    todo: &str,
    percent: u32,
    pass: usize,
) -> suzatary_inbox::secretary::changes::Act {
    use suzatary_inbox::secretary::changes::Act as ChainAct;
    use suzatary_record::todo::{Patch, Price, TodoFields, TodoPatch};
    let price = Price::Recur(suzatary_record::todo::Cycle {
        days: 30,
        from_percent: percent,
        to_percent: 10,
    });
    let rationale = format!("read on pass {pass}");
    match shape {
        0 => ChainAct::Add(suzatary_inbox::secretary::addition::Addition {
            todo: todo.to_owned(),
            fields: TodoFields {
                body: "Answer the chat request".to_owned(),
                rationale,
                kind: "todo".to_owned(),
                category: String::new(),
                price: Some(price),
                detail: String::new(),
                waiting_on: String::new(),
            },
            from: suzatary_inbox::secretary::addition::Provenance::default(),
        }),
        1 => ChainAct::Update(suzatary_inbox::secretary::revision::Revision {
            todo: todo.to_owned(),
            fields: TodoPatch {
                detail_append: Patch::Set("The sender asked again.".to_owned()),
                rationale: Patch::Set(rationale),
                price: Patch::Set(price),
                ..TodoPatch::default()
            },
        }),
        _ => ChainAct::Reprice {
            todo: todo.to_owned(),
            level: percent,
            rationale,
        },
    }
}

fn resting_on(sources: &[&str]) -> Reasons {
    Reasons::new(
        "a message asks for it",
        sources
            .iter()
            .map(|day| format!("briefing:{day}").parse().expect("a reference"))
            .collect(),
    )
    .expect("reasons")
}

fn filed_triage(
    cards: &TriageCards<'_>,
    at: Datetime,
    act: suzatary_inbox::secretary::changes::Act,
    reasons: Reasons,
) -> Result<Carded, Refusal> {
    cards.file(
        at,
        Changeset::new("life", vec![act]).expect("one act"),
        reasons,
        None,
        suzatary_base::zone::Zone::UTC,
        &|_| Ok(()),
    )
}

proptest::proptest! {
    /// THE REFILE LOOP: the triage agent proposing the same request on every pass, its price
    /// and rationale read afresh each time, leaves exactly one standing card, the first, with
    /// the first pass's one act; no pass files, joins or withdraws.
    #[test]
    fn the_same_request_on_every_pass_is_one_standing_card(
        shape in 0u8..3,
        percents in proptest::collection::vec(1u32..100, 1..12),
    ) {
        let conversations = suzatary_stores::stores::conversations::InMemory::default();
        let inbox = InMemory::<InboxEvent>::default();
        let cards = TriageCards::new(conversations.conversations(), &inbox);
        let mut first = None;
        for (pass, percent) in percents.iter().enumerate() {
            let carded = filed_triage(
                &cards,
                at(u32::try_from(pass).expect("a minute")),
                priced(shape, "chatrequest", *percent, pass),
                resting_on(&["2026-11-03"]),
            )
            .expect("filed");
            let first = first.get_or_insert_with(|| carded.card.clone());
            proptest::prop_assert_eq!(&carded.card, &*first);
            proptest::prop_assert_eq!(carded.acts, 1);
            proptest::prop_assert_eq!(
                carded.how,
                if pass == 0 { Carding::New } else { Carding::Already }
            );
        }
        let standing = suzatary_secretary::secretary::verbs::standing(&inbox).expect("the inbox reads");
        proptest::prop_assert_eq!(standing.len(), 1, "{:?}", standing);
        proptest::prop_assert_eq!(inbox::fold(&inbox).expect("reads").objects().count(), 1);
    }
}

/// A request somebody answered is not asked again on the same sources at another price, and
/// is asked again, as a new card, on a source the answered card did not rest on.
#[test]
fn an_answered_request_comes_back_only_on_a_new_source() {
    let conversations = suzatary_stores::stores::conversations::InMemory::default();
    let inbox = InMemory::<InboxEvent>::default();
    let cards = TriageCards::new(conversations.conversations(), &inbox);
    let first = filed_triage(
        &cards,
        at(0),
        priced(2, "permit", 62, 0),
        resting_on(&["2026-11-02"]),
    )
    .expect("filed");
    let id = inbox::fold(&inbox)
        .expect("reads")
        .objects()
        .find(|object| object.asked.asked == first.card)
        .expect("the card")
        .id
        .clone();
    inbox::withdraw(
        &inbox,
        &id,
        &transcript::writer(),
        at(1),
        responded::Withdrawal::NoLongerNeeded {
            why: "a repricing with no new fact".to_owned(),
        },
    )
    .expect("withdrawn");
    let refused = filed_triage(
        &cards,
        at(2),
        priced(2, "permit", 61, 1),
        resting_on(&["2026-11-02"]),
    )
    .expect_err("the same request on the same source");
    assert!(
        refused.message().contains(&first.card.to_string()),
        "{}",
        refused.message()
    );
    let again = filed_triage(
        &cards,
        at(3),
        priced(2, "permit", 40, 2),
        resting_on(&["2026-11-02", "2026-11-03"]),
    )
    .expect("a new source is a new request");
    assert_eq!(again.how, Carding::New);
    assert_ne!(again.card, first.card);
}

/// What one filing on a subject did: the card it answers with, or `None` for a refusal.
fn filed_on(
    cards: &TriageCards<'_>,
    at: Datetime,
    subject: (&str, Option<u32>),
    pass: usize,
) -> Option<suzatary_base::reference::ProposalRef> {
    let day = format!("2026-11-{:02}", pass % 28 + 1);
    let (name, since) = subject;
    let filed = match since {
        None => cards.file_noise(at, name, "0".repeat(64), resting_on(&[&day])),
        Some(since) => {
            let since = chrono::NaiveDate::from_ymd_opt(2026, 10, since).expect("a day");
            let id = Episode::new(name, since).expect("a name").todo_id();
            filed_triage(cards, at, priced(0, &id, 50, pass), resting_on(&[&day]))
                .map(|carded| carded.card)
        }
    };
    filed.ok()
}

/// The owner's no, or the secretary's, to `card`.
fn answered(inbox: &InMemory<InboxEvent>, card: &suzatary_base::reference::ProposalRef) {
    let id = inbox::fold(inbox)
        .expect("reads")
        .objects()
        .find(|object| object.asked.asked == *card)
        .expect("the card")
        .id
        .clone();
    inbox::withdraw(
        inbox,
        &id,
        &transcript::writer(),
        at(1),
        responded::Withdrawal::NoLongerNeeded {
            why: "not wanted".to_owned(),
        },
    )
    .expect("withdrawn");
}

/// Each row: a first card about a subject, whether it was answered, and what a second filing
/// does. A subject is a sender, or a failing thing and the day in October its failure began.
/// The first card is asked on 27 October, the second filing comes on 29 October.
#[test]
fn a_subject_is_asked_about_once() {
    enum Then {
        Joins,
        Refused,
        Files,
    }
    let sender = ("news@example.test", None);
    let since = |day| ("nightly sync", Some(day));
    let rows = [
        (sender, false, sender, Then::Joins),
        (sender, true, sender, Then::Refused),
        (sender, true, ("shop@example.test", None), Then::Files),
        (since(20), false, since(20), Then::Joins),
        (since(20), false, since(27), Then::Joins),
        // Mended, and failing again while the first card waits.
        (since(20), false, since(28), Then::Files),
        (since(20), true, since(20), Then::Refused),
        // The same run, dated from a later message.
        (since(20), true, since(25), Then::Refused),
        // Mended, and failing again after the owner was asked.
        (since(20), true, since(28), Then::Files),
        (since(20), true, ("weekly report", Some(20)), Then::Files),
    ];
    let later = Datetime::new(2026, 10, 29, 9, 0, 0, 0).expect("an instant");
    for (row, (first, refused, second, then)) in rows.into_iter().enumerate() {
        let conversations = suzatary_stores::stores::conversations::InMemory::default();
        let inbox = InMemory::<InboxEvent>::default();
        let cards = TriageCards::new(conversations.conversations(), &inbox);
        let card = filed_on(&cards, at(0), first, 0).expect("the first files");
        if refused {
            answered(&inbox, &card);
        }
        let again = filed_on(&cards, later, second, 1);
        let holds = match then {
            Then::Joins => again.as_ref() == Some(&card),
            Then::Refused => again.is_none(),
            Then::Files => again.as_ref().is_some_and(|again| *again != card),
        };
        assert!(holds, "row {row}: {again:?}");
    }
}

/// A request whose card the secretary replaced with one about another todo waits there: asked
/// again, that card answers and takes no new act, also once a later write has revised it.
#[test]
fn a_replaced_request_is_not_joined_to_its_replacement() {
    let conversations = suzatary_stores::stores::conversations::InMemory::default();
    let inbox = InMemory::<InboxEvent>::default();
    let cards = TriageCards::new(conversations.conversations(), &inbox);
    let ask = |minute, shape, todo: &str, percent| {
        let act = priced(shape, todo, percent, 0);
        filed_triage(&cards, at(minute), act, resting_on(&["2026-11-02"])).expect("filed")
    };
    let first = ask(0, 0, "one", 50);
    let second = ask(1, 0, "two", 50);
    let id = inbox::fold(&inbox)
        .expect("reads")
        .objects()
        .find(|object| object.asked.asked == first.card)
        .expect("the card")
        .id
        .clone();
    let by = second.card.clone();
    inbox::withdraw(
        &inbox,
        &id,
        &transcript::writer(),
        at(2),
        responded::Withdrawal::Replaced { by },
    )
    .expect("withdrawn");

    let again = ask(3, 0, "one", 50);
    assert_eq!((again.card, again.how), (second.card, Carding::Already));
    assert_eq!(inbox::fold(&inbox).expect("reads").objects().count(), 2);

    let revision = ask(4, 2, "two", 40);
    assert_eq!(revision.how, Carding::Joined);
    let again = ask(5, 0, "one", 50);
    assert_eq!((again.card, again.how), (revision.card, Carding::Already));
    assert_eq!(inbox::fold(&inbox).expect("reads").objects().count(), 3);
}

proptest::proptest! {
    /// Filing on a subject any number of times, with answers between, never leaves two open
    /// cards about it, files the first time, and files nothing after an answer.
    #[test]
    fn filing_twice_on_a_subject_leaves_one_open_card(
        steps in proptest::collection::vec((0usize..4, proptest::bool::ANY), 1..14),
    ) {
        let subjects = [
            ("news@example.test", None),
            ("shop@example.test", None),
            ("nightly sync", Some(20)),
            ("weekly report", Some(20)),
        ];
        let conversations = suzatary_stores::stores::conversations::InMemory::default();
        let inbox = InMemory::<InboxEvent>::default();
        let cards = TriageCards::new(conversations.conversations(), &inbox);
        // Per subject: its one card, and whether it was answered.
        let mut model: [Option<(suzatary_base::reference::ProposalRef, bool)>; 4] =
            Default::default();
        for (pass, (subject, answer)) in steps.into_iter().enumerate() {
            let card = filed_on(&cards, at(2), subjects[subject], pass);
            match &model[subject] {
                None => {
                    let card = card.clone();
                    proptest::prop_assert!(card.is_some());
                    model[subject] = card.map(|card| (card, false));
                }
                Some((_, true)) => proptest::prop_assert_eq!(&card, &None),
                Some((open, false)) => proptest::prop_assert_eq!(card.as_ref(), Some(open)),
            }
            if answer && let Some((card, done @ false)) = &mut model[subject] {
                answered(&inbox, card);
                *done = true;
            }
            let fold = inbox::fold(&inbox).expect("reads");
            let open = fold.objects().filter(|object| object.reading.open()).count();
            let expected = model.iter().flatten().filter(|(_, done)| !done).count();
            proptest::prop_assert_eq!(open, expected);
        }
    }
}

/// The limit is the filing door's, under the inbox's hold: with one build in progress, a
/// build card and the secretary's session filed at the same instant cannot both pass.
#[test]
fn two_filings_at_once_take_one_free_slot() {
    let conversations = suzatary_stores::stores::conversations::InMemory::default();
    let inbox = InMemory::<InboxEvent>::default();
    let (build, default) = (
        ConversationId::new("build").expect("a slug"),
        ConversationId::new("default").expect("a slug"),
    );
    for conversation in [&build, &default] {
        opened(
            conversations.conversations(),
            conversation,
            "Builds",
            &Proposer::Box,
            at(0),
        )
        .expect("opened");
    }
    file(
        conversations.conversations(),
        &inbox,
        &[],
        at(1),
        session(&build, Proposer::Box, "first"),
    )
    .expect("the first build files");
    // The ask is found by its card, so a run that died after filing answers `Found`.
    let fold = inbox::fold(&inbox).expect("the inbox reads");
    let first = "todo:suzatary/first".parse().expect("a reference");
    let (found, other) = (
        asked(),
        prodrome_data::event::Hash::new("b".repeat(64)).expect("a name"),
    );
    assert!(suzatary_topics::secretary::build::filed_by(
        &fold, &first, &found
    ));
    assert!(!suzatary_topics::secretary::build::filed_by(
        &fold, &first, &other
    ));
    let barrier = std::sync::Barrier::new(2);
    let filed: Vec<Result<(Filed, ProposalId), Refusal>> = std::thread::scope(|scope| {
        let threads = [
            (&build, Proposer::Box, "second"),
            (&default, Proposer::Secretary, "third"),
        ]
        .map(|(conversation, proposer, todo)| {
            let (conversations, inbox, barrier) = (&conversations, &inbox, &barrier);
            scope.spawn(move || {
                barrier.wait();
                file(
                    conversations.conversations(),
                    inbox,
                    &[],
                    at(2),
                    session(conversation, proposer, todo),
                )
            })
        });
        threads
            .into_iter()
            .map(|thread| thread.join().expect("the thread ran"))
            .collect()
    });
    assert_eq!(
        filed.iter().filter(|filed| filed.is_ok()).count(),
        1,
        "{filed:?}"
    );
    let refused = filed
        .iter()
        .find_map(|filed| filed.as_ref().err())
        .expect("one refused");
    assert!(
        refused.message().contains("2 todos are in progress"),
        "{}",
        refused.message()
    );
}
