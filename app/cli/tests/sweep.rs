//! The open-list sweep end to end over `secretary::sweep::pass`: a real chain, handler,
//! conversation file and candidate search, with only the model scripted.
//!
//! A sweep is started by the box, so no server or gate is involved, except in the tests
//! where performing its proposal must cross a real `Tap`.

use crate::common;

use std::sync::Arc;

use common::{FakeCorpus, FakeMailbox, FakeMessage, FakeModel, Fakes};
use prodrome_data::policy::Untrusted;
use prodrome_todo::event::mk_completed;
use suzatary_base::capability::Datetime;
use suzatary_base::reference::ProposalRef;
use suzatary_conversations::secretary::model;
use suzatary_held::message_part::MailHeader;
use suzatary_inbox::secretary::addition::{Addition, Provenance};
use suzatary_inbox::secretary::changes::{Act, Changeset};
use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
use suzatary_lines::secretary::transcript;
use suzatary_mail::mail::{Disposed, MailMessage, MailRow};
use suzatary_record::record::{EventKind, EventStore, TodoEvent, mk_source, stored, todo_event};
use suzatary_secretary::secretary::Bound;
use suzatary_secretary::secretary::daily::Run;
use suzatary_secretary::secretary::sweep::{DryRun, Swept, dry_run};
use suzatary_store::store::Reads as _;
use suzatary_todo::authoring::{NewTodo, build_todo};
use suzatary_topics::secretary::filed::TriageCards;

/// The sweep run to its end; a scripted model is under no limit, so it always starts.
fn sweep(
    caps: &suzatary_secretary::secretary::Secretary<'_>,
    deployment: &suzatary_connect::deployment::Deployment,
    settables: &suzatary_connect::settings::Settables,
    chains: &[Bound<'_>],
    system: &str,
) -> Result<Swept, suzatary_base::refusal::Refusal> {
    suzatary_secretary::secretary::sweep::pass(caps, deployment, settables, chains, system)
        .run
        .map(|run| match run {
            Run::Done(swept) => swept,
            Run::Paused(limited) => panic!("a scripted model is never limited: {limited}"),
        })
}

/// The instant every todo below is authored, well before [`common::now`], so a candidate between
/// the two is unambiguously later.
fn created() -> Datetime {
    Datetime::new(2026, 8, 20, 12, 0, 0, 0).expect("a real instant")
}

fn store(root: &std::path::Path) -> EventStore {
    suzatary_record::record::open(
        root.join("events"),
        Untrusted::of([common::actor("triage")]),
    )
}

fn a_sourced_todo(events: &EventStore, id: &str, thread: &str, sender: &str) {
    let event = build_todo(
        &NewTodo {
            todo: id.to_owned(),
            fields: suzatary_record::todo::TodoFields {
                body: "Check in for the airline flight".to_owned(),
                rationale: "A real consequence within weeks.".to_owned(),
                kind: "todo".to_owned(),
                category: "home".to_owned(),
                price: None,
                detail: String::new(),
                waiting_on: String::new(),
            },
            source: Some(mk_source(sender, "Your trip", created(), "", thread, "")),
            subtodos: Vec::new(),
        },
        suzatary_base::zone::Moment {
            at: created(),
            zone: suzatary_base::zone::Zone::UTC,
        },
        "ada",
        &suzatary_todo::waits::Waits::empty("life"),
        &suzatary_io_typeset::typeset::InProcess,
    )
    .expect("a valid todo");
    suzatary_store::store::append_to(events, suzatary_record::record::GENESIS, stored(event))
        .expect("appends");
}

fn a_plain_todo(events: &EventStore, id: &str, body: &str) {
    words(events, id, body, created());
}

/// The words of `id`, written at `at`: its first, or the ones that replace them.
fn words(events: &EventStore, id: &str, body: &str, at: Datetime) {
    let event = build_todo(
        &NewTodo {
            todo: id.to_owned(),
            fields: suzatary_record::todo::TodoFields {
                body: body.to_owned(),
                rationale: "An errand with a recoverable cost.".to_owned(),
                kind: "todo".to_owned(),
                category: "home".to_owned(),
                price: None,
                detail: String::new(),
                waiting_on: String::new(),
            },
            source: None,
            subtodos: Vec::new(),
        },
        suzatary_base::zone::Moment {
            at,
            zone: suzatary_base::zone::Zone::UTC,
        },
        "ada",
        &suzatary_todo::waits::Waits::empty("life"),
        &suzatary_io_typeset::typeset::InProcess,
    )
    .expect("a valid todo");
    suzatary_store::store::append_to(events, suzatary_record::record::GENESIS, stored(event))
        .expect("appends");
}

/// A new price for `id`, with its words as they were.
fn repriced(events: &EventStore, id: &str, at: Datetime) {
    let event = prodrome_todo::event::mk_spec_revised(
        id,
        at,
        "ada",
        prodrome_term::fpl::mk_flat(0.6).expect("a level"),
        "",
    )
    .expect("a price");
    suzatary_store::store::append_to(events, suzatary_record::record::GENESIS, stored(event))
        .expect("appends");
}

const WHY: &str = "The airline confirmation says he is checked in.";

fn propose_completion_script(todo: &str, hash: &str) -> FakeModel {
    FakeModel::saying_owned([
        format!(
            r#"{{"say": "Proposing.", "calls": [
                 {{"verb": "propose_changes", "args": {{
                    "acts": [{{"act": "complete", "todo": "{todo}", "note": "checked in"}}],
                    "why": "{WHY}",
                    "sources": "mail:{hash}",
                    "serves": "todo:life/{todo}"
                 }}}}
               ]}}"#
        ),
        r#"{"say": "Done."}"#.to_owned(),
    ])
}

#[test]
fn an_open_todo_with_later_mail_gets_one_completed_proposal() {
    let root = common::scratch("sweep-completes");
    let events = store(&root);
    a_sourced_todo(&events, "flightcheckin", "th1", "noreply@airline.example");
    let caps = Fakes::with_store("sweep-completes", events)
        .corpus(FakeCorpus::new().with(FakeMessage {
            hash: "aaaaaaaaaaaa".to_owned(),
            thread: "th1".to_owned(),
            sender: "noreply@airline.example".to_owned(),
            subject: "You're checked in".to_owned(),
            body: "You are checked in for flight UA523.".to_owned(),
            timestamp: "2026-08-25 09:00:00+00:00".to_owned(),
        }))
        .model(propose_completion_script("flightcheckin", "aaaaaaaaaaaa"));
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];

    let swept = sweep(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the sweep runs");

    assert_eq!(
        swept.rounds, 2,
        "one round to propose, one to say it is done"
    );
    assert_eq!(swept.proposed.len(), 1, "{:?}", swept.stored.proposals);
    let (_, standing) = &swept.proposed[0];
    match &standing.object.asked.proposal {
        Proposal::Changes(changeset) => {
            assert_eq!(changeset.chain(), "life");
            assert_eq!(changeset.acts().len(), 1);
            assert!(
                matches!(&changeset.acts()[0], Act::Complete { todo, .. } if todo == "flightcheckin"),
                "{:?}",
                changeset.acts()
            );
        }
        other => panic!("expected a changeset, got {other:?}"),
    }
    assert_eq!(standing.object.asked.reasons.why(), WHY);
    assert!(
        standing
            .object
            .asked
            .reasons
            .sources()
            .iter()
            .any(|reference| reference.to_string() == "mail:aaaaaaaaaaaa"),
        "{:?}",
        standing.object.asked.reasons.sources()
    );
    let chain_events: Vec<_> = caps.chain.objects().expect("the chain reads");
    assert!(
        !chain_events.iter().any(|(_, envelope)| matches!(
            todo_event(envelope),
            Some(suzatary_record::record::TodoEvent {
                kind: suzatary_record::record::EventKind::Completed { .. },
                ..
            })
        )),
        "the sweep proposes; it never appends"
    );
}

/// A sweep whose model cannot answer is the verb's failure, so the triage wrapper's exit status
/// reads it: no stamp is written, and the pass ends failed at `sweep`.
#[test]
fn a_sweep_the_model_cannot_answer_fails_the_verb() {
    let root = common::scratch("sweep-refused");
    let events = store(&root);
    a_sourced_todo(&events, "flightcheckin", "th1", "noreply@airline.example");
    let caps = Fakes::with_store("sweep-refused", events)
        .corpus(FakeCorpus::new().with(FakeMessage {
            hash: "aaaaaaaaaaaa".to_owned(),
            thread: "th1".to_owned(),
            sender: "noreply@airline.example".to_owned(),
            subject: "You're checked in".to_owned(),
            body: "You are checked in for flight UA523.".to_owned(),
            timestamp: "2026-08-25 09:00:00+00:00".to_owned(),
        }))
        .model(FakeModel::saying([]));
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];

    let outcome = sweep(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    );
    assert!(outcome.is_err(), "a model that cannot answer is a refusal");
    let failed = suzatary_cli::commands::secretary::swept_or_failed(outcome, true)
        .expect_err("the verb fails, so its exit status is non-zero");
    assert!(failed.to_string().contains("did not run"), "{failed}");
}

#[test]
fn an_open_todo_with_no_later_mail_gets_no_proposal() {
    let root = common::scratch("sweep-quiet");
    let events = store(&root);
    a_plain_todo(&events, "quiettodo", "Water the office plants");
    let caps = Fakes::with_store("sweep-quiet", events);
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];

    let swept = sweep(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the sweep runs");

    assert_eq!(swept.rounds, 0, "absence of evidence asks no model");
    assert!(swept.proposed.is_empty());
    assert!(
        transcript::keys(caps.conversations.conversations())
            .expect("the store reads")
            .is_empty(),
        "no conversation was opened for nothing"
    );
}

/// Law: a `complete` for a todo that is already resolved, or that rests on mail the round listed
/// under another todo, is refused and proposes nothing.
#[test]
fn completing_a_todo_on_what_the_round_never_offered_is_refused_and_proposes_nothing() {
    for (tag, resolved) in [("sweep-resolved", true), ("sweep-unswept", false)] {
        let (todo, hash) = if resolved {
            ("alreadydone", "bbbbbbbbbbbb")
        } else {
            ("quiettodo", "dddddddddddd")
        };
        let root = common::scratch(tag);
        let events = store(&root);
        // The one that keeps the round alive: open, with later mail.
        a_sourced_todo(&events, "flightcheckin", "th1", "noreply@airline.example");
        // The one the script will wrongly try to complete.
        if resolved {
            a_plain_todo(&events, todo, "Renew the parking permit");
            suzatary_store::store::append_to(
                &events,
                suzatary_record::record::GENESIS,
                stored(mk_completed(todo, common::now(), "ada", "done already").expect("valid")),
            )
            .expect("appends");
        } else {
            a_plain_todo(&events, todo, "Water the office plants");
        }
        let caps = Fakes::with_store(tag, events)
            .corpus(FakeCorpus::new().with(FakeMessage {
                hash: hash.to_owned(),
                thread: "th1".to_owned(),
                sender: "noreply@airline.example".to_owned(),
                subject: "You're checked in".to_owned(),
                body: "You are checked in for flight UA523.".to_owned(),
                timestamp: "2026-08-25 09:00:00+00:00".to_owned(),
            }))
            .model(propose_completion_script(todo, hash));
        let policy = common::chain();
        let deployment = common::ada_deployment();
        let chains = [Bound {
            name: "life",
            caps: caps.secretary(),
            policy: &policy,
        }];

        let swept = sweep(
            &caps.secretary(),
            &deployment,
            &suzatary_connect::settings::Settables::default(),
            &chains,
            "a brief",
        )
        .expect("the sweep runs");

        assert!(
            swept.proposed.is_empty(),
            "{todo}: a complete the round never offered must not become a standing proposal: \
             {:?}",
            swept.stored.proposals
        );
        // The refusal is on the transcript as a refused tool turn, not a silent drop.
        let refusal = swept.stored.turns.iter().find_map(|said| match &said.turn {
            model::Turn::Tool {
                verb,
                answer,
                outcome,
                files: _,
            } if verb.as_str() == "propose_changes" => Some((answer.clone(), outcome.refused())),
            _ => None,
        });
        let (answer, refused) = refusal.expect("the propose_changes call is on the transcript");
        assert!(refused, "{answer}");
        if !resolved {
            assert!(answer.contains(todo), "{answer}");

            let chain_events = caps.chain.objects().expect("the chain reads");
            assert!(
                !chain_events.iter().any(|(_, envelope)| matches!(
                    todo_event(envelope),
                    Some(suzatary_record::record::TodoEvent {
                        kind: suzatary_record::record::EventKind::Completed { .. },
                        ..
                    })
                )),
                "the sweep proposes; it never appends"
            );
        }
    }
}

/// The card is drawn with the price its todo has in the list.
fn drawn_at_its_price(base: &str, card: &str, todo: &str) {
    let read = |path: &str| common::body_json(&mut common::get(&format!("{base}{path}")));
    let drawn = read(&format!("/api/secretary/drawn?of={card}"));
    let fold = read("/api/fold");
    let listed = fold["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .find(|entry| entry["todo"] == todo)
        .expect("the todo is listed");
    let price = &drawn["answers"][0]["cards"]["proposals"][0]["value"];
    assert!(price.is_number(), "{drawn}");
    assert_eq!(*price, listed["value"]);
}

#[test]
fn a_swept_completion_is_applied_through_the_real_tap_route() {
    let root = common::scratch("sweep-tap");
    let events = store(&root);
    a_sourced_todo(&events, "flightcheckin", "th1", "noreply@airline.example");
    repriced(&events, "flightcheckin", created());
    // `th2` has no later mail, so nothing shows that this one is done.
    a_sourced_todo(&events, "trainbooking", "th2", "tickets@rail.example");
    let caps = Fakes::with_store("sweep-tap", events)
        .whois(common::FakeWhois::new().naming(common::v4(), common::login("ada@example.com")))
        .corpus(FakeCorpus::new().with(FakeMessage {
            hash: "eeeeeeeeeeee".to_owned(),
            thread: "th1".to_owned(),
            sender: "noreply@airline.example".to_owned(),
            subject: "You're checked in".to_owned(),
            body: "You are checked in for flight UA523.".to_owned(),
            timestamp: "2026-08-25 09:00:00+00:00".to_owned(),
        }))
        .model(propose_completion_script("flightcheckin", "eeeeeeeeeeee"));
    let policy = common::chain();
    let dep = common::ada_deployment();
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];

    let swept = sweep(
        &caps.secretary(),
        &dep,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the sweep runs");
    assert_eq!(swept.proposed.len(), 1, "{:?}", swept.stored.proposals);
    let (index, standing) = &swept.proposed[0];
    match &standing.object.asked.proposal {
        Proposal::Changes(changeset) => assert!(
            matches!(
                &changeset.acts()[0],
                Act::Complete { todo, .. } if todo == "flightcheckin"
            ),
            "{:?}",
            changeset.acts()
        ),
        other => panic!("expected a changeset, got {other:?}"),
    }

    let id = today_of(prodrome_data::instant::instant_of(common::now()).date());

    let base = common::start(Arc::new(caps), dep, Vec::new());

    drawn_at_its_price(&base, &format!("{id}:{index}"), "flightcheckin");

    let mut tapped = common::act_card(
        &format!("{base}/api/secretary/conversations/{id}/proposals/{index}/tap"),
        &serde_json::json!({}),
    );
    assert_eq!(
        common::status(&tapped),
        200,
        "{:?}",
        common::body_json(&mut tapped)
    );
    let after = common::body_json(&mut tapped);
    let row = &after["proposals"][index];
    assert_eq!(row["state"], "applied", "{after}");
    assert!(
        row["sources"]
            .as_array()
            .expect("sources")
            .iter()
            .any(|reference| reference == "mail:eeeeeeeeeeee"),
        "{after}"
    );

    // A fresh store over the same directory, so this reads the object store rather than the
    // server's handle.
    let chain_reader = suzatary_io_chains::objects::Objects::chain(store(&root));
    let objects = chain_reader.objects().expect("the chain reads");
    let completed_flightcheckin: Vec<_> = objects
        .iter()
        .filter_map(|(_, envelope)| match todo_event(envelope) {
            Some(TodoEvent {
                header,
                kind: EventKind::Completed { .. },
            }) if header.todo.as_str() == "flightcheckin" => Some(header),
            _ => None,
        })
        .collect();
    assert_eq!(
        completed_flightcheckin.len(),
        1,
        "{completed_flightcheckin:?}"
    );
    assert_eq!(
        completed_flightcheckin[0].actor.as_str(),
        "assistant",
        "{completed_flightcheckin:?}"
    );

    assert!(
        !objects.iter().any(|(_, envelope)| matches!(
            todo_event(envelope),
            Some(TodoEvent {
                header,
                kind: EventKind::Completed { .. },
            }) if header.todo.as_str() == "trainbooking"
        )),
        "{objects:?}"
    );
}

#[test]
fn a_dry_run_counts_the_cards_and_files_none() {
    let root = common::scratch("sweep-dryrun");
    let events = store(&root);
    a_sourced_todo(&events, "flightcheckin", "th1", "noreply@airline.example");
    let caps = Fakes::with_store("sweep-dryrun", events)
        .corpus(FakeCorpus::new().with(FakeMessage {
            hash: "eeeeeeeeeeee".to_owned(),
            thread: "th1".to_owned(),
            sender: "noreply@airline.example".to_owned(),
            subject: "You're checked in".to_owned(),
            body: "You are checked in for flight UA523.".to_owned(),
            timestamp: "2026-08-25 09:00:00+00:00".to_owned(),
        }))
        .model(propose_completion_script("flightcheckin", "eeeeeeeeeeee"));
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];

    let run = dry_run(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the dry run runs");
    let Run::Done(report) = run else {
        panic!("a scripted model is never limited");
    };

    assert!(report.turn_chars > 0, "a real user turn was built to count");
    assert_eq!(
        report,
        DryRun {
            open: 1,
            considered: 1,
            in_round: 1,
            // The one message matches both the thread and the sender query.
            candidates: 2,
            turn_chars: report.turn_chars,
            cards: 1,
            on_mail: 1,
            on_twin: 0,
            on_over: 0,
            standing: 0,
            ended: 0,
        }
    );
    let filed =
        suzatary_inbox::secretary::inbox::fold(caps.secretary().inbox).expect("the inbox reads");
    assert_eq!(filed.objects().count(), 0, "a rehearsal files no card");
}

#[test]
fn the_sweeps_round_is_pinned() {
    let root = common::scratch("sweep-pinned");
    let events = store(&root);
    a_sourced_todo(&events, "flightcheckin", "th1", "noreply@airline.example");
    let caps = Fakes::with_store("sweep-pinned", events)
        .corpus(FakeCorpus::new().with(FakeMessage {
            hash: "dddddddddddd".to_owned(),
            thread: "th1".to_owned(),
            sender: "noreply@airline.example".to_owned(),
            subject: "You're checked in".to_owned(),
            body: "You are checked in for flight UA523.".to_owned(),
            timestamp: "2026-08-25 09:00:00+00:00".to_owned(),
        }))
        .model(FakeModel::saying_owned([
            format!(
                r#"{{"say": "Proposing.", "calls": [
                     {{"verb": "propose_changes", "args": {{
                        "acts": [{{"act": "complete", "todo": "flightcheckin", "note": "in"}}],
                        "why": "{WHY}", "sources": "mail:dddddddddddd"}}}},
                     {{"verb": "todo_add", "args": {{"todo_id": "x", "body": "no"}}}}
                   ]}}"#
            ),
            r#"{"say": "Done."}"#.to_owned(),
        ]));
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];

    let swept = sweep(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the sweep runs");

    assert_eq!(swept.rounds, 2);
    common::pinned("sweep", &common::scene(&caps, &swept.stored.id));
}

const TWIN_WHY: &str = "Both ask the housing office to service the boiler; the booking page moves \
                        to the one that stays.";

/// A model that files the pair's card and the passed event's card, and also tries to close an old
/// todo with itself as the evidence.
fn reads_the_whole_list() -> [String; 2] {
    let card = |acts: &str, why: &str, source: &str| {
        format!(
            r#"{{"verb": "propose_changes", "args": {{"acts": [{acts}], "why": "{why}", "sources": "todo:life/{source}"}}}}"#
        )
    };
    let twin = card(
        r#"{"act": "cancel", "todo": "boilercheck", "note": "the same as boilerservice"},
           {"act": "update", "todo": "boilerservice", "detail_append": "Book at https://housing.example.test/boiler"}"#,
        TWIN_WHY,
        "boilerservice",
    );
    let over = card(
        r#"{"act": "cancel", "todo": "choirevening", "note": "the evening is over"}"#,
        "The choir's open evening was on 22 August.",
        "choirevening",
    );
    let old = card(
        r#"{"act": "cancel", "todo": "sortphotos", "note": "old"}"#,
        "It has been open since spring.",
        "sortphotos",
    );
    [
        format!(r#"{{"say": "Two cards.", "calls": [{twin}, {over}, {old}]}}"#),
        r#"{"say": "Done."}"#.to_owned(),
    ]
}

/// The acts of each card, as `act todo`, and the answers the refused calls got.
fn cards_and_refusals(swept: &Swept) -> (Vec<Vec<String>>, Vec<String>) {
    let cards = swept
        .proposed
        .iter()
        .map(|(_, standing)| match &standing.object.asked.proposal {
            Proposal::Changes(changeset) => changeset
                .acts()
                .iter()
                .map(|act| format!("{} {}", act.word(), act.todo()))
                .collect(),
            other => panic!("expected a changeset, got {other:?}"),
        })
        .collect();
    let refusals = swept
        .stored
        .turns
        .iter()
        .filter_map(|said| match &said.turn {
            model::Turn::Tool {
                answer, outcome, ..
            } if outcome.refused() => Some(answer.clone()),
            _ => None,
        })
        .collect();
    (cards, refusals)
}

/// Law: over a whole list the round files a card for the same request twice and one for an event
/// that is over, and an answered question stays answered until one of its todos says more. The
/// model is scripted, so this shows what the round shows and admits, not what a model judges.
#[test]
fn a_pair_and_a_passed_event_get_one_card_each_and_a_dismissed_one_stays_away() {
    let root = common::scratch("sweep-whole-list");
    let events = store(&root);
    let spring = Datetime::new(2026, 3, 2, 12, 0, 0, 0).expect("a real instant");
    for (id, body, at) in [
        (
            "boilerservice",
            "Ask the housing office to service the boiler",
            created(),
        ),
        (
            "boilercheck",
            "Get the boiler serviced by the housing office (https://housing.example.test/boiler)",
            created(),
        ),
        ("wateraugust", "Pay the water bill for August", created()),
        (
            "waterseptember",
            "Pay the water bill for September",
            created(),
        ),
        (
            "choirevening",
            "Go to the choir's open evening on 22 August",
            created(),
        ),
        ("sortphotos", "Sort the photos", spring),
    ] {
        words(&events, id, body, at);
    }
    repriced(&events, "choirevening", common::now());
    let script = reads_the_whole_list();
    let days = [script.clone(), script.clone(), script].concat();
    let caps = Fakes::with_store("sweep-whole-list", events).model(FakeModel::saying_owned(days));
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let settables = suzatary_connect::settings::Settables::default();
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    let run = || {
        sweep(
            &caps.secretary(),
            &deployment,
            &settables,
            &chains,
            "a brief",
        )
        .expect("the sweep runs")
    };

    let first = run();
    let (cards, refusals) = cards_and_refusals(&first);
    let twin = vec![
        "cancel boilercheck".to_owned(),
        "update boilerservice".to_owned(),
    ];
    assert_eq!(
        cards,
        [twin.clone(), vec!["cancel choirevening".to_owned()]]
    );
    assert_eq!(refusals.len(), 1, "{refusals:?}");
    assert!(refusals[0].contains("sortphotos"), "{refusals:?}");

    for (_, standing) in &first.proposed {
        suzatary_inbox::secretary::inbox::dismiss(
            caps.secretary().inbox,
            &standing.object.id,
            &common::actor("ada"),
            common::now(),
            "",
        )
        .expect("the card is dismissed");
    }
    let day = |day| Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant");
    repriced(&store(&root), "boilercheck", day(3));
    caps.clock.set(day(3));
    let (cards, refusals) = cards_and_refusals(&run());
    assert!(cards.is_empty(), "a dismissed card came back: {cards:?}");
    assert_eq!(refusals.len(), 3, "{refusals:?}");

    words(
        &store(&root),
        "boilerservice",
        "Ask the housing office to service the boiler and the radiators",
        day(3),
    );
    caps.clock.set(day(4));
    let (cards, _) = cards_and_refusals(&run());
    assert_eq!(cards, [twin], "one of the pair says more, so it is asked");
}

/// Day `day`'s sweep conversation.
fn today_of(day: chrono::NaiveDate) -> suzatary_base::conversation_id::ConversationId {
    suzatary_base::conversation_id::ConversationId::daily(
        suzatary_base::conversation_id::Daily::Sweep,
        day,
    )
}

/// When the standing cards below were filed, after their mail and before the later one.
const FILED: (u32, &str) = (20, "Thu, 20 Aug 2026 12:00:00 +0000");

/// A thread of one person, the card filed from it, and the later mail its person sent in it.
struct Stood {
    thread: &'static str,
    person: &'static str,
    later: &'static str,
}

const STOOD: [Stood; 3] = [
    Stood {
        thread: "000000000000000a",
        person: "desk@airline.example",
        later: "aaaaaaaaaaaa",
    },
    Stood {
        thread: "000000000000000b",
        person: "tickets@rail.example",
        later: "bbbbbbbbbbbb",
    },
    Stood {
        thread: "000000000000000c",
        person: "clerk@library.example",
        later: "cccccccccccc",
    },
];

/// A mail of `stood`'s thread before the filing, which the round is not shown as later.
const EARLIER: &str = "dddddddddddd";
const STRANGERS: &str = "ffffffffffff";

fn sent_message(hash: &str, stood: &Stood, date: &str) -> MailMessage {
    let header = |name: &str, value: &str| MailHeader {
        name: name.to_owned(),
        value: value.to_owned(),
    };
    MailMessage {
        row: MailRow {
            hash: hash.to_owned(),
            id: format!("{hash}@example.test"),
            sender: stood.person.to_owned(),
            subject: "It is cancelled".to_owned(),
            date: chrono::DateTime::parse_from_rfc2822(date)
                .ok()
                .map(|at| at.to_utc()),
            container: "inbox".to_owned(),
            account: "ada@example.com".to_owned(),
            disposition: Disposed::Undecided,
            held: suzatary_held::held_value::Kinds::empty(),
        },
        thread: stood.thread.to_owned(),
        headers: vec![header("From", stood.person), header("Date", date)],
        body: "It is cancelled.".to_owned(),
        truncated: false,
        links: Vec::new(),
    }
}

/// The mail of [`STOOD`], as the mailbox reads it and as the search finds it.
fn stood_mail() -> (FakeMailbox, FakeCorpus) {
    let mut mailbox = FakeMailbox::new().with_accounts(vec!["ada@example.com".to_owned()]);
    let mut corpus = FakeCorpus::new();
    let found = |hash: &str, stood: &Stood, day: &str| FakeMessage {
        hash: hash.to_owned(),
        thread: stood.thread.to_owned(),
        sender: stood.person.to_owned(),
        subject: "It is cancelled".to_owned(),
        body: "It is cancelled.".to_owned(),
        timestamp: format!("2026-08-{day} 09:00:00+00:00"),
    };
    for stood in &STOOD {
        let first = sent_message("eeeeeeeeeeee", stood, "Wed, 19 Aug 2026 09:00:00 +0000");
        mailbox.threads.insert(stood.thread.to_owned(), vec![first]);
        let later = sent_message(stood.later, stood, "Tue, 25 Aug 2026 09:00:00 +0000");
        mailbox = mailbox.with_message(stood.later, later);
        corpus = corpus.with(found(stood.later, stood, "25"));
    }
    // A stranger's mail about the same thing, in a thread of its own.
    let stranger = Stood {
        thread: "000000000000000f",
        person: "mallory@example.test",
        later: STRANGERS,
    };
    let strangers = sent_message(STRANGERS, &stranger, "Tue, 25 Aug 2026 09:00:00 +0000");
    let corpus = corpus
        .with(found(STRANGERS, &stranger, "25"))
        .with(found(EARLIER, &STOOD[0], "10"));
    (mailbox.with_message(STRANGERS, strangers), corpus)
}

/// One card filed from each of [`STOOD`]'s threads, each asking to add a todo.
fn stand_cards(caps: &Fakes) -> [ProposalRef; 3] {
    let cards = TriageCards::new(caps.conversations.conversations(), &caps.inbox);
    let filed = Datetime::new(2026, 8, FILED.0, 12, 0, 0, 0).expect("a real instant");
    ["a", "b", "c"].map(|letter| {
        let stood = &STOOD[usize::from(letter.as_bytes()[0] - b'a')];
        let add = Act::Add(Addition {
            todo: format!("collect{letter}"),
            fields: suzatary_record::todo::TodoFields {
                body: format!("Collect parcel {letter}"),
                rationale: "An errand with a recoverable cost.".to_owned(),
                kind: "todo".to_owned(),
                category: "home".to_owned(),
                price: None,
                detail: String::new(),
                waiting_on: String::new(),
            },
            from: Provenance::default(),
        });
        let source = format!("thread:{}", stood.thread)
            .parse()
            .expect("a reference");
        cards
            .file(
                filed,
                Changeset::new("life", vec![add]).expect("one act"),
                Reasons::new("a mail asks for it", vec![source]).expect("reasons"),
                None,
                suzatary_base::zone::Zone::UTC,
                &|_| Ok(()),
            )
            .expect("filed")
            .card
    })
}

/// A round that tries each pair of `calls` in turn.
fn settles(calls: &[(&ProposalRef, &str)]) -> FakeModel {
    let calls = calls
        .iter()
        .map(|(card, hash)| {
            format!(
                r#"{{"verb": "card_settled", "args": {{"card": "{card}", "mail": "mail:{hash}"}}}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    FakeModel::saying_owned([
        format!(r#"{{"say": "Ending.", "calls": [{calls}]}}"#),
        r#"{"say": "Done."}"#.to_owned(),
    ])
}

fn waits(caps: &Fakes, card: &ProposalRef) -> bool {
    suzatary_inbox::secretary::inbox::fold(&caps.inbox)
        .expect("the inbox reads")
        .objects()
        .find(|object| object.asked.asked == *card)
        .is_some_and(suzatary_inbox::secretary::inbox::Object::untapped)
}

/// The owner's tap on `card`, through the server.
fn tap_card(caps: &Arc<Fakes>, card: &ProposalRef) {
    let base = common::start(Arc::clone(caps), common::ada_deployment(), Vec::new());
    let card = card.to_string();
    let (id, index) = card
        .strip_prefix("proposal:")
        .and_then(|card| card.split_once('/'))
        .expect("a card names its conversation and index");
    let mut tapped = common::act_card(
        &format!("{base}/api/secretary/conversations/{id}/proposals/{index}/tap"),
        &serde_json::json!({}),
    );
    assert_eq!(
        common::status(&tapped),
        200,
        "{:?}",
        common::body_json(&mut tapped)
    );
}

/// Law: the round ends a card only on a later mail it was shown for that card, and only while the
/// card stands untapped.
#[test]
fn a_card_ends_only_on_the_later_mail_shown_for_it_while_it_stands() {
    let (mailbox, corpus) = stood_mail();
    let events = store(&common::scratch("sweep-cards-events"));
    a_plain_todo(&events, "waterplants", "Water the plants");
    let caps = Fakes::with_store("sweep-cards", events)
        .whois(common::FakeWhois::new().naming(common::v4(), common::login("ada@example.com")))
        .mailbox(mailbox)
        .corpus(corpus);
    let [first, second, tapped] = stand_cards(&caps);
    let caps = Arc::new(caps.model(settles(&[
        (&first, EARLIER),
        (&first, STRANGERS),
        (&first, STOOD[1].later),
        (&tapped, STOOD[2].later),
        (&first, STOOD[0].later),
    ])));
    tap_card(&caps, &tapped);
    let policy = common::chain();
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];

    let swept = sweep(
        &caps.secretary(),
        &common::ada_deployment(),
        &suzatary_connect::settings::Settables::default(),
        &chains,
        "a brief",
    )
    .expect("the sweep runs");

    let answers: Vec<(bool, String)> = swept
        .stored
        .turns
        .iter()
        .filter_map(|said| match &said.turn {
            model::Turn::Tool {
                verb,
                answer,
                outcome,
                files: _,
            } if verb.as_str() == "card_settled" => Some((outcome.refused(), answer.clone())),
            _ => None,
        })
        .collect();
    let refused: Vec<bool> = answers.iter().map(|(refused, _)| *refused).collect();
    assert_eq!(refused, [true, true, true, true, false], "{answers:?}");
    assert!(
        answers[4].1.contains("It is cancelled") && answers[4].1.contains("2026-08-25"),
        "{answers:?}"
    );
    assert_eq!(swept.ended, std::slice::from_ref(&first));
    assert!(!waits(&caps, &first));
    assert!(waits(&caps, &second), "the other card is left");
}
