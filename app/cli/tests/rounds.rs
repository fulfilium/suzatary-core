//! The secretary's rounds, pinned: for a scripted model, the lines each way of answering appends
//! and what the model is sent, byte for byte against `tests/pins/`.

use crate::common;
use common::{FakeModel, Fakes};
use suzatary_base::capability::Datetime;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::refusal::Refusal;
use suzatary_conversations::secretary::model::{Conversation, Halt, Model, ModelError, Turn};
use suzatary_conversations::secretary::outcome;
use suzatary_conversations::secretary::store::{ConversationState, Entry, Kind, Scope};
use suzatary_lines::secretary::spoken::Spoken;
use suzatary_lines::secretary::transcript::Retry;
use suzatary_lines::secretary::{conversations, transcript};
use suzatary_secretary::conversation::ask::Ask;
use suzatary_secretary::conversation::round::{
    Closed, Ending, LOAD_NOTHING, Load, Round, Rules, Sink, Transcript, Why,
};
use suzatary_secretary::secretary::surface::Subset;
use suzatary_secretary::secretary::verb_answer::VerbAnswer;
use suzatary_secretary::secretary::{Bound, Holder, SecretaryCall};
use suzatary_secretary::verb::Request;

fn id() -> ConversationId {
    ConversationId::new("2026-09-02-1").expect("a slug")
}

fn opened(caps: &Fakes) {
    conversations::start(
        caps.conversations.conversations(),
        &caps.model,
        &id(),
        "A morning",
        Kind::Topic,
        common::now(),
    )
    .expect("the conversation opens");
}

fn conversed(caps: &Fakes, said: &str) -> Result<Option<usize>, String> {
    let policy = common::chain();
    let deployment = common::ada_deployment();
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    suzatary_secretary::secretary::converse(
        &caps.secretary(),
        &deployment,
        &suzatary_connect::settings::Settables::default(),
        &chains,
        &id(),
        suzatary_secretary::secretary::Saying {
            text: said,
            references: &[],
            by: suzatary_secretary::secretary::Asker::Box(
                suzatary_inbox::secretary::own_round::OwnRound::Brief,
            ),
        },
        "you are the secretary",
    )
    .map(|answered| answered.map(|answered| answered.rounds))
    .map_err(|refusal| refusal.message().to_owned())
}

const CALLS: &str = r#"{"say": "Looking.", "calls": [
    {"verb": "context", "args": {}},
    {"verb": "no_such_verb", "args": {}},
    {"verb": "todo_show", "args": {"todo_id": "nosuchtodo"}}
]}"#;

#[test]
fn a_round_of_verbs() {
    let caps = Fakes::new("rounds-window").model(FakeModel::saying([CALLS, r#"{"say": "Done."}"#]));
    opened(&caps);
    assert_eq!(conversed(&caps, "what changed?"), Ok(Some(2)));
    common::pinned("window", &common::scene(&caps, &id()));
}

#[test]
fn a_round_that_runs_out() {
    let calling = r#"{"say": "", "calls": [{"verb": "weather", "args": {}}]}"#;
    let caps = Fakes::new("rounds-bound").model(FakeModel::saying([calling; 9]));
    opened(&caps);
    assert_eq!(conversed(&caps, "keep going"), Ok(Some(8)));
    common::pinned("bound", &common::scene(&caps, &id()));
}

#[test]
fn a_round_whose_model_fails() {
    let caps = Fakes::new("rounds-failed").model(FakeModel::saying([]));
    opened(&caps);
    assert_eq!(conversed(&caps, "hello?"), Ok(Some(1)));
    common::pinned("failed", &common::scene(&caps, &id()));
}

/// `answer` over `model`, for the chain `life`, as the box's task or alone.
fn answer_by(
    caps: &Fakes,
    model: &dyn Model,
    sink: &Sink<'_>,
    holder: suzatary_secretary::secretary::Holder,
) -> suzatary_secretary::secretary::Answered {
    let policy = common::chain();
    let chains = [Bound {
        name: "life",
        caps: caps.secretary(),
        policy: &policy,
    }];
    suzatary_secretary::secretary::answer(
        &caps.secretary(),
        || -> suzatary_conversations::secretary::model::Pick<'_> { Box::new(model) },
        &common::ada_deployment(),
        &suzatary_connect::settings::Settables::default(),
        &chains,
        &id(),
        "you are the secretary",
        &suzatary_secretary::secretary::surface::Subset::ALL,
        sink,
        Retry::Allowed,
        holder,
    )
    .expect("the exchange runs")
    .expect("a round ran")
}

/// The person says `text` at `at`.
fn said(caps: &Fakes, at: Datetime, text: &str) {
    transcript::push(
        caps.conversations.conversations(),
        &id(),
        &Entry::Said {
            at,
            turn: Spoken::person(text.to_owned(), Vec::new(), Vec::new()),
            by: None,
        },
    )
    .expect("the person turn appends");
}

#[test]
fn two_rounds_each_a_fresh_call() {
    let caps = Fakes::new("rounds-session").model(FakeModel::saying([
        CALLS,
        r#"{"say": "Done."}"#,
        r#"{"say": "And again."}"#,
    ]));
    opened(&caps);
    let deltas = std::sync::Mutex::new(Vec::new());
    let working = std::sync::Mutex::new(Vec::new());
    let on_delta = |text: &str| deltas.lock().expect("not poisoned").push(text.to_owned());
    let on_working = |verb: &str| working.lock().expect("not poisoned").push(verb.to_owned());
    let sink = Sink {
        on_delta: &on_delta,
        on_again: &|| {},
        on_working: &on_working,
        halt: &Halt::new(),
    };
    for text in ["what changed?", "and now?"] {
        said(
            &caps,
            Datetime::new(2026, 9, 2, 12, 0, 0, 0).expect("an instant"),
            text,
        );
        answer_by(&caps, &caps.model, &sink, Holder::Task);
    }
    let scene = format!(
        "{}# working\n{:?}\n# deltas\n{:?}\n",
        common::scene(&caps, &id()),
        working.lock().expect("not poisoned"),
        deltas.lock().expect("not poisoned"),
    );
    common::pinned("streamed", &scene);
}

/// One round over `caps`' model of the verbs `weather` (answered) and `todo_show` (refused),
/// bounded by `bound`: the round and the verbs it ran, in order.
fn round_under(caps: &Fakes, bound: usize, halt: &Halt, load: &Load<'_>) -> (Closed, Vec<String>) {
    const SOME: Subset = Subset {
        allows: |verb| verb.name() == "weather" || verb.name() == "todo_show",
        refuses: |called, listed| {
            suzatary_base::refusal::Refusal::not_found(format!("not {called}, only {listed}"))
        },
    };
    let ran = std::sync::Mutex::new(Vec::new());
    let run = |request: Request<SecretaryCall>, _sent| {
        let verb = request.call.verb().name();
        ran.lock().expect("not poisoned").push(verb.to_owned());
        if verb == "todo_show" {
            Err(suzatary_base::refusal::Refusal::bad_request("no such todo"))
        } else {
            Ok(VerbAnswer::from(serde_json::json!("sunny")))
        }
    };
    let closed = Round::answer(
        &Rules {
            ask: Ask::Transcript { model: &caps.model },
            journal: &caps.journal,
            system: "you are the secretary",
            verbs: &SOME,
            run: &run,
            bound,
            sink: &Sink::quiet(halt),
            load,
            retry: Retry::Allowed,
            confirms: &|_| true,
        },
        &Transcript {
            conversations: caps.conversations.conversations(),
            clock: &caps.clock,
            id: &id(),
        },
    )
    .expect("runs")
    .expect("a round ran");
    (closed, ran.into_inner().expect("not poisoned"))
}

/// [`round_under`] with the usual bound, no stop and nothing to load.
fn round_of(caps: &Fakes) -> (Closed, Vec<String>) {
    round_under(caps, 8, &Halt::new(), LOAD_NOTHING)
}

/// The conversation over `model` once the person said `go`.
fn asked_by(tag: &str, model: FakeModel) -> Fakes {
    let caps = Fakes::new(tag).model(model);
    opened(&caps);
    said(
        &caps,
        Datetime::new(2026, 9, 2, 12, 0, 0, 0).expect("an instant"),
        "go",
    );
    caps
}

/// [`asked_by`] a model that says `replies`.
fn asked(tag: &str, replies: impl IntoIterator<Item = &'static str>) -> Fakes {
    asked_by(tag, FakeModel::saying(replies))
}

/// What the model was last sent in its `n`th call names the person's `question`.
fn sent_question(caps: &Fakes, n: usize, question: &str) -> bool {
    caps.model.asked()[n]
        .turns
        .iter()
        .any(|turn| matches!(turn, Turn::Person { text, .. } if text == question))
}

fn owes_nothing(caps: &Fakes) -> bool {
    transcript::read(caps.conversations.conversations(), &id())
        .expect("reads")
        .owed()
        .is_empty()
}

fn model_turn(text: &str) -> Turn {
    Turn::Model {
        text: text.to_owned(),
        calls: Vec::new(),
    }
}

#[test]
fn a_round_never_runs_a_verb_its_surface_does_not_list() {
    let caps = asked(
        "round-law-surface",
        [
            r#"{"say": "", "calls": [{"verb": "context", "args": {}}, {"verb": "weather", "args": {}}, {"verb": "send", "args": {}}]}"#,
            r#"{"say": "Done."}"#,
        ],
    );
    let (closed, ran) = round_of(&caps);

    assert_eq!(ran, ["weather"]);
    assert_eq!(caps.model.shown()[0], ["todo_show", "weather"]);
    let refused: Vec<_> = closed
        .round
        .appended
        .iter()
        .filter_map(|entry| match entry {
            Entry::Said {
                turn:
                    Turn::Tool {
                        verb,
                        answer,
                        outcome: outcome::Outcome::Refused,
                        ..
                    },
                ..
            } => Some((verb.as_str(), answer.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        refused,
        [
            ("context", "not context, only todo_show, weather"),
            ("send", "not send, only todo_show, weather"),
        ]
    );
}

#[test]
fn a_round_stops_at_its_bound() {
    let calling = r#"{"say": "", "calls": [{"verb": "weather", "args": {}}]}"#;
    for bound in 1..=4 {
        let caps = asked(&format!("round-law-bound-{bound}"), [calling; 6]);
        let (closed, ran) = round_under(&caps, bound, &Halt::new(), LOAD_NOTHING);

        assert_eq!(
            closed.ending,
            Ending::Ended {
                why: Why::Bound(bound)
            }
        );
        assert_eq!(closed.round.steps, bound);
        assert_eq!(caps.model.asked().len(), bound);
        assert_eq!(ran.len(), bound);
        assert!(matches!(
            closed.round.appended.last(),
            Some(Entry::Said {
                turn: Turn::Model { text, calls },
                ..
            }) if calls.is_empty() && text.contains(&format!("{bound} times"))
        ));
    }
}

/// Law: what a round appends is exactly the model's turns and the verbs' answers, in order,
/// and it is what the conversation file gained.
#[test]
fn a_round_appends_the_models_turns_and_the_verbs_answers_in_order() {
    let caps = asked(
        "round-law-order",
        [
            r#"{"say": "One.", "calls": [{"verb": "weather", "args": {}}, {"verb": "weather", "args": {"day": "tomorrow"}}]}"#,
            r#"{"say": "Two."}"#,
        ],
    );
    let before = conversations::read(caps.conversations.conversations(), &id())
        .expect("reads")
        .turns
        .len();
    let (closed, _) = round_of(&caps);
    let round = closed.round;

    // A transcript ask records its scope once, the first time it sends one, and then only turns.
    assert!(matches!(
        round.appended.first(),
        Some(Entry::Scoped {
            scope: Scope::Transcript,
            ..
        })
    ));
    let turns: Vec<_> = round.appended[1..]
        .iter()
        .map(|entry| match entry {
            Entry::Said { turn, .. } => turn.clone(),
            other => panic!("only turns are appended after the scope: {other:?}"),
        })
        .collect();
    let tool = |answer: &str| Turn::Tool {
        verb: "weather".into(),
        answer: answer.to_owned(),
        outcome: outcome::Outcome::Answered,
        files: Vec::new(),
    };
    assert_eq!(turns.len(), 4);
    assert!(matches!(&turns[0], Turn::Model { text, calls } if text == "One." && calls.len() == 2));
    assert_eq!(turns[1], tool("sunny"));
    assert_eq!(turns[2], tool("sunny"));
    assert!(matches!(&turns[3], Turn::Model { text, calls } if text == "Two." && calls.is_empty()));
    let stored = conversations::read(caps.conversations.conversations(), &id()).expect("reads");
    let gained: Vec<_> = stored.turns[before..]
        .iter()
        .map(|said| said.turn.clone())
        .collect();
    assert_eq!(gained, turns);
}

#[test]
fn a_refusal_is_an_answer_not_an_error() {
    let caps = asked(
        "round-law-refusal",
        [
            r#"{"say": "", "calls": [{"verb": "todo_show", "args": {"todo_id": "gone"}}]}"#,
            r#"{"say": "It is not there."}"#,
        ],
    );
    let (closed, _) = round_of(&caps);

    assert_eq!(
        closed.round.steps, 2,
        "the model was asked again after the refusal"
    );
    assert_eq!(
        caps.model.asked()[1].turns.last(),
        Some(&Turn::Tool {
            verb: "todo_show".into(),
            answer: "no such todo".to_owned(),
            outcome: outcome::Outcome::Refused,
            files: Vec::new(),
        })
    );
}

fn last_turn(caps: &Fakes) -> Turn {
    conversations::read(caps.conversations.conversations(), &id())
        .expect("reads")
        .live()
        .last()
        .map(|(_, said)| said.turn.clone())
        .expect("a turn")
}

/// A round that ends for `why`, and the box's `words` its last turn holds, escaped.
fn ended_with(caps: &Fakes, why: &Why, words: &str) {
    let (closed, _) = round_of(caps);
    assert_eq!(closed.ending, Ending::Ended { why: why.clone() });
    assert_eq!(why.said(), words);
    assert_eq!(
        last_turn(caps),
        model_turn(suzatary_base::escape::escape_markup(words).as_str())
    );
}

const WEATHER: &str = r#"{"say": "Looking.", "calls": [{"verb": "weather", "args": {}}]}"#;

#[test]
fn a_round_whose_model_failed_quotes_the_backend_escaped() {
    let failed = ModelError::Failed("the API answered 500: *overloaded*".to_owned());
    let caps = asked_by(
        "round-end-failed",
        FakeModel::saying([]).then_failing(failed.clone()),
    );
    ended_with(
        &caps,
        &Why::Model {
            failed,
            after: None,
        },
        "I could not finish: the model failed (the API answered 500: *overloaded*). Ask again.",
    );
    let Turn::Model { text, .. } = last_turn(&caps) else {
        panic!("the box's turn is a model turn");
    };
    assert!(text.contains(r"\*overloaded\*"), "{text}");
}

const NO_VERB: &str = r#"Looking. {"say": "x", "calls": [{"args": {}}]}"#;

/// A reply whose envelope does not read is asked again, told why after everything else, and
/// neither it nor the box's words about it are stored.
#[test]
fn an_unread_reply_is_asked_again_once() {
    let caps = asked("round-unread-again", [NO_VERB, r#"{"say": "Done."}"#]);
    let (closed, _) = round_of(&caps);
    assert_eq!(closed.ending, Ending::Answered);
    assert_eq!(closed.round.steps, 2);
    let asked = caps.model.asked();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[1].turns.last(), Some(&model_turn(NO_VERB)));
    let told = asked[1].context.rest.last().expect("the box's words");
    assert!(told.contains("missing field `verb`"), "{told}");
    assert_eq!(last_turn(&caps), model_turn("Done."));
}

/// Two unread replies end the round with the box's words, which quote neither.
#[test]
fn a_reply_unread_twice_ends_the_round() {
    let caps = asked("round-unread-twice", [NO_VERB, NO_VERB]);
    ended_with(
        &caps,
        &Why::Unread {
            error: "missing field `verb`".to_owned(),
        },
        "I could not finish: the secretary's reply could not be read, even when the model was \
         asked again. Ask again.",
    );
    assert_eq!(caps.model.asked().len(), 2);
}

#[test]
fn a_round_whose_load_is_refused_says_so_and_asks_no_model() {
    let caps = asked("round-end-load", []);
    let refused = || Err(Refusal::not_found("no todo life/gone"));
    let (closed, _) = round_under(&caps, 8, &Halt::new(), &refused);
    let why = Why::Refused(Refusal::not_found("no todo life/gone"));
    assert_eq!(closed.ending, Ending::Ended { why: why.clone() });
    assert_eq!(
        why.said(),
        "I could not finish: no todo life/gone. Ask again."
    );
    assert!(caps.model.asked().is_empty());
    assert!(matches!(last_turn(&caps), Turn::Model { calls, .. } if calls.is_empty()));
}

#[test]
fn a_stopped_round_ends_on_the_stop() {
    let caps = asked("round-end-stopped", [WEATHER]);
    let halt = Halt::new();
    let ada = prodrome_data::event::Actor::new("ada").expect("an actor");
    halt.stop(ada.clone());
    let (closed, ran) = round_under(&caps, 8, &halt, LOAD_NOTHING);
    assert_eq!(
        closed.ending,
        Ending::Ended {
            why: Why::Stopped(ada)
        }
    );
    assert!(ran.is_empty());
    assert!(caps.model.asked().is_empty(), "no model was asked");
    assert!(matches!(
        closed.round.appended.last(),
        Some(Entry::Stopped { by, .. }) if by == "ada"
    ));
}

#[derive(Debug, Clone)]
enum Step {
    Answers,
    Calls,
    CallsARefusedVerb,
    Silent,
    Fails(ModelError),
}

fn step() -> impl proptest::strategy::Strategy<Value = Step> {
    use proptest::prelude::*;
    prop_oneof![
        Just(Step::Answers),
        Just(Step::Calls),
        Just(Step::CallsARefusedVerb),
        Just(Step::Silent),
        Just(Step::Fails(ModelError::TooLong(
            "Prompt is too long".to_owned()
        ))),
        (1u64..600).prop_map(|secs| Step::Fails(ModelError::TimedOut(
            std::time::Duration::from_secs(secs)
        ))),
        Just(Step::Fails(ModelError::Failed("exit 1".to_owned()))),
        Just(Step::Fails(ModelError::Unreachable("no route".to_owned()))),
    ]
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(48))]

    /// Law: a round ends on a stop, or else never on a call or a verb's answer, and the ending says
    /// which.
    #[test]
    fn every_round_ends_on_an_answer_or_the_boxs_words(
        script in proptest::collection::vec(step(), 0..6),
        bound in 1usize..5,
        stopped in proptest::bool::weighted(0.15),
    ) {
        static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let model = script.iter().fold(FakeModel::saying([]), |model, step| match step {
            Step::Answers => model.then_saying(r#"{"say": "Here it is."}"#),
            Step::Calls => model.then_saying(WEATHER),
            Step::CallsARefusedVerb => {
                model.then_saying(r#"{"say": "", "calls": [{"verb": "todo_show", "args": {}}]}"#)
            }
            Step::Silent => model.then_saying(r#"{"say": "  "}"#),
            Step::Fails(failed) => model.then_failing(failed.clone()),
        });
        let caps = asked_by(&format!("round-law-ending-{n}"), model);
        let halt = Halt::new();
        if stopped {
            halt.stop(prodrome_data::event::Actor::new("ada").expect("an actor"));
        }
        let (closed, _) = round_under(&caps, bound, &halt, LOAD_NOTHING);
        let last = last_turn(&caps);
        match &closed.ending {
            Ending::Answered => proptest::prop_assert_eq!(last, model_turn("Here it is.")),
            Ending::Ended { why: Why::Stopped(_) } => {
                proptest::prop_assert!(stopped);
                proptest::prop_assert!(
                    matches!(&last, Turn::Act { text, .. } if text.contains("stopped the answer")),
                    "{:?}", last
                );
            }
            Ending::Ended { why } => proptest::prop_assert_eq!(
                last,
                model_turn(suzatary_base::escape::escape_markup(&why.said()).as_str())
            ),
        }
        // Nothing waits after any ending, so no model is asked again for this question.
        let stored = conversations::read(caps.conversations.conversations(), &id()).expect("reads");
        proptest::prop_assert!(!suzatary_conversations::secretary::queue::waits(&suzatary_conversations::secretary::queue::delta(&stored)));
    }
}

/// A model that runs `during` once, after it has written its first answer: as when a `say` lands
/// while a round is still answering. The first `panics` calls panic instead, as a round's task
/// that ends with no close.
struct Disturbed<'a> {
    model: &'a FakeModel,
    during: &'a (dyn Fn() + Sync),
    panics: std::sync::atomic::AtomicUsize,
}

impl<'a> Disturbed<'a> {
    fn after(model: &'a FakeModel, during: &'a (dyn Fn() + Sync)) -> Self {
        Self {
            model,
            during,
            panics: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    fn panicking(model: &'a FakeModel, panics: usize) -> Self {
        Self {
            panics: std::sync::atomic::AtomicUsize::new(panics),
            ..Self::after(model, &|| {})
        }
    }
}

impl Model for Disturbed<'_> {
    fn name(&self) -> String {
        Model::name(self.model)
    }

    fn streamed(
        &self,
        conversation: &Conversation,
        tools: &serde_json::Value,
        _on_delta: &dyn Fn(&str),
        _halt: &Halt,
    ) -> Result<suzatary_conversations::secretary::model::Reply, ModelError> {
        let left = self.panics.load(std::sync::atomic::Ordering::SeqCst);
        if left > 0 {
            self.panics
                .store(left - 1, std::sync::atomic::Ordering::SeqCst);
            panic!("the round's task ends here, with no close");
        }
        let reply = Model::turn(self.model, conversation, tools);
        (self.during)();
        reply
    }
}

/// The question the person says, once, the first time `during` runs.
fn late_question<'a>(caps: &'a Fakes, text: &'a str) -> impl Fn() + Sync + 'a {
    let late = std::sync::atomic::AtomicBool::new(true);
    move || {
        if late.swap(false, std::sync::atomic::Ordering::SeqCst) {
            said(caps, common::now(), text);
        }
    }
}

/// A round of the box's own claim over `model`, whose task may end with no close.
fn round_over(caps: &Fakes, model: &dyn Model) -> std::thread::Result<Option<Closed>> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Round::answer(
            &Rules {
                ask: Ask::Transcript { model },
                journal: &suzatary_base::capability::Nothing,
                system: "you are the secretary",
                verbs: &Subset::ALL,
                run: &|_, _| Ok(serde_json::json!("unused").into()),
                bound: 8,
                sink: &Sink::quiet(&Halt::new()),
                load: LOAD_NOTHING,
                retry: Retry::Allowed,
                confirms: &|_| true,
            },
            &Transcript {
                conversations: caps.conversations.conversations(),
                clock: &caps.clock,
                id: &id(),
            },
        )
        .expect("runs")
    }))
}

fn claimed_by(caps: &Fakes) -> Vec<String> {
    transcript::lines(caps.conversations.conversations(), &id())
        .expect("reads")
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Began { run, .. } => Some(run.as_str().to_owned()),
            _ => None,
        })
        .collect()
}

/// The answer rests on the question without having seen it, so the next round sends it.
#[test]
fn a_question_said_during_the_last_answer_is_still_owed() {
    let caps = asked(
        "round-swallowed",
        [
            r#"{"say": "Friday."}"#,
            r#"{"say": "Yes, the same office."}"#,
        ],
    );
    let during = late_question(&caps, "and is it the same office?");
    let model = Disturbed::after(&caps.model, &during);
    let answered = || round_over(&caps, &model).expect("runs");
    assert_eq!(answered().expect("a round ran").ending, Ending::Answered);
    let owed: Vec<String> = transcript::read(caps.conversations.conversations(), &id())
        .expect("reads")
        .owed()
        .into_iter()
        .filter_map(|(_, said)| match &said.turn {
            Turn::Person { text, .. } => Some(text.clone()),
            Turn::Model { .. } | Turn::Tool { .. } | Turn::Act { .. } | Turn::Erased { .. } => None,
        })
        .collect();
    assert_eq!(owed, ["and is it the same office?"]);
    let state = || {
        transcript::read(caps.conversations.conversations(), &id())
            .expect("reads")
            .state()
    };
    assert_eq!(
        state(),
        ConversationState::Queued,
        "between the first answer and the round the late question starts, the page reads it queued, never idle"
    );
    assert_eq!(
        answered().expect("a second round ran").ending,
        Ending::Answered
    );
    assert_eq!(state(), ConversationState::Idle);
    assert!(
        sent_question(&caps, 1, "and is it the same office?"),
        "the second round sent the late question"
    );
    assert!(owes_nothing(&caps));
}

#[test]
fn a_lost_round_is_retried_once_by_a_new_run() {
    let caps = asked("round-lost-once", [r#"{"say": "Friday."}"#]);
    let model = Disturbed::panicking(&caps.model, 1);
    assert!(
        round_over(&caps, &model).is_err(),
        "the first round's task ended"
    );
    let retried = round_over(&caps, &model)
        .expect("the retry runs")
        .expect("a round ran");
    assert_eq!(retried.ending, Ending::Answered);
    let runs = claimed_by(&caps);
    assert_eq!(runs.len(), 2, "a claim and its retry");
    assert_ne!(runs[0], runs[1], "the retry is a new run");
    assert!(owes_nothing(&caps));
}

/// A question two lost rounds covered is closed by the box, which asks no model and claims it no
/// third time.
#[test]
fn a_question_lost_twice_is_closed_by_the_box() {
    let caps = asked("round-lost-twice", [r#"{"say": "Friday."}"#]);
    let model = Disturbed::panicking(&caps.model, 2);
    assert!(round_over(&caps, &model).is_err());
    assert!(round_over(&caps, &model).is_err());
    let closed = round_over(&caps, &model)
        .expect("the claim step runs")
        .expect("the box closed it");
    assert_eq!(
        closed.ending,
        Ending::Ended {
            why: Why::Unanswered
        }
    );
    assert_eq!(claimed_by(&caps).len(), 2, "no third claim");
    assert!(caps.model.asked().is_empty(), "no model answered");
    assert_eq!(
        last_turn(&caps),
        model_turn("This was not answered in time; ask again.")
    );
    assert!(
        round_over(&caps, &model).expect("runs").is_none(),
        "closed once"
    );
}

/// A question asked longer ago than the bound is never claimed: the box closes it, so Regenerate
/// can ask it again.
#[test]
fn a_question_past_the_bound_is_closed_unclaimed() {
    let caps = asked("round-past-bound", [r#"{"say": "Friday."}"#]);
    caps.clock.set(common::shift(common::now(), 1));
    let closed = round_over(&caps, &caps.model)
        .expect("the claim step runs")
        .expect("the box closed it");
    assert_eq!(
        closed.ending,
        Ending::Ended {
            why: Why::Unanswered
        }
    );
    assert!(claimed_by(&caps).is_empty());
    assert!(caps.model.asked().is_empty());
}

/// A question said while a round runs joins it: the round claims it under its own run before
/// its next ask, and sends it then.
#[test]
fn a_question_said_during_a_round_joins_it_at_its_next_ask() {
    let caps = asked("round-join", [WEATHER, r#"{"say": "Sunny, and yes."}"#]);
    let during = late_question(&caps, "and tomorrow?");
    let closed = round_over(&caps, &Disturbed::after(&caps.model, &during))
        .expect("runs")
        .expect("a round ran");
    assert_eq!(closed.ending, Ending::Answered);
    assert_eq!(closed.round.steps, 2, "one round, asked twice");
    let runs = claimed_by(&caps);
    assert_eq!(runs.len(), 2, "the claim and its join");
    assert_eq!(runs[0], runs[1], "the join is the round's own run");
    assert!(
        sent_question(&caps, 1, "and tomorrow?"),
        "the next ask sent the follow-up"
    );
    assert!(owes_nothing(&caps));
}

/// The bound decides whether a round starts and never what a started round covers.
#[test]
fn an_old_question_beside_a_fresh_one_is_sent_with_it() {
    let caps =
        Fakes::new("round-old-beside-fresh").model(FakeModel::saying([r#"{"say": "Both."}"#]));
    opened(&caps);
    said(
        &caps,
        common::shift(common::now(), -1),
        "is the permit renewed?",
    );
    said(&caps, common::now(), "and the office hours?");
    let answered = round_over(&caps, &caps.model)
        .expect("runs")
        .expect("a round ran");
    assert_eq!(answered.ending, Ending::Answered);
    for question in ["is the permit renewed?", "and the office hours?"] {
        assert!(sent_question(&caps, 0, question), "{question} was sent");
    }
    assert!(
        round_over(&caps, &caps.model).expect("runs").is_none(),
        "nothing is owed"
    );
    assert_eq!(last_turn(&caps), model_turn("Both."));
}

/// The other holder finds the round's run alive and appends nothing, so the first claims again
/// after its own round, before it returns.
#[test]
fn a_question_said_during_another_holder_s_last_ask_is_answered_by_that_holder() {
    let caps = asked(
        "round-two-holders",
        [
            r#"{"say": "Friday."}"#,
            r#"{"say": "Yes, the same office."}"#,
        ],
    );
    let ask_late = late_question(&caps, "and is it the same office?");
    let during = || {
        ask_late();
        let other = caps
            .conversations
            .conversations()
            .runs
            .begin()
            .expect("the other holder's run");
        assert_eq!(
            transcript::claim(
                caps.conversations.conversations(),
                &id(),
                &other.run,
                common::now(),
                Retry::Allowed,
                &|_| true,
                |_| Vec::new(),
            )
            .expect("reads"),
            transcript::Claimed::Nothing,
            "the other holder finds the round's run alive"
        );
    };
    let model = Disturbed::after(&caps.model, &during);
    let answered = answer_by(&caps, &model, &Sink::quiet(&Halt::new()), Holder::Alone);
    assert_eq!(answered.ending, Ending::Answered);
    assert_eq!(answered.rounds, 2, "two rounds, one ask each");
    assert!(
        sent_question(&caps, 1, "and is it the same office?"),
        "the second round sent the late question"
    );
    assert!(owes_nothing(&caps));
}

/// Each call of a round is told to the journal with the counts the model returned, and what it
/// is told holds no words of the call.
#[test]
fn a_call_is_journaled_with_its_counts() {
    let spent = suzatary_base::call_log::TokenUsage {
        prompt_tokens: 11,
        completion_tokens: 22,
        cached_prompt_tokens: 33,
        cache_written_prompt_tokens: 44,
    };
    let caps = Fakes::new("rounds-calls")
        .model(FakeModel::saying([CALLS, r#"{"say": "Done."}"#]).costing(spent));
    opened(&caps);
    assert_eq!(conversed(&caps, "what changed on the rent?"), Ok(Some(2)));
    let calls = caps.journal.calls();
    assert_eq!(calls.len(), 2, "one per call: {calls:?}");
    for (call, step) in calls.iter().zip(1..) {
        assert_eq!(call.conversation.as_deref(), Some("2026-09-02-1"));
        assert_eq!(call.step, Some(step));
        assert_eq!(call.model, "a scripted model");
        assert_eq!(call.usage, Some(spent));
        assert!(call.bytes > 0);
    }
    assert!(
        calls[1].bytes > calls[0].bytes,
        "the second call also holds the first's verbs' answers"
    );
}
