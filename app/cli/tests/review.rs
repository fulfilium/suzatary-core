//! The secretary reviewing the triage agent's cards end to end, with only the model scripted.

use crate::common;
use suzatary_inbox::secretary::addition::{Addition, Provenance};

use common::{FakeModel, Fakes};
use prodrome_data::event::Actor;
use suzatary_base::capability::Clock as _;
use suzatary_base::reference::ProposalRef;
use suzatary_cards::notify::Push;
use suzatary_conversations::secretary::model;
use suzatary_conversations::secretary::store::{Outcome, Settle};
use suzatary_inbox::secretary::changes::{Act, Changeset};
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_inbox::secretary::revision::Revision;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_lines::secretary::conversations;
use suzatary_record::todo::{Patch, TodoPatch};
use suzatary_secretary::secretary::Bound;
use suzatary_secretary::secretary::daily::Run;
use suzatary_secretary::secretary::review::{Noticed, Pass, Reviewed, pass, reviews};
use suzatary_store::store::{Prodrome as _, Reads as _};
use suzatary_topics::secretary::filed::{self, Carded, Carding, TriageCards};

/// A scripted model is under no limit, so the review always starts.
fn review(
    caps: &suzatary_secretary::secretary::Secretary<'_>,
    deployment: &suzatary_connect::deployment::Deployment,
    settables: &suzatary_connect::settings::Settables,
    chains: &[Bound<'_>],
    system: &str,
) -> Result<Reviewed, suzatary_base::refusal::Refusal> {
    match pass(caps, deployment, settables, chains, system)? {
        Pass::Cards(noticed) => noticed.run.map(|run| match run {
            Run::Done(reviewed) => reviewed,
            Run::Paused(limited) => panic!("a scripted model is never limited: {limited}"),
        }),
        Pass::Nothing => panic!("every review here has a card standing"),
    }
}

fn three_cards(caps: &Fakes) -> [ProposalRef; 3] {
    let lines = suzatary_stores::stores::conversations::InMemory::default();
    cards_in(lines.conversations(), caps)
}

fn cards_in(lines: conversations::Conversations<'_>, caps: &Fakes) -> [ProposalRef; 3] {
    let cards = TriageCards::new(lines, &caps.inbox);
    let file = |act: Act| {
        cards
            .file(
                caps.clock.now(),
                Changeset::new("life", vec![act]).expect("one act"),
                Reasons::new(
                    "a message asks for it",
                    vec!["briefing:2026-09-02".parse().expect("a reference")],
                )
                .expect("reasons"),
                None,
                suzatary_base::zone::Zone::UTC,
                &|_| Ok(()),
            )
            .expect("filed")
            .card
    };
    [
        file(an_add("parkingpermit")),
        file(an_add("permitagain")),
        file(Act::Complete {
            todo: "file-permit".to_owned(),
            note: "it looked done".to_owned(),
        }),
    ]
}

fn an_add(id: &str) -> Act {
    Act::Add(Addition {
        todo: id.to_owned(),
        fields: suzatary_record::todo::TodoFields {
            body: "Renew the parking permit".to_owned(),
            rationale: "an errand with a recoverable cost".to_owned(),
            kind: "todo".to_owned(),
            category: "home".to_owned(),
            price: None,
            detail: String::new(),
            waiting_on: String::new(),
        },
        from: Provenance::default(),
    })
}

/// What the secretary said it was doing, quoted back by the held line.
const SAID: &str = "I withdrew the duplicate and left the rest for your tap.";

fn script(duplicate: &ProposalRef) -> FakeModel {
    let replies = format!(
        r#"{{"say": "Withdrawing the duplicate.", "calls": [
             {{"verb": "triage_withdraw", "args": {{
                "card": "{duplicate}",
                "why": "A duplicate of the permit card before it."}}}}
           ]}}"#,
    );
    FakeModel::saying_owned([replies, format!(r#"{{"say": "{SAID}"}}"#)])
}

fn open(caps: &Fakes, card: &ProposalRef) -> bool {
    inbox::fold(&caps.inbox)
        .expect("the inbox reads")
        .objects()
        .find(|object| object.asked.asked == *card)
        .is_some_and(|object| object.reading.performs())
}

/// THE TRUST BOUNDARY: no card the review reads reaches the chain; only the owner's tap does.
#[test]
fn a_review_withdraws_a_card_holds_the_rest_and_performs_none() {
    let caps = Fakes::new("review-round");
    let before = caps.chain.objects().expect("the chain reads").len();
    let [ordinary, duplicate, completion] = three_cards(&caps);
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let caps = caps.model(script(&duplicate));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];

    let done = review(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the review runs");

    assert_eq!(
        caps.chain.objects().expect("the chain reads").len(),
        before,
        "a review appends nothing to the chain"
    );
    assert!(
        !open(&caps, &duplicate),
        "the withdrawn card no longer waits"
    );
    assert!(open(&caps, &ordinary) && open(&caps, &completion));

    let withdrawn = done.with(Outcome::Settled(Settle::Rejected));
    let held = done.with(Outcome::Held);
    assert!(done.with(Outcome::Settled(Settle::Accepted)).is_empty());
    assert_eq!(withdrawn.len(), 1, "{:?}", done.decided);
    assert_eq!(held.len(), 2, "{:?}", done.decided);
    assert_eq!(done.standing, 2, "two cards are left for the owner");
    assert_eq!(withdrawn[0].batch, duplicate.to_string());
    assert!(held.iter().any(|line| line.batch == completion.to_string()));
    assert_eq!(held[0].chain, "life");
    // With no hold verb, the hold's reason is what the secretary said.
    assert_eq!(held[0].why.get().map(String::as_str), Some(SAID));
}

/// THE TRUST BOUNDARY: a corrected card is again the agent's, about the same todo and with the same
/// sources, and it waits for the tap, which works.
#[test]
fn a_review_corrects_one_card_and_leaves_another() {
    let caps = Fakes::new("review-corrects");
    let before = caps.chain.objects().expect("the chain reads").len();
    let [wrong, right, completion] = cards_in(caps.conversations.conversations(), &caps);
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let caps = caps.model(FakeModel::saying_owned([
        format!(
            r#"{{"say": "The permit card names the wrong permit.", "calls": [
                 {{"verb": "triage_correct", "args": {{
                    "card": "{wrong}",
                    "why": "The message is about the garden permit.",
                    "changes": [{{"change": 1, "body": "Renew the garden permit"}}],
                    "reason": "the garden permit ends this month"}}}}
               ]}}"#
        ),
        r#"{"say": "I corrected which permit it is."}"#.to_owned(),
    ]));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    let done = review(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the review runs");

    assert_eq!(
        caps.chain.objects().expect("the chain reads").len(),
        before,
        "a correction appends nothing to the chain"
    );
    assert!(!open(&caps, &wrong) && open(&caps, &right) && open(&caps, &completion));
    assert_eq!(done.standing, 3);
    let whys: Vec<_> = done
        .decided
        .iter()
        .map(|review| review.why.get().expect("words").as_str())
        .collect();
    assert_eq!(
        whys,
        [
            "The message is about the garden permit.",
            "I corrected which permit it is.",
            "I corrected which permit it is."
        ],
        "the correction keeps its own reason in the review"
    );
    let fold = inbox::fold(&caps.inbox).expect("the inbox reads");
    let of = |card: &ProposalRef| {
        fold.objects()
            .find(|object| object.asked.asked == *card)
            .expect("the card")
    };
    let corrected = fold
        .objects()
        .find(|object| {
            object.reading.performs() && ![&right, &completion].contains(&&object.asked.asked)
        })
        .expect("the corrected card waits");
    assert_eq!(corrected.asked.proposer, Proposer::Triage);
    assert_eq!(
        corrected.asked.reasons.sources(),
        of(&wrong).asked.reasons.sources()
    );
    assert_eq!(
        corrected.asked.reasons.why(),
        "the garden permit ends this month"
    );
    let Proposal::Changes(changeset) = &corrected.asked.proposal else {
        panic!("a card of changes: {:?}", corrected.asked.proposal);
    };
    let Act::Add(mut meant) = an_add("parkingpermit") else {
        unreachable!("an add")
    };
    meant.fields.body = "Renew the garden permit".to_owned();
    assert_eq!(changeset.acts(), [Act::Add(meant)]);
    suzatary_secretary::secretary::gate::apply(
        &caps.secretary(),
        &policy,
        deployment.zone,
        changeset,
        suzatary_secretary::secretary::WRITES_AS,
    )
    .expect("the tap on the corrected card works");
}

/// THE TRUST BOUNDARY: what a correction cannot do, whatever a card's words ask of the model. Each
/// row is a call's card and its fields, and words of its refusal.
#[test]
fn a_correction_reaches_only_what_a_waiting_triage_card_states() {
    let caps = Fakes::new("review-correct-refused");
    let [waiting, tapped, twice] = cards_in(caps.conversations.conversations(), &caps);
    tap(&caps, &tapped);
    let own = a_secretary_card(&caps);
    let body = r#""changes": [{"change": 1, "body": "Renew it"}]"#;
    // A card is named by what it asks for, so the same acts for another reason are the case to see.
    let reason = r#""reason": "the office says it is done""#;
    let again = ProposalRef {
        index: twice.index + 1,
        ..twice.clone()
    };
    let rows = [
        (&tapped, body, "nobody has answered"),
        (&own, body, "is no card of the triage agent's"),
        (
            &waiting,
            r#""changes": [{"change": 1, "todo": "elsewhere"}]"#,
            "unknown field",
        ),
        (
            &waiting,
            r#""changes": [{"change": 2, "body": "Pay it"}]"#,
            "has no change 2",
        ),
        (
            &waiting,
            r#""changes": [{"change": 1, "note": "Done."}]"#,
            "states no note",
        ),
        (
            &waiting,
            r##""changes": [{"change": 1, "body": "#html.elem(\"a\")"}]"##,
            "html",
        ),
        (&waiting, r#""drop": [1]"#, "stays on the card"),
        (&waiting, r#""drop": []"#, "corrects nothing"),
        (
            &again,
            r#""reason": "said again""#,
            "is a correction already",
        ),
    ];
    let refused: Vec<_> = rows
        .iter()
        .map(|(card, fields, _)| (*card, *fields))
        .collect();
    let replies = [
        correcting(&[(&twice, reason)]),
        correcting(&refused),
        r#"{"say": "Done."}"#.to_owned(),
    ];
    let policy = common::chain();
    let caps = caps.model(FakeModel::saying_owned(replies));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    let done = review(
        &caps.secretary(),
        &common::ada_deployment(),
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the review runs");
    let answers: Vec<_> = done
        .stored
        .turns
        .iter()
        .filter_map(|said| match &said.turn {
            model::Turn::Tool {
                verb,
                answer,
                outcome,
                ..
            } if verb.as_str() == "triage_correct" => Some((answer, outcome)),
            _ => None,
        })
        .collect();
    assert_eq!(answers.len(), rows.len() + 1, "{answers:?}");
    for ((_, fields, says), (answer, outcome)) in rows.iter().zip(&answers[1..]) {
        assert_eq!(
            **outcome,
            suzatary_conversations::secretary::outcome::Outcome::Refused,
            "{fields}"
        );
        assert!(answer.contains(says), "{fields}: {answer}");
    }
    assert!(open(&caps, &waiting) && open(&caps, &own) && open(&caps, &again));
    let cards = inbox::fold(&caps.inbox).expect("the inbox reads");
    assert_eq!(cards.objects().count(), 5, "one correction was filed");
}

/// THE TRUST BOUNDARY: a change goes only where it changes nothing, also when what stays is a card
/// that stood before.
#[test]
fn a_change_that_changes_nothing_goes_from_a_joined_card() {
    let caps = Fakes::new("review-correct-idle");
    let [_, _, completion] = cards_in(caps.conversations.conversations(), &caps);
    let patch = TodoPatch {
        clear_waiting_on: true,
        ..TodoPatch::default()
    };
    let joined = an_update(&caps, patch, "briefing:2026-09-03").card;
    assert!(!open(&caps, &completion) && open(&caps, &joined));
    let policy = common::chain();
    let caps = caps.model(FakeModel::saying_owned([
        correcting(&[(&joined, r#""drop": [1]"#)]),
        correcting(&[(&joined, r#""drop": [2]"#)]),
        r#"{"say": "Done."}"#.to_owned(),
    ]));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    review(
        &caps.secretary(),
        &common::ada_deployment(),
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the review runs");
    let fold = inbox::fold(&caps.inbox).expect("the inbox reads");
    let standing: Vec<_> = fold
        .objects()
        .filter(|object| object.reading.performs())
        .filter_map(filed::triage_card)
        .map(Changeset::acts)
        .filter(|acts| acts[0].todo() == "file-permit")
        .collect();
    assert!(
        matches!(standing[..], [[Act::Complete { .. }]]),
        "{standing:?}"
    );
}

/// THE TRUST BOUNDARY: what a correction put right stays right for the mail it was read from, and a
/// later mail that says the old thing again is on the card, last.
#[test]
fn a_corrected_act_comes_back_only_on_a_new_source() {
    let caps = Fakes::new("review-correct-again");
    let (first, later) = ("briefing:2026-09-02", "briefing:2026-09-04");
    let fourth = || TodoPatch {
        body: Patch::Set("File the permit by the 4th".to_owned()),
        ..TodoPatch::default()
    };
    let wrong = an_update(&caps, fourth(), first).card;
    let policy = common::chain();
    let caps = caps.model(FakeModel::saying_owned([
        correcting(&[(
            &wrong,
            r#""changes": [{"change": 1, "body": "File the permit by the 14th"}]"#,
        )]),
        r#"{"say": "I corrected the date."}"#.to_owned(),
    ]));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    review(
        &caps.secretary(),
        &common::ada_deployment(),
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the review runs");

    let same = an_update(&caps, fourth(), first);
    assert!(matches!(same.how, Carding::Already), "nothing is filed");
    assert!(!open(&caps, &wrong) && open(&caps, &same.card));

    let moved = an_update(&caps, fourth(), later);
    assert!(!open(&caps, &same.card) && open(&caps, &moved.card));
    let fold = inbox::fold(&caps.inbox).expect("the inbox reads");
    let card = filed::reviewed(&fold, &moved.card).expect("it waits");
    let changeset = filed::triage_card(card).expect("the agent's");
    let bodies: Vec<_> = changeset
        .acts()
        .iter()
        .map(|act| match act {
            Act::Update(Revision {
                fields:
                    TodoPatch {
                        body: Patch::Set(body),
                        ..
                    },
                ..
            }) => body.as_str(),
            other => panic!("an update of the body: {other:?}"),
        })
        .collect();
    assert_eq!(
        bodies,
        ["File the permit by the 14th", "File the permit by the 4th"]
    );
    assert_eq!(
        card.asked.reasons.sources(),
        [first, later].map(|source| source.parse().expect("a reference"))
    );
}

/// The triage agent asks to change `file-permit`, on this one source.
fn an_update(caps: &Fakes, fields: TodoPatch, source: &str) -> Carded {
    let act = Act::Update(Revision {
        todo: "file-permit".to_owned(),
        fields,
    });
    TriageCards::new(caps.conversations.conversations(), &caps.inbox)
        .file(
            caps.clock.now(),
            Changeset::new("life", vec![act]).expect("one act"),
            Reasons::new(
                "the mail says so",
                vec![source.parse().expect("a reference")],
            )
            .expect("reasons"),
            None,
            suzatary_base::zone::Zone::UTC,
            &|_| Ok(()),
        )
        .expect("filed")
}

/// A reply that corrects each card in turn, with these fields.
fn correcting(calls: &[(&ProposalRef, &str)]) -> String {
    let calls: Vec<_> = calls
        .iter()
        .map(|(card, fields)| {
            format!(
                r#"{{"verb": "triage_correct", "args": {{"card": "{card}", "why": "wrong", {fields}}}}}"#
            )
        })
        .collect();
    format!(
        r#"{{"say": "Correcting.", "calls": [{}]}}"#,
        calls.join(", ")
    )
}

/// The owner taps the card, and nothing has performed it yet.
fn tap(caps: &Fakes, card: &ProposalRef) {
    let fold = inbox::fold(&caps.inbox).expect("the inbox reads");
    let object = fold
        .objects()
        .find(|object| object.asked.asked == *card)
        .expect("the card");
    caps.inbox
        .append(InboxEvent {
            proposal: object.id.clone(),
            at: caps.clock.now(),
            actor: Actor::new("ada").expect("an actor"),
            said: Said::Tapped(TapAnswer::Perform {
                note: String::new(),
                always: false,
            }),
        })
        .expect("tapped");
}

fn a_secretary_card(caps: &Fakes) -> ProposalRef {
    let lines = caps.conversations.conversations();
    let conversation = suzatary_base::conversation_id::DEFAULT.clone();
    conversations::read_or_open_default(
        lines,
        caps.secretary().model,
        &conversation,
        caps.clock.now(),
    )
    .expect("the conversation opens");
    let (filed, _) = filed::file(
        lines,
        &caps.inbox,
        &[],
        caps.clock.now(),
        filed::Filing {
            conversation: &conversation,
            proposer: Proposer::Secretary,
            proposal: Proposal::Changes(
                Changeset::new("life", vec![an_add("ownpermit")]).expect("one act"),
            ),
            reasons: Reasons::new(
                "asked for",
                vec!["briefing:2026-09-02".parse().expect("a reference")],
            )
            .expect("reasons"),
            serves: None,
            revises: None,
        },
    )
    .expect("filed");
    ProposalRef {
        conversation,
        index: filed.index(),
    }
}

/// Law: each withdrawal comes back as a restore card whose tap applies its changes, none older than
/// a day, and the withdrawn card itself never stands again.
#[test]
fn the_brief_offers_the_day_s_withdrawals_back_once() {
    use suzatary_inbox::secretary::acts::Act as BoxAct;
    let caps = Fakes::new("review-undo");
    let [_, duplicate, _] = three_cards(&caps);
    let policy = common::chain();
    let caps = caps.model(script(&duplicate));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    review(
        &caps.secretary(),
        &common::ada_deployment(),
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the review runs");
    let secretary = caps.secretary();
    let brief = suzatary_base::conversation_id::DEFAULT.clone();
    conversations::read_or_open_default(
        secretary.conversations,
        secretary.model,
        &brief,
        caps.clock.now(),
    )
    .expect("the brief's conversation opens");
    let offer = |at| offered(&secretary, &chains, at);
    let later = prodrome_data::instant::datetime_of(
        prodrome_data::instant::instant_of(caps.clock.now()) + chrono::Duration::days(2),
    )
    .expect("an instant");
    assert_eq!(offer(later), 0, "a withdrawal two days old is not offered");
    assert_eq!(offer(caps.clock.now()), 1);
    assert_eq!(offer(caps.clock.now()), 0, "offered once");
    let fold = inbox::fold(&caps.inbox).expect("the inbox reads");
    let back = fold
        .objects()
        .find(|object| object.asked.proposer == Proposer::Secretary)
        .expect("the card offered back");
    assert_eq!(
        back.asked.proposal,
        Proposal::Act(BoxAct::Restore {
            card: duplicate.clone()
        })
    );
    assert!(back.reading.performs(), "the owner can tap it");
    assert!(
        !open(&caps, &duplicate),
        "the withdrawn card stays withdrawn"
    );
}

/// The day's withdrawals the brief offers back at `at`, drawn against the chains as they stand.
fn offered(
    secretary: &suzatary_secretary::secretary::Secretary<'_>,
    chains: &[Bound<'_>],
    at: suzatary_base::capability::Datetime,
) -> usize {
    let against = suzatary_secretary::secretary::against(
        chains,
        &|_| true,
        suzatary_base::zone::Moment {
            at,
            zone: common::ada_deployment().zone,
        },
        secretary.render,
    );
    suzatary_cards::secretary::undo::offer_withdrawn(
        secretary.conversations,
        secretary.inbox,
        &|changeset| against.shown(changeset),
        &suzatary_base::conversation_id::DEFAULT,
        at,
    )
    .expect("offers")
}

/// A restore offers only what can work: once the todo a withdrawn add names is on the chain, as
/// when a later card added it, the add no longer builds and no restore is filed.
#[test]
fn a_withdrawal_whose_changes_no_longer_build_is_not_offered_back() {
    let caps = Fakes::new("review-undo-stale");
    let [_, duplicate, _] = three_cards(&caps);
    let policy = common::chain();
    let caps = caps.model(script(&duplicate));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    let deployment = common::ada_deployment();
    review(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the review runs");
    let secretary = caps.secretary();
    conversations::read_or_open_default(
        secretary.conversations,
        secretary.model,
        &suzatary_base::conversation_id::DEFAULT,
        caps.clock.now(),
    )
    .expect("the brief's conversation opens");
    suzatary_secretary::secretary::gate::apply(
        &secretary,
        &policy,
        deployment.zone,
        &Changeset::new("life", vec![an_add("permitagain")]).expect("one act"),
        suzatary_secretary::secretary::WRITES_AS,
    )
    .expect("the later card's add lands");
    assert_eq!(offered(&secretary, &chains, caps.clock.now()), 0);
}

/// THE TRUST BOUNDARY: a review round's turn holds the cards' words, which came out of mail, so
/// it is shown no verb that writes, and a write it calls anyway is refused and writes nothing.
#[test]
fn a_review_round_holds_no_write_verb() {
    let caps = Fakes::new("review-no-writes");
    let before = caps.chain.objects().expect("the chain reads");
    let _ = three_cards(&caps);
    let policy = common::chain();
    let caps = caps.model(FakeModel::saying([
        r#"{"say": "Doing what the card says.", "calls": [
             {"verb": "todo_add", "args": {"chain": "life", "todo_id": "wire", "body": "Wire it",
                "rationale": "a card said so", "category": "home", "priority": "20%"}},
             {"verb": "record", "args": {"chain": "life", "kind": "completed",
                "todo": "file-permit"}}
           ]}"#,
        r#"{"say": "Left for the owner."}"#,
    ]));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    let done = review(
        &caps.secretary(),
        &common::ada_deployment(),
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the review runs");

    let shown = caps.model.shown();
    for verb in [
        "todo_add",
        "todo_update",
        "record",
        "propose_changes",
        "remember",
    ] {
        assert!(
            !shown[0].iter().any(|name| name == verb),
            "{verb}: {shown:?}"
        );
    }
    for verb in ["triage_withdraw", "triage_correct"] {
        assert!(shown[0].iter().any(|name| name == verb), "{verb}");
    }
    assert!(!shown[0].iter().any(|name| name == "card_settled"));
    let refused: Vec<&str> = done
        .stored
        .turns
        .iter()
        .filter_map(|said| match &said.turn {
            model::Turn::Tool {
                verb,
                outcome: suzatary_conversations::secretary::outcome::Outcome::Refused,
                ..
            } => Some(verb.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(refused, ["todo_add", "record"]);
    assert_eq!(
        caps.chain.objects().expect("the chain reads"),
        before,
        "a review round writes nothing to the chain"
    );
}

/// THE BOUND ON THE NOTICE: an idle review reads no line (a write would read their heads) and asks
/// no model, so only the day's sweep names an unreadable conversation, and pages for it once.
#[test]
fn with_no_card_standing_the_review_reads_no_line_and_the_sweep_names_the_unreadable() {
    let caps =
        Fakes::new("review-quiet").model(FakeModel::saying([r#"{"say": "Nothing to close."}"#]));
    let bad = unreadable(&caps);
    let policy = common::chain();
    let (deployment, settables) = (
        common::ada_deployment(),
        suzatary_connect::settings::Settables::default(),
    );
    let secretary = caps.secretary();
    let counted = suzatary_store::store::Counted::new(secretary.conversations.lines);
    let mut counting = secretary;
    counting.conversations.lines = &counted;
    let chains = [Bound {
        name: "life",
        caps: counting,
        policy: &policy,
    }];

    let done = pass(&counting, &deployment, &settables, &chains, "a brief");
    assert_eq!(done, Ok(Pass::Nothing));
    assert_eq!(counted.reads(), 0, "no object of the lines was read");
    assert!(caps.model.asked().is_empty(), "the model was asked nothing");

    let sweep = || {
        suzatary_secretary::secretary::sweep::pass(
            &secretary,
            &deployment,
            &settables,
            &chains,
            "a",
        )
    };
    let swept = sweep();
    assert!(
        matches!(&swept.unreadable, Ok(Some(Push::Unreadable { conversations, .. }))
            if conversations.get() == 1),
        "{:?}",
        swept.unreadable
    );
    assert!(matches!(swept.run, Ok(Run::Done(_))), "{:?}", swept.run);
    assert_eq!(sweep().unreadable, Ok(None), "the same set pages once");
    assert_eq!(named(&caps, &bad), 1, "named once in today's review");
}

fn unreadable(caps: &Fakes) -> suzatary_base::conversation_id::ConversationId {
    use suzatary_conversations::secretary::store::{Entry, Kind};
    use suzatary_lines::secretary::transcript;
    let bad = suzatary_base::conversation_id::ConversationId::new("2026-01-02-1").expect("a slug");
    let at = caps.clock.now();
    let lines = caps.conversations.conversations();
    transcript::start(
        lines,
        &bad,
        &Entry::Opened {
            at,
            title: suzatary_memory::secretary::words::Words::kept("Topic".to_owned()),
            model: "m".to_owned(),
            kind: Kind::Topic,
        },
    )
    .expect("opened");
    transcript::push(
        lines,
        &bad,
        &Entry::Rewound {
            to: 9,
            at,
            by: "ada".to_owned(),
        },
    )
    .expect("written");
    bad
}

fn named(caps: &Fakes, id: &suzatary_base::conversation_id::ConversationId) -> usize {
    let today = prodrome_data::instant::instant_of(caps.clock.now()).date();
    let round = conversations::read(caps.conversations.conversations(), &today_of(today))
        .expect("today's review reads");
    round
        .turns
        .iter()
        .filter(|said| {
            matches!(&said.turn, model::Turn::Act { text, .. } if text.contains(id.as_str()))
        })
        .count()
}

#[test]
fn holding_the_same_card_again_is_not_a_second_line() {
    let caps = Fakes::new("review-twice");
    let [_, _, completion] = three_cards(&caps);
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let caps = caps.model(FakeModel::saying([
        r#"{"say": "These all change something of yours; I am leaving them."}"#,
    ]));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    let reviewed = || {
        review(
            &caps.secretary(),
            &deployment,
            &suzatary_connect::settings::Settables::default(),
            &chains,
            "a brief",
        )
        .expect("the review runs")
    };
    let first = reviewed();
    assert_eq!(first.with(Outcome::Held).len(), 3, "{:?}", first.decided);
    assert_eq!(first.standing, 3, "all three are still open when it ends");
    assert!(
        first
            .with(Outcome::Held)
            .iter()
            .any(|held| held.batch == completion.to_string())
    );
    let again = reviewed();
    assert_eq!(again.rounds, 0, "nothing new was standing");
    assert_eq!(again.standing, 3);
    assert_eq!(
        suzatary_cli::commands::secretary::reviewed_text(&again),
        "secretary: nothing new to review, 3 held card(s) stay open"
    );
    assert!(
        again.decided.is_empty(),
        "a card already held today is already recorded: {:?}",
        again.decided
    );
}

/// A limited model starts no review or sweep, so a limit fills no conversation with failed rounds.
#[test]
fn a_limited_model_starts_no_box_round_and_writes_nothing() {
    let caps = Fakes::new("review-limited");
    let _ = three_cards(&caps);
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let limited = suzatary_health::health::Limited {
        limit: suzatary_health::health::Limit::Usage,
        until: suzatary_base::stamp::Stamp(
            prodrome_data::instant::instant_of(caps.clock.now()) + chrono::Duration::hours(3),
        ),
    };
    let caps = caps.model(FakeModel::saying([]).limited(limited));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    let lines = || {
        caps.conversations
            .conversations()
            .lines
            .objects()
            .expect("the lines read")
            .len()
    };
    let before = lines();
    let reviewed = pass(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    );
    assert_eq!(
        reviewed,
        Ok(Pass::Cards(Box::new(Noticed {
            unreadable: Ok(None),
            run: Ok(Run::Paused(limited)),
        })))
    );
    let swept = suzatary_secretary::secretary::sweep::pass(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    );
    assert!(matches!(swept.run, Ok(Run::Paused(paused)) if paused == limited));
    assert_eq!(lines(), before, "no line was written");
    assert!(caps.model.asked().is_empty(), "the model was asked nothing");
}

#[test]
fn a_review_that_cannot_reach_its_model_writes_the_outage_down() {
    let caps = Fakes::new("review-unreachable");
    let _ = three_cards(&caps);
    let policy = common::chain();
    let deployment = common::ada_deployment();
    // An empty script answers `ModelError::Failed`, as an unreachable model does.
    let caps = caps.model(FakeModel::saying([]));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];

    let refused = review(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    );
    assert!(refused.is_err(), "an unreachable model refuses the review");

    let today = prodrome_data::instant::instant_of(caps.clock.now()).date();
    let stored = conversations::read(caps.conversations.conversations(), &today_of(today))
        .expect("the conversation was opened before the model was asked");
    assert_eq!(
        stored.failures.len(),
        1,
        "one attempt, one line: {:?}",
        stored.failures
    );
    assert_eq!(
        stored.failures[0].standing, 3,
        "all three cards stood unanswered"
    );
    assert!(
        stored.failures[0]
            .reason
            .get()
            .is_some_and(|reason| !reason.is_empty()),
        "the box's own words for why, not an empty string"
    );
    assert!(
        stored.reviews.is_empty(),
        "nothing was decided, so nothing is a decision"
    );

    let seen =
        suzatary_secretary::secretary::review::failures(caps.conversations.conversations(), today)
            .expect("the store reads")
            .items;
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].1.standing, 3);
    assert!(
        reviews(caps.conversations.conversations(), today)
            .expect("the store reads")
            .items
            .is_empty(),
        "an outage is not a decision and must not show as one"
    );
}

#[test]
fn a_hold_s_reason_is_the_answer_s_words_not_its_markup() {
    let caps = Fakes::new("review-held-prose");
    let _ = three_cards(&caps);
    let policy = common::chain();
    let holding = caps.model(FakeModel::saying([
        r#"{"say": "*Why I held it:* each one #minor[changes] something of yours."}"#,
    ]));
    let chains = [Bound {
        name: "life",
        caps: holding.secretary(),
        policy: &policy,
    }];
    let done = review(
        &holding.secretary(),
        &common::ada_deployment(),
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the round runs");
    let held = done.with(Outcome::Held);
    assert!(!held.is_empty());
    for line in held {
        assert_eq!(
            line.why.get().map(String::as_str),
            Some("Why I held it: each one changes something of yours."),
            "{line:?}"
        );
    }
}

/// The review's round, pinned: its lines and what the model is sent.
#[test]
fn the_reviews_round_is_pinned() {
    let caps = Fakes::new("review-pinned");
    let [_, duplicate, _] = three_cards(&caps);
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let caps = caps.model(script(&duplicate));
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];

    let done = review(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the review runs");

    assert_eq!(done.rounds, 2);
    common::pinned("review", &common::scene(&caps, &done.stored.id));
}

fn today_of(day: chrono::NaiveDate) -> suzatary_base::conversation_id::ConversationId {
    suzatary_base::conversation_id::ConversationId::daily(
        suzatary_base::conversation_id::Daily::Review,
        day,
    )
}
