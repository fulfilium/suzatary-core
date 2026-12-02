//! The conversations' laws, over conversations generated as the box writes them: the
//! transcript reads as `Stored::of` over the same lines through the redaction door, the owed
//! register is `queue::delta`, the standing register is the open proposals, none of them depends
//! on the order the objects are handed over in, every line prints and parses back, the Prodrome's
//! own store reads as the one in memory, and two replicas that wrote without seeing each other
//! read the same once each holds the other's objects.

use std::collections::BTreeMap;
use std::path::PathBuf;

use proptest::prelude::*;

use prodrome_data::event::{Actor, Envelope, Hash, canonical, canonical_envelope, parse_event};
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Everything;
use prodrome_store::store::EventStore;

use suzatary_base::conversation_id::ConversationId;
use suzatary_connect::cast::CAST;
use suzatary_conversations::secretary::model::{ToolCall, Turn};
use suzatary_conversations::secretary::outcome;
use suzatary_conversations::secretary::queue;
use suzatary_conversations::secretary::store::{
    Decision, Entry, Line, Namer, Rewind, Stored, Title, Unheld,
};
use suzatary_conversations::secretary::taint::Taint;
use suzatary_inbox::coding;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::proposal::{Draft, Proposal, Reasons};
use suzatary_inbox::secretary::responded::{Done, Responded, Tried};
use suzatary_inbox::secretary::stamp::stamp;
use suzatary_lines::nothing::Counting;
use suzatary_lines::secretary::answer::{Answer, BoxLine};
use suzatary_lines::secretary::line_event::{LineEvent, LineVocabulary};
use suzatary_lines::secretary::line_shape;
use suzatary_lines::secretary::transcript;
use suzatary_lines::secretary::transcript::Transcript;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_memory::secretary::words::Words;
use suzatary_store::store::Reads as _;
use suzatary_store::store::{Prodrome, linearised};
use suzatary_stores::stores::InMemory;

type Memory = suzatary_stores::stores::conversations::InMemory;
type Disk = EventStore<LineEvent, Everything>;

/// Every key the lines written straight to a store were locked under, and where they came from.
static KEYS: std::sync::LazyLock<suzatary_memory::secretary::locked_text::InMemoryKeys> =
    std::sync::LazyLock::new(Default::default);
static ENTROPY: std::sync::LazyLock<Counting> = std::sync::LazyLock::new(Default::default);

/// A key `KEYS` holds, or missing.
fn key(name: &KeyName) -> Words<suzatary_memory::secretary::locked_text::TextKey> {
    use suzatary_store::store::Gets as _;
    KEYS.get(name).ok().flatten().map_or_else(
        || suzatary_memory::secretary::words::Gone::Missing.into(),
        Words::kept,
    )
}

fn by() -> Actor {
    Actor::new("assistant").expect("an actor")
}

fn id() -> ConversationId {
    ConversationId::new("2026-09-30-1").expect("a slug")
}

fn at(n: u32) -> Datetime {
    Datetime::new(2026, 9, 30, 9, n / 60, n % 60, 0).expect("an instant")
}

/// A path nothing is at yet, gone with its directory when dropped.
struct Scratch(
    PathBuf,
    #[expect(dead_code, reason = "held for its drop, which removes the directory")]
    tempfile::TempDir,
);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = tempfile::Builder::new()
            .prefix("suzatary-transcript-")
            .tempdir()
            .expect("a scratch directory");
        Self(dir.path().join(name), dir)
    }
}

/// Line `entry` of conversation `id` as the store keeps it: each slot of its words through the
/// redaction door, as `LineEvent::write` sends them.
fn scrubbed(id: &ConversationId, entry: &Entry<impl std::borrow::Borrow<Turn>>) -> Entry {
    let (shape, words) = line_shape::split(entry).expect("a written kind");
    let words = words
        .expect("a line with its words")
        .iter()
        .map(|words| Words::kept(words.scrubbed().expect("scrubs")))
        .collect();
    line_shape::join(id, shape, entry.at(), words)
}

/// How many bytes the words of `entry` print to, which is most of what a line weighs.
fn weight(entry: &Entry) -> usize {
    line_shape::split(entry)
        .and_then(|(_, words)| words)
        .expect("a line with its words")
        .iter()
        .map(|words| suzatary_memory::secretary::salted_text::Words::print(words).len())
        .sum()
}

fn opened<T>() -> Entry<T> {
    Entry::Opened {
        at: at(0),
        title: suzatary_memory::secretary::words::Words::kept("Morning".to_owned()),
        model: "a-cli/small".to_owned(),
        kind: suzatary_conversations::secretary::store::Kind::Topic,
    }
}

fn said(n: u32, turn: Turn) -> Entry {
    Entry::Said {
        at: at(n),
        turn,
        by: None,
    }
}

/// Line `held` of the conversation, as the box writes it, its keys kept in `KEYS`.
fn event(held: usize, entry: &Entry) -> LineEvent {
    line_of(&id(), held, entry)
}

fn line_of(id: &ConversationId, held: usize, entry: &Entry) -> LineEvent {
    use suzatary_store::store::Doc as _;
    let (line, keys) = LineEvent::older(
        id.clone(),
        by(),
        u32::try_from(held).expect("a count"),
        entry,
        &*ENTROPY,
    )
    .expect("a line");
    for opens in keys {
        KEYS.set(&opens.name(), &opens).expect("kept");
    }
    line
}

/// A store on disk, begun as the box begins one.
fn disk(scratch: &Scratch) -> Disk {
    let store = Disk::new(&scratch.0, Everything);
    store.init("lines").expect("begun");
    store
}

/// One thing the box writes into a conversation; the builder turns each into a line, or skips it
/// where the box would refuse it.
#[derive(Debug, Clone)]
enum Step {
    Person(u8),
    Answer,
    Call,
    Tool { refused: bool, link: bool },
    Act,
    Propose { revise: bool },
    Stop { stored_shape: bool },
    Rewind(bool),
    Scoped,
    Title,
    Review,
    ReviewFailed,
    Coding,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => (0u8..4).prop_map(Step::Person),
        3 => Just(Step::Answer),
        2 => Just(Step::Call),
        2 => (any::<bool>(), any::<bool>()).prop_map(|(refused, link)| Step::Tool { refused, link }),
        1 => Just(Step::Act),
        1 => any::<bool>().prop_map(|revise| Step::Propose { revise }),
        1 => any::<bool>().prop_map(|stored_shape| Step::Stop { stored_shape }),
        3 => any::<bool>().prop_map(Step::Rewind),
        1 => Just(Step::Scoped),
        1 => Just(Step::Title),
        1 => Just(Step::Review),
        1 => Just(Step::ReviewFailed),
        1 => Just(Step::Coding),
    ]
}

/// A conversation's steps, each with the second its line is stamped at: stamps wander, since
/// order is causal and time is data.
fn steps() -> impl Strategy<Value = Vec<(Step, u32)>> {
    proptest::collection::vec((step(), 0u32..3600), 0..60)
}

fn object(n: usize) -> ProposalId {
    ProposalId::new(format!("p{n:032x}")).expect("an id")
}

fn person(n: u8) -> Turn {
    Turn::Person {
        text: ["what changed", "and the flight?", "ok", "ok"][usize::from(n)].to_owned(),
        references: Vec::new(),
        attachments: Vec::new(),
    }
}

/// The lines a script comes to, as the box hands them to the store.
fn conversation(script: &[(Step, u32)]) -> Vec<Entry> {
    let mut lines = vec![opened()];
    let mut proposals = 0usize;
    let mut scopes = 0u32;
    let now =
        |lines: &[Entry]| Stored::of(&id(), lines).expect("the builder writes a conversation");
    for (step, second) in script {
        let at = at(*second);
        let line = match step {
            Step::Person(n) => said(*second, person(*n)),
            Step::Answer => said(
                *second,
                Turn::Model {
                    text: "done".to_owned(),
                    calls: Vec::new(),
                },
            ),
            Step::Call => said(
                *second,
                Turn::Model {
                    text: String::new(),
                    calls: vec![ToolCall {
                        verb: "todo_show".into(),
                        args: [("id".to_owned(), serde_json::json!("permit"))].into(),
                    }],
                },
            ),
            Step::Tool { refused, link } => said(
                *second,
                Turn::Tool {
                    verb: if *refused { "remember" } else { "todo_show" }.into(),
                    answer: if *link {
                        "sign in at https://example.test/login?token=signin-tok&next=/".to_owned()
                    } else {
                        "the permit is due Friday".to_owned()
                    },
                    outcome: if *refused {
                        outcome::Outcome::Refused
                    } else {
                        outcome::Outcome::Answered
                    },
                    files: Vec::new(),
                },
            ),
            Step::Act => said(
                *second,
                Turn::Act {
                    text: format!("{} dismissed a proposal", CAST.owner.name),
                    references: Vec::new(),
                },
            ),
            Step::Propose { revise } => {
                proposals += 1;
                Entry::Proposed {
                    at,
                    object: object(proposals - 1),
                    revises: (*revise && proposals > 1).then(|| proposals - 2),
                }
            }
            Step::Stop { stored_shape } => stopped(&mut lines, *second, *stored_shape),
            Step::Rewind(edit) => {
                let how = if *edit {
                    Rewind::Edit
                } else {
                    Rewind::Regenerate
                };
                let Ok(to) = now(&lines).rewind(how) else {
                    continue;
                };
                Entry::Rewound {
                    to,
                    at,
                    by: CAST.owner.actor.to_owned(),
                }
            }
            Step::Scoped | Step::Title | Step::Review | Step::ReviewFailed => {
                bookkeeping(step, *second, &mut scopes)
            }
            Step::Coding => {
                if proposals == 0 {
                    continue;
                }
                Entry::Coding {
                    at,
                    proposal: proposals - 1,
                    session: coding::Session::Fired {
                        id: "session_1".parse().expect("a session id"),
                        url: "https://claude.ai/code/session_1".parse().expect("a url"),
                        link: "0123456789ab".to_owned().try_into().expect("a link"),
                        at: stamp(at),
                    },
                }
            }
        };
        lines.push(line);
    }
    lines
}

/// A stop's line, or, as stored before a stop closed its question by itself, the stop pushed
/// and then an empty end.
fn stopped(lines: &mut Vec<Entry>, second: u32, stored_shape: bool) -> Entry {
    let stop = Entry::Stopped {
        at: at(second),
        by: CAST.owner.actor.to_owned(),
    };
    if stored_shape {
        lines.push(stop);
        said(
            second,
            Turn::Model {
                text: String::new(),
                calls: Vec::new(),
            },
        )
    } else {
        stop
    }
}

/// The lines the box writes about a conversation rather than in it, which read no other line.
fn bookkeeping(step: &Step, second: u32, scopes: &mut u32) -> Entry {
    let at = at(second);
    match step {
        Step::Scoped => {
            *scopes += 1;
            Entry::Scoped {
                at,
                scope: if scopes.is_multiple_of(2) {
                    suzatary_conversations::secretary::store::Scope::Window
                } else {
                    suzatary_conversations::secretary::store::Scope::Transcript
                },
            }
        }
        Step::Title => Entry::Titled {
            at,
            title: suzatary_memory::secretary::words::Words::kept(
                Title::new(format!("Topic {second}")).expect("a title"),
            ),
            by: Namer::Person {
                actor: CAST.owner.actor.to_owned(),
            },
        },
        Step::Review => Entry::Reviewed {
            at,
            chain: "life".to_owned(),
            batch: format!("{second:064x}"),
            decision: Decision::Held,
            why: suzatary_memory::secretary::words::Words::kept("about money".to_owned()),
        },
        Step::ReviewFailed => Entry::ReviewFailed {
            at,
            reason: suzatary_memory::secretary::words::Words::kept(
                "the model was unreachable".to_owned(),
            ),
            standing: 1,
        },
        _ => unreachable!("a step that reads the conversation"),
    }
}

/// The inbox holding every proposal a conversation made, each answered as `answers` says, but
/// with no asking for a proposal `dropped` marks: its record not held, or answered and never
/// asked where it has an answer.
fn inbox_of(proposals: usize, answers: &[u8], dropped: &[bool]) -> inbox::Fold {
    let owner = Actor::new(CAST.owner.actor).expect("an actor");
    let at = Datetime::new(2026, 9, 30, 9, 0, 0, 0).expect("an instant");
    let events = (0..proposals).flat_map(|n| {
        let asked = inbox::Asked {
            proposer: suzatary_inbox::secretary::proposer::Proposer::Secretary,
            proposal: Proposal::Email(Draft {
                account: CAST.owner.email.to_owned(),
                to: vec![CAST.counsel.email.to_owned()],
                cc: Vec::new(),
                subject: format!("proposal {n}"),
                body: "Sending the documents today.".to_owned(),
                attachments: Vec::new(),
            }),
            reasons: Reasons::new(
                "he asked",
                vec!["mail:abcdef012345".parse().expect("a ref")],
            )
            .expect("reasons"),
            asked: format!("proposal:{}/{n}", id()).parse().expect("a ref"),
            price: inbox::Price::unpriced(),
        };
        let record = InboxEvent {
            proposal: object(n),
            at,
            actor: Actor::new("assistant").expect("an actor"),
            said: Said::Asked(Box::new(asked)),
        };
        let response = match answers.get(n).copied().unwrap_or(0) % 5 {
            0 => None,
            1 => Some(Responded::Done(Done::Sent {
                recipients: vec![CAST.counsel.email.to_owned()],
                message_id: format!("<{n}@box>"),
            })),
            2 => Some(Responded::Dismissed {
                reason: "not now".to_owned(),
            }),
            3 => Some(Responded::Tried {
                attempt: 1,
                tried: Tried::NotSent {
                    reason: "refused".to_owned(),
                },
            }),
            _ => Some(Responded::Done(Done::MayHaveGone {
                reason: "no answer".to_owned(),
            })),
        };
        let asking = (!dropped.get(n).copied().unwrap_or(false)).then_some(record);
        asking
            .into_iter()
            .chain(response.map(|response| InboxEvent {
                proposal: object(n),
                at,
                actor: owner.clone(),
                said: Said::Responded(response),
            }))
    });
    inbox::Fold::of_chain(&events.collect::<Vec<_>>())
}

/// The lines through the door: what the store holds and what `Stored::of` is asked about.
fn through_the_door(lines: &[Entry]) -> Vec<Entry> {
    lines.iter().map(|line| scrubbed(&id(), line)).collect()
}

/// The lines written into a fresh store, one push each, and read back.
fn written(lines: &[Entry]) -> (Memory, std::sync::Arc<Transcript>) {
    let memory = Memory::default();
    assert_eq!(lines[0], opened(), "a conversation opens with its opening");
    transcript::start(memory.conversations(), &id(), &opened()).expect("started");
    for line in &lines[1..] {
        transcript::push_older(memory.conversations(), &id(), line).expect("pushed");
    }
    let read = transcript::read(memory.conversations(), &id()).expect("read");
    (memory, read)
}

/// Every line of `read` as the next line of a store on disk: each one's deps the frontier.
fn on_disk(store: &Disk, lines: &[Entry], from: usize) -> Vec<Hash> {
    lines
        .iter()
        .enumerate()
        .map(|(n, line)| store.append(event(from + n, line)).expect("appended"))
        .collect()
}

fn objects_of(store: &Disk) -> Vec<(Hash, Envelope<LineEvent>)> {
    linearised(store).expect("linearised")
}

/// Hand every object `from` holds to `to`, as a replica adopts.
fn adopt(to: &Disk, from: &Disk) {
    let prints: BTreeMap<Hash, String> = objects_of(from)
        .iter()
        .map(|(name, object)| (name.clone(), canonical_envelope(object)))
        .collect();
    for tip in from.tips().expect("tips") {
        to.adopt_objects(&prints, &tip, prodrome_data::husk::Sender::Stranger)
            .expect("adopted");
    }
}

/// A conversation whose lines do not fold is a finding of `transcript::findings` by name, beside
/// the store's own (which rehashes objects and never folds them), and the others still read.
#[test]
fn a_conversation_that_does_not_fold_is_a_finding() {
    let memory = Memory::default();
    let said = Entry::Said {
        at: at(1),
        turn: Turn::Person {
            text: "what is due".to_owned(),
            references: Vec::new(),
            attachments: Vec::new(),
        },
        by: None,
    };
    // A said line with no opening line before it: every conversation this program writes opens.
    memory.lines.append(event(0, &said)).expect("appended");
    let inbox = InMemory::<suzatary_inbox::secretary::inbox_event::InboxEvent>::default();
    assert_eq!(
        transcript::findings(&memory.lines, &inbox),
        vec![format!(
            "conversation {} does not read: {} has no opening line — a conversation starts with one",
            id(),
            id()
        )]
    );
}

/// One thing written into a conversation the box answers through claims.
#[derive(Debug, Clone, Copy)]
enum RoundStep {
    /// A person's question.
    Ask,
    /// An act line: the owner's (a dismissal), which wakes a model, or the box's, which rides
    /// along.
    Act { owners: bool },
    /// A claim step with a run of its own.
    Claim,
    /// The open round's join.
    Join,
    /// The open round's model asks for a call.
    Call,
    /// The open round's model answers, which closes it.
    Answer,
    /// The owner's stop.
    Stop,
}

fn rounds() -> impl Strategy<Value = Vec<RoundStep>> {
    proptest::collection::vec(
        prop_oneof![
            4 => Just(RoundStep::Ask),
            2 => any::<bool>().prop_map(|owners| RoundStep::Act { owners }),
            3 => Just(RoundStep::Claim),
            2 => Just(RoundStep::Join),
            2 => Just(RoundStep::Call),
            3 => Just(RoundStep::Answer),
            1 => Just(RoundStep::Stop),
        ],
        0..40,
    )
}

/// What a script of rounds leaves, by turn index, read from what each step meant and never from
/// where a line stands.
#[derive(Debug, Default)]
struct Rounds {
    /// Each request no round covers yet, and whether it wakes a model.
    queued: Vec<(usize, bool)>,
    /// What the open round covers and the answers it wrote, if one is open.
    open: Option<Vec<usize>>,
}

impl Rounds {
    fn state(&self) -> suzatary_conversations::secretary::store::ConversationState {
        use suzatary_conversations::secretary::store::ConversationState;
        if self.open.is_some() {
            ConversationState::Thinking
        } else if self.queued.iter().any(|(_, wakes)| *wakes) {
            ConversationState::Queued
        } else {
            ConversationState::Idle
        }
    }
}

/// An act line at `second`: the owner's, stamped by the gate, or the box's.
fn act(second: u32, owners: bool) -> Entry {
    use suzatary_inbox::secretary::stamp::{Speaker, Stamp};
    Entry::Said {
        at: at(second),
        turn: Turn::Act {
            text: format!("{} dismissed a proposal", CAST.owner.name),
            references: Vec::new(),
        },
        by: owners.then(|| {
            Stamp::Actor(Speaker::at(
                CAST.owner.actor,
                suzatary_signatures::signatures::Seat::Operator,
            ))
        }),
    }
}

/// A model's turn at `second`: one asking for a call, or an answer, which closes its round; it
/// carries nothing from outside.
fn answer(second: u32, calling: bool) -> BoxLine {
    let calls = if calling {
        vec![ToolCall {
            verb: "todo_show".into(),
            args: [("id".to_owned(), serde_json::json!("permit"))].into(),
        }]
    } else {
        Vec::new()
    };
    BoxLine::Answer(Answer::replied(
        at(second),
        if calling { "" } else { "done" }.to_owned(),
        calls,
        Taint::Clean,
    ))
}

/// Every step of `script` written as the box writes it, through the claim, the join and the
/// pushes of an open round, and the model of the rounds it comes to.
fn answered_by_rounds(script: &[RoundStep]) -> (std::sync::Arc<Transcript>, Rounds) {
    use suzatary_lines::secretary::run::Runs as _;
    let memory = Memory::default();
    let store = memory.conversations();
    transcript::start(store, &id(), &opened()).expect("started");
    // Every claim is made at the hour's last second, so every request is still within reach.
    let now = at(3599);
    let mut model = Rounds::default();
    let mut turns = 0usize;
    let mut run = None;
    for (n, step) in script.iter().enumerate() {
        let second = u32::try_from(n).expect("a count");
        match step {
            RoundStep::Ask => {
                transcript::push_older(store, &id(), &said(second, person(0))).expect("pushed");
                model.queued.push((turns, true));
                turns += 1;
            }
            RoundStep::Act { owners } => {
                transcript::push_older(store, &id(), &act(second, *owners)).expect("pushed");
                model.queued.push((turns, *owners));
                turns += 1;
            }
            RoundStep::Claim => {
                if model.open.is_some() {
                    continue;
                }
                let fresh = memory.runs.begin().expect("a run").run;
                let claimed = transcript::claim(
                    store,
                    &id(),
                    &fresh,
                    now,
                    transcript::Retry::Allowed,
                    &|_| true,
                    |_| panic!("every request is within reach"),
                )
                .expect("claims");
                let wakes = model.queued.iter().any(|(_, wakes)| *wakes);
                assert_eq!(
                    claimed,
                    if wakes {
                        transcript::Claimed::Began
                    } else {
                        transcript::Claimed::Nothing
                    },
                    "a claim begins a round exactly when a request that wakes a model is queued"
                );
                if wakes {
                    model.open = Some(model.queued.drain(..).map(|(turn, _)| turn).collect());
                    run = Some(fresh);
                }
            }
            RoundStep::Join => {
                let (Some(open), Some(run)) = (&mut model.open, &run) else {
                    continue;
                };
                transcript::join(store, &id(), run, now, &|_| true).expect("joins");
                open.extend(model.queued.drain(..).map(|(turn, _)| turn));
            }
            RoundStep::Call | RoundStep::Answer => {
                let (Some(open), Some(running)) = (&mut model.open, &run) else {
                    continue;
                };
                let calling = matches!(step, RoundStep::Call);
                let written =
                    transcript::push_open(store, &id(), running, &[answer(second, calling)])
                        .expect("pushed");
                assert_eq!(written, transcript::Answering::Written, "the round is open");
                if matches!(step, RoundStep::Answer) {
                    model.open = None;
                    run = None;
                } else {
                    open.push(turns);
                }
                turns += 1;
            }
            RoundStep::Stop => {
                let stop = Entry::Stopped {
                    at: at(second),
                    by: CAST.owner.actor.to_owned(),
                };
                transcript::push_older(store, &id(), &stop).expect("pushed");
                model = Rounds::default();
                run = None;
                turns += 1;
            }
        }
    }
    (transcript::read(store, &id()).expect("read"), model)
}

proptest! {
    /// A line is its shape and its words: joining what `split` takes apart, every slot kept,
    /// gives the line back, and a slot gone joins as words gone, never as the line.
    #[test]
    fn split_and_join_are_a_lawful_pair(script in steps(), gone in any::<prop::sample::Index>()) {
        use suzatary_lines::secretary::line_shape::{join, split};
        use suzatary_memory::secretary::words::{Gone, Words};
        for entry in through_the_door(&conversation(&script)) {
            let (shape, words) = split(&entry).expect("a written kind");
            let words = words.expect("a line the box writes holds its words");
            prop_assert_eq!(words.len(), shape.slots());
            let kept: Vec<_> = words.iter().cloned().map(Words::kept).collect();
            prop_assert_eq!(join(&id(), shape.clone(), entry.at(), kept.clone()), entry.clone());
            if !kept.is_empty() {
                let mut lost = kept;
                let at = gone.index(lost.len());
                lost[at] = Gone::Missing.into();
                let read = join(&id(), shape.clone(), entry.at(), lost);
                prop_assert_ne!(&read, &entry);
                prop_assert_eq!(split(&read).map(|(shape, _)| shape), Some(shape.clone()));
            }
        }
    }

    /// The transcript register is the file's fold through the door: `Stored::of` over the same
    /// lines, scrubbed, each turn weighing its stored line's bytes rather than its words and
    /// carrying what its line stores.
    #[test]
    fn the_transcript_reads_as_the_file(script in steps()) {
        let lines = conversation(&script);
        let (_, read) = written(&lines);
        let door = through_the_door(&lines);
        prop_assert_eq!(read.entries(), door.clone());
        let weights: Vec<usize> = read
            .stored()
            .turns
            .iter()
            .enumerate()
            .map(|(turn, _)| read.line_of(turn).map_or(0, |line| read.lines()[line].line.weight()))
            .collect();
        let carries: Vec<Option<suzatary_conversations::secretary::taint::Taint>> = (0..read
            .stored()
            .turns
            .len())
            .map(|turn| read.line_of(turn).and_then(|line| read.lines()[line].line.carries()))
            .collect();
        let mut weighed = door.iter();
        let mut folded = Stored::of(&id(), &door[..1]).expect("opens");
        weighed.next();
        let mut turn = 0;
        for entry in weighed {
            let turns = folded.turns.len();
            let weight = suzatary_conversations::secretary::store::Folded::bare(entry).weight;
            let said = suzatary_conversations::secretary::store::Said::of(entry).is_some();
            let weight = if said {
                weights.get(turn).copied().unwrap_or(weight)
            } else {
                weight
            };
            folded
                .fold_read(suzatary_conversations::secretary::store::Folded {
                    entry,
                    aside: Vec::new(),
                    weight,
                    carries: carries.get(turn).copied().flatten().filter(|_| said),
                })
                .expect("folds");
            turn += folded.turns.len() - turns;
        }
        prop_assert_eq!(read.stored(), &folded);
    }

    /// THE OUTLINE LAW: the rounds the skeleton's nodes fold to, by each line's step, are the
    /// rounds of the conversation read whole, whatever was erased or sealed again, and a
    /// conversation whose lines are none (a rewind past its end, a session for a proposal never
    /// made) is refused for the same reason.
    #[test]
    fn the_skeleton_outlines_a_conversation_as_its_reading_does(
        script in steps(),
        broken in 0u8..3,
        order in any::<prop::sample::Index>(),
        erased in proptest::option::of(any::<prop::sample::Index>()),
        stale in any::<bool>(),
    ) {
        use suzatary_lines::secretary::outline;
        use suzatary_lines::secretary::outlines::{Outlines, Parsed};
        use suzatary_store::store::Doc as _;
        use suzatary_store::store::Prodrome as _;
        let lines = conversation(&script);
        let (memory, _) = written(&lines);
        // A turn sealed under rules from before lines recorded them, and sealed again under the current ones.
        if stale {
            let read = transcript::read(memory.conversations(), &id()).expect("read");
            let (line, keys) = LineEvent::written_under(
                &suzatary_memory::secretary::scrubbed_under::ScrubbedUnder::Unversioned,
                id(),
                by(),
                u32::try_from(read.lines().len()).expect("a count"),
                &said(3597, person(0)),
                &memory.entropy,
            )
            .expect("a line");
            for key in &keys {
                memory.keys.set(&key.name(), key).expect("kept");
            }
            memory.lines.append(line).expect("appended");
            let resealed = suzatary_lines::secretary::rescrub::reseal(memory.conversations(), at(3597)).expect("resealed");
            prop_assert!(resealed > 0, "the stale turn is sealed again");
        }
        // The words of one line erased, each slot named by its first key: never a reseal's.
        if let Some(which) = erased {
            let read = transcript::read(memory.conversations(), &id()).expect("read");
            let slots: Vec<&LineEvent> = read
                .lines()
                .iter()
                .map(|written| &written.line)
                .filter(|line| !matches!(line.shape(), suzatary_lines::secretary::line_shape::LineShape::Resealed { .. }))
                .collect();
            let keys: std::collections::BTreeSet<KeyName> = slots[which.index(slots.len())].keys().cloned().collect();
            if !keys.is_empty() {
                let by = suzatary_memory::secretary::erasure::Erasure::Asked { by: Actor::new("ada").expect("a name") };
                transcript::erase(memory.conversations(), &id(), keys, by, at(3598)).expect("erased");
            }
        }
        let file = transcript::read(memory.conversations(), &id()).expect("read").stored().clone();
        let past = match broken {
            0 => None,
            1 => Some(Entry::Rewound { to: file.turns.len() + 1, at: at(3599), by: CAST.owner.actor.to_owned() }),
            _ => Some(Entry::Coding {
                at: at(3599),
                proposal: file.proposals.len(),
                session: coding::Session::Fired {
                    id: "session_1".parse().expect("a session id"),
                    url: "https://claude.ai/code/session_1".parse().expect("a url"),
                    link: "0123456789ab".to_owned().try_into().expect("a link"),
                    at: stamp(at(3599)),
                },
            }),
        };
        if let Some(entry) = &past {
            memory.lines.append(line_of(&id(), lines.len(), entry)).expect("appended");
        }
        let mut nodes: Vec<Parsed> = memory
            .lines
            .objects()
            .expect("objects")
            .iter()
            .map(|(name, object)| {
                let sent = serde_json::to_string(&suzatary_api::routes::skeleton_node(name, object)).expect("prints");
                Parsed::of(serde_json::from_str(&sent).expect("reads back")).expect("a node")
            })
            .collect();
        let turn = order.index(nodes.len());
        nodes.rotate_left(turn);
        let mut held = Outlines::default();
        held.hold(nodes, &[]);
        let read: Vec<_> = held
            .outlines()
            .map(|(id, outline)| (id.clone(), outline.as_ref().map(outline::Rounds::openings).map_err(Clone::clone)))
            .collect();
        let whole: Vec<_> = transcript::each(memory.conversations())
            .expect("reads")
            .into_iter()
            .map(|(id, read)| (id, read.map(|read| outline::of_stored(read.stored()))))
            .collect();
        prop_assert_eq!(read, whole);
    }

    /// THE OWED LAW OVER ROUNDS: in a conversation the box answers through claims (a claim, its
    /// joins, its answers pushed while it is open, a person's and the owner's turns between them,
    /// a stop), the owed register is what this script left unanswered, read by a model of the
    /// rounds that knows nothing of position: a request is owed until a round that covered it
    /// closes or a stop rests on it, and a round's own answers until it closes. So a question said
    /// after a round's last join and before its closing reply stays owed, and the state reads it.
    #[test]
    fn owed_is_the_queue(script in rounds()) {
        let (read, model) = answered_by_rounds(&script);
        let owed: Vec<usize> = read.owed().into_iter().map(|(turn, _)| turn).collect();
        let mut expected: Vec<usize> = model.queued.iter().map(|(turn, _)| *turn).chain(model.open.iter().flatten().copied()).collect();
        expected.sort_unstable();
        prop_assert_eq!(owed, expected, "{:?}", script);
        let queued: Vec<usize> = read.queued().into_iter().collect();
        prop_assert_eq!(queued, model.queued.iter().map(|(turn, _)| *turn).collect::<Vec<_>>());
        prop_assert_eq!(read.state(), model.state());
    }

    /// With no claim written, every close settles everything beneath it, as before claims: the
    /// owed register is then every turn `queue::delta` would send, and nothing else.
    #[test]
    fn without_claims_owed_is_the_positional_queue(script in steps()) {
        let lines = conversation(&script);
        let (_, read) = written(&lines);
        let file = Stored::of(&id(), &through_the_door(&lines)).expect("folds");
        let owed: Vec<_> = read.owed().into_iter().map(|(turn, said)| (turn, said.clone())).collect();
        let queued: Vec<_> = queue::delta(&file).into_iter().map(|(turn, said)| (turn, said.clone())).collect();
        prop_assert_eq!(owed, queued);
    }

    /// THE OWED LAW, by descent: a live turn is owed exactly while no live answer with no calls
    /// and no live stop rests on it or is it. So a stop closes its question in its own one write,
    /// and no reading after that write can call the question owed again.
    #[test]
    fn owed_is_what_no_answer_and_no_stop_rests_on(script in steps()) {
        let lines = conversation(&script);
        let (_, read) = written(&lines);
        let stored = read.stored();
        // The turns' lines, as `Transcript::of` places them: every said line and every stop.
        let turn_lines: Vec<usize> = read
            .entries()
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, entry)| matches!(entry, Entry::Said { .. } | Entry::Stopped { .. }))
            .map(|(at, _)| at)
            .collect();
        let rests_on = |later: usize, earlier: usize| {
            later == earlier || read.beneath(turn_lines[later]).contains(&turn_lines[earlier])
        };
        let closing = |turn: usize| {
            let closes = match &stored.turns[turn].turn {
                Turn::Model { calls, .. } => calls.is_empty(),
                Turn::Act { .. } => stored.stops.contains(&turn),
                Turn::Person { .. } | Turn::Tool { .. } | Turn::Erased { .. } => false,
            };
            stored.is_live(turn) && closes
        };
        let expected: Vec<usize> = stored
            .live()
            .into_iter()
            .map(|(turn, _)| turn)
            .filter(|&turn| !(0..stored.turns.len()).any(|c| closing(c) && rests_on(c, turn)))
            .collect();
        let owed: Vec<usize> = read.owed().into_iter().map(|(turn, _)| turn).collect();
        prop_assert_eq!(owed, expected);
    }

    /// THE LINES LAW: with any subset of the inbox's askings removed, the lines are the
    /// conversation's proposals, one each, in order; a line is unplaced exactly when its asking
    /// is missing, as answered-and-never-asked where it has an answer and as not held where it has
    /// none; and every placed line reads as it does against the whole inbox.
    #[test]
    fn the_lines_are_the_proposals_each_placed_or_named(
        script in steps(),
        answers in proptest::collection::vec(any::<u8>(), 0..60),
        dropped in proptest::collection::vec(any::<bool>(), 0..60),
    ) {
        let lines = conversation(&script);
        let file = Stored::of(&id(), &through_the_door(&lines)).expect("folds");
        let proposals = file.proposals.len();
        let whole = file.lines(&inbox_of(proposals, &answers, &[]));
        let read = file.lines(&inbox_of(proposals, &answers, &dropped));
        let askings: Vec<_> = read.iter().map(|line| line.asking().clone()).collect();
        prop_assert_eq!(&askings, &file.proposals);
        for (n, (line, all)) in read.iter().zip(whole.iter()).enumerate() {
            let missing = dropped.get(n).copied().unwrap_or(false);
            // The whole inbox's names differ, since a missing asking moves every later seal.
            let seen = |standing: &suzatary_conversations::secretary::store::Standing| {
                (
                    standing.object.id.clone(),
                    standing.object.asked.clone(),
                    standing.object.reading.shown().map(|answer| answer.response.clone()),
                )
            };
            match (line, all) {
                (Line::Unplaced(unplaced), _) => {
                    prop_assert!(missing);
                    let answered = answers.get(n).copied().unwrap_or(0) % 5 != 0;
                    prop_assert_eq!(
                        unplaced.why,
                        if answered { Unheld::Unasked } else { Unheld::NotHeld }
                    );
                }
                (Line::Placed(standing), Line::Placed(whole)) => {
                    prop_assert!(!missing);
                    prop_assert_eq!(seen(standing.as_ref()), seen(whole.as_ref()));
                }
                (Line::Placed(_), Line::Unplaced(_)) => {
                    prop_assert!(false, "the whole inbox places every line");
                }
            }
        }
    }

    /// Where a proposal line stands does not depend on its words: read with every key missing,
    /// the lines name the unplaced ones a reading that opens every word names, so what waits
    /// (`GET /api/waiting`) reads the same whatever keys an erasure destroyed.
    #[test]
    fn the_unplaced_lines_read_by_shape_are_those_read_whole(
        script in steps(),
        answers in proptest::collection::vec(any::<u8>(), 0..60),
        dropped in proptest::collection::vec(any::<bool>(), 0..60),
    ) {
        let lines = conversation(&script);
        let (memory, read) = written(&lines);
        let whole = read.stored();
        let inbox = inbox_of(whole.proposals.len(), &answers, &dropped);
        let missing = |_: &KeyName| -> Words<suzatary_memory::secretary::locked_text::TextKey> {
            suzatary_memory::secretary::words::Gone::Missing.into()
        };
        let shaped = transcript::transcripts(&memory.lines.nodes().expect("nodes"), &missing)
            .expect("reads by shape");
        let by_shape = shaped.get(&id()).expect("the conversation").stored();
        prop_assert_eq!(
            suzatary_topics::secretary::readings::unplaced(&by_shape.lines(&inbox)),
            suzatary_topics::secretary::readings::unplaced(&whole.lines(&inbox))
        );
    }

    /// Nothing read depends on the order the objects are handed over in.
    #[test]
    fn the_reading_ignores_the_order_objects_arrive_in(script in steps(), seed in any::<u64>()) {
        let lines = conversation(&script);
        let (memory, read) = written(&lines);
        let mut objects = memory.lines.objects().expect("objects");
        let mut state = seed | 1;
        for at in (1..objects.len()).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            objects.swap(at, usize::try_from(state % (at as u64 + 1)).expect("an index"));
        }
        let all = transcript::of_objects(objects, &|name: &suzatary_memory::secretary::locked_text::KeyName| memory.conversations().reads().key(name)).expect("reads");
        prop_assert_eq!(all.get(&id()), Some(&*read));
    }

    /// Every line prints and parses back to itself, so the store's bytes are its reading.
    #[test]
    fn every_line_prints_and_parses_back(script in steps()) {
        let lines = conversation(&script);
        for (held, line) in lines.iter().enumerate() {
            let event = event(held, line);
            let printed = canonical(&event);
            prop_assert_eq!(parse_event::<LineEvent>(&LineVocabulary, &printed).expect("parses"), event);
        }
    }

    /// No stored line holds its words: neither a credential nor any word a turn, a title or a
    /// review said is in an object, and each opens again through its keys.
    #[test]
    fn a_stored_line_holds_no_words(script in steps()) {
        let lines = conversation(&script);
        let (memory, read) = written(&lines);
        for (_, object) in memory.lines.objects().expect("objects") {
            let print = canonical_envelope(&object);
            for words in ["signin-tok", "sign in", "permit is due", "what changed", "flight", "Morning", "Topic ", "about money", "unreachable", "dismissed a proposal"] {
                prop_assert!(!print.contains(words), "{} in {}", words, print);
            }
        }
        prop_assert_eq!(read.entries(), through_the_door(&lines));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// The Prodrome's own store, a `Genesis` and then a `Change` per line, reads as the store in
    /// memory and verifies clean.
    #[test]
    fn the_prodrome_store_reads_as_memory(script in steps()) {
        let lines = conversation(&script);
        let (_, read) = written(&lines);
        let scratch = Scratch::new("fidelity");
        let store = disk(&scratch);
        on_disk(&store, &lines, 0);
        let all = transcript::of_objects(objects_of(&store), &key).expect("reads");
        prop_assert_eq!(all[&id()].stored(), read.stored());
        prop_assert!(store.verify().is_empty(), "{:?}", store.verify());
    }

    /// Two replicas share a prefix, each writes lines the other does not see, and each adopts the
    /// other's objects in either order: both read the same, every line of both is there, and
    /// each replica's own lines keep their order. The convergence is the history's (a set of
    /// objects), never the order they arrived in.
    #[test]
    fn two_replicas_converge_whatever_order_lines_arrive_in(
        script in steps(),
        split in 0usize..60,
        mine in 1usize..6,
        theirs in 1usize..6,
    ) {
        let lines = conversation(&script);
        let shared = 1 + split % lines.len();
        let (one, two) = (Scratch::new("one"), Scratch::new("two"));
        let (a, b) = (disk(&one), Disk::new(&two.0, Everything));
        on_disk(&a, &lines[..shared], 0);
        adopt(&b, &a);
        let ask = |n: usize, who: &str| said(
            u32::try_from(n).expect("a second"),
            Turn::Person {
                text: format!("{who} {n}"),
                references: Vec::new(),
                attachments: Vec::new(),
            },
        );
        let a_lines: Vec<Entry> = (0..mine).map(|n| ask(n, "phone")).collect();
        let b_lines: Vec<Entry> = (0..theirs).map(|n| ask(n, "laptop")).collect();
        on_disk(&a, &a_lines, shared);
        on_disk(&b, &b_lines, shared);
        adopt(&a, &b);
        adopt(&b, &a);
        let read_a = transcript::of_objects(objects_of(&a), &key).expect("reads");
        let read_b = transcript::of_objects(objects_of(&b), &key).expect("reads");
        prop_assert_eq!(&read_a, &read_b);
        let entries = read_a[&id()].entries();
        prop_assert_eq!(entries.len(), shared + mine + theirs);
        for own in [&a_lines, &b_lines] {
            let at: Vec<usize> = own
                .iter()
                .map(|line| entries.iter().position(|entry| entry == line).expect("held"))
                .collect();
            prop_assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{:?}", at);
        }
        prop_assert!(a.verify().is_empty() && b.verify().is_empty());
    }
}

/// Two phones ask without seeing each other and the answer rests on one question: the other is
/// still owed, though the order puts it before the answer, where the queue would call it read.
#[test]
fn a_question_the_answer_did_not_see_stays_owed() {
    let (one, two) = (Scratch::new("seen"), Scratch::new("unseen"));
    let (a, b) = (disk(&one), Disk::new(&two.0, Everything));
    on_disk(&a, &[opened()], 0);
    adopt(&b, &a);
    let ask = |second: u32, text: &str| {
        said(
            second,
            Turn::Person {
                text: text.to_owned(),
                references: Vec::new(),
                attachments: Vec::new(),
            },
        )
    };
    on_disk(&a, &[ask(2, "seen")], 1);
    on_disk(&b, &[ask(1, "unseen")], 1);
    on_disk(
        &a,
        &[said(
            3,
            Turn::Model {
                text: "answered".to_owned(),
                calls: Vec::new(),
            },
        )],
        2,
    );
    adopt(&a, &b);
    let all = transcript::of_objects(objects_of(&a), &key).expect("reads");
    let read = &all[&id()];
    assert_eq!(
        read.entries()[1],
        ask(1, "unseen"),
        "of two lines nothing orders, the earlier stamp first"
    );
    assert!(queue::delta(read.stored()).is_empty());
    let owed: Vec<usize> = read.owed().iter().map(|(turn, _)| *turn).collect();
    assert_eq!(owed, [0], "the unseen question");
}

/// A stop closes what it rests on and nothing else, however a replica receives the lines: the
/// question it stopped is not owed on either side, and one a second phone asked without seeing
/// the stop stays owed on both, whichever replica adopts the other.
#[test]
fn a_stop_closes_what_it_saw_on_every_replica() {
    let (one, two) = (Scratch::new("stopper"), Scratch::new("asker"));
    let (a, b) = (disk(&one), Disk::new(&two.0, Everything));
    let ask = |second: u32, text: &str| {
        said(
            second,
            Turn::Person {
                text: text.to_owned(),
                references: Vec::new(),
                attachments: Vec::new(),
            },
        )
    };
    on_disk(&a, &[opened(), ask(1, "read every thread")], 0);
    adopt(&b, &a);
    on_disk(
        &a,
        &[Entry::Stopped {
            at: at(3),
            by: CAST.owner.actor.to_owned(),
        }],
        2,
    );
    on_disk(&b, &[ask(2, "and the flight?")], 2);
    let owed_on = |store: &Disk| -> Vec<String> {
        let all = transcript::of_objects(objects_of(store), &key).expect("reads");
        all[&id()]
            .owed()
            .into_iter()
            .filter_map(|(_, said)| match &said.turn {
                Turn::Person { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    assert!(owed_on(&a).is_empty(), "the stopped question is closed");
    adopt(&a, &b);
    adopt(&b, &a);
    assert_eq!(owed_on(&a), ["and the flight?"]);
    assert_eq!(owed_on(&b), owed_on(&a), "both replicas read the same");
}

/// The live files' shape, measured on the box: a median line of 700 bytes, the 99th percentile
/// 59 KB, the largest 196 KB.
const MEDIAN: f64 = 700.0;
const P99: f64 = 59_000.0;
const LARGEST: usize = 196_000;

/// `n` line sizes at the quantiles of the log-normal through the median and the 99th
/// percentile, capped at the largest, the largest once at least, shuffled from a fixed seed.
fn sizes(n: usize) -> Vec<usize> {
    let sigma = (P99 / MEDIAN).ln() / normal_quantile(0.99);
    let count = f64::from(u32::try_from(n).expect("a count"));
    let mut sizes: Vec<usize> = (0..n)
        .map(|at| {
            let p = (f64::from(u32::try_from(at).expect("a count")) + 0.5) / count;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let size = (MEDIAN * (sigma * normal_quantile(p)).exp()) as usize;
            size.clamp(16, LARGEST)
        })
        .collect();
    if let Some(largest) = sizes.last_mut() {
        *largest = LARGEST;
    }
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    for at in (1..sizes.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let other = usize::try_from(state % u64::try_from(at + 1).expect("a count")).expect("fits");
        sizes.swap(at, other);
    }
    sizes
}

/// The standard normal's quantile, to four places (Abramowitz and Stegun 26.2.23).
fn normal_quantile(p: f64) -> f64 {
    let tail = |q: f64| {
        let t = (-2.0 * q.ln()).sqrt();
        t - (2.515_517 + 0.802_853 * t + 0.010_328 * t * t)
            / (1.0 + 1.432_788 * t + 0.189_269 * t * t + 0.001_308 * t * t * t)
    };
    if p < 0.5 { -tail(p) } else { tail(1.0 - p) }
}

/// Prose of about `size` bytes, a sign-in link now and then.
fn prose(size: usize, n: usize) -> String {
    const WORDS: [&str; 8] = [
        "permit",
        "the",
        "renewal",
        "office",
        "Friday",
        "documents",
        "and",
        "sent",
    ];
    let mut text = String::with_capacity(size + 64);
    if n.is_multiple_of(50) {
        text.push_str("https://example.test/login?token=s3cret&next=/ ");
    }
    let mut at = n;
    while text.len() < size {
        text.push_str(WORDS[at % WORDS.len()]);
        text.push(' ');
        at = at.wrapping_mul(31).wrapping_add(7);
    }
    text
}

/// A conversation of the live shape: rounds of a question, a call, a verb's answer and an answer,
/// each line its drawn size as the file would hold it.
fn live_shaped(lines: usize) -> Vec<Entry> {
    let mut entries = vec![opened()];
    for (n, size) in sizes(lines - 1).into_iter().enumerate() {
        let line = |text: String| {
            let turn = match n % 4 {
                0 => Turn::Person {
                    text,
                    references: Vec::new(),
                    attachments: Vec::new(),
                },
                1 => Turn::Model {
                    text,
                    calls: vec![ToolCall {
                        verb: "mail_search".into(),
                        args: [("q".to_owned(), serde_json::json!("permit"))].into(),
                    }],
                },
                2 => Turn::Tool {
                    verb: "mail_search".into(),
                    answer: text,
                    outcome: outcome::Outcome::Answered,
                    files: Vec::new(),
                },
                _ => Turn::Model {
                    text,
                    calls: Vec::new(),
                },
            };
            said(u32::try_from(n).expect("a second"), turn)
        };
        let around = weight(&line(String::new()));
        entries.push(line(prose(size.saturating_sub(around).max(16), n)));
    }
    entries
}

fn timed<T>(what: &str, work: impl FnOnce() -> T) -> T {
    let started = std::time::Instant::now();
    let out = work();
    println!(
        "{what:<44} {:>10.1} ms",
        started.elapsed().as_secs_f64() * 1e3
    );
    out
}

/// The sizes of one conversation's lines, printed.
fn describe(entries: &[Entry]) {
    let mut bytes: Vec<usize> = entries.iter().map(weight).collect();
    bytes.sort_unstable();
    println!(
        "per conversation: lines {}, median {} B, p99 {} B, largest {} B, total {} B",
        bytes.len(),
        bytes[bytes.len() / 2],
        bytes[bytes.len() * 99 / 100],
        bytes[bytes.len() - 1],
        bytes.iter().sum::<usize>()
    );
}

/// Not a law: the numbers in the stage-2 report. Run in release with
/// `cargo test --release -p suzatary-api --test all transcript:: -- --ignored --nocapture`.
///
/// One store holds every conversation, so its size is the live total: 35 conversations of 100
/// lines of the live shape, about the 3,472 lines measured on the box. All but the last ten
/// lines of each are written as objects at once; the rest go through the store's append, one
/// line at a time, as the server writes them.
#[test]
#[ignore = "a measurement, printed, not a law"]
fn measure_the_store_at_the_live_size() {
    const CONVERSATIONS: usize = 35;
    const LINES: usize = 100;
    const APPENDED: usize = 10;
    let entries = live_shaped(LINES);
    describe(&entries);
    let ids: Vec<ConversationId> = (0..CONVERSATIONS)
        .map(|n| ConversationId::new(format!("2026-09-{:02}-{n}", 1 + n % 30)).expect("an id"))
        .collect();
    let line = |id: &ConversationId, held: usize| line_of(id, held, &entries[held]);

    let scratch = Scratch::new("measure");
    let store = disk(&scratch);
    let genesis = store
        .tips()
        .expect("tips")
        .into_iter()
        .next()
        .expect("a genesis");
    let mut prints = BTreeMap::new();
    let mut heads = Vec::new();
    timed("build: objects for all but the last lines", || {
        for id in &ids {
            let mut head: Option<Hash> = None;
            for held in 0..LINES - APPENDED {
                let change = Envelope::Change(
                    prodrome_data::change::mk_change(
                        genesis.clone(),
                        head.iter().cloned().collect(),
                        line(id, held),
                    )
                    .expect("a change"),
                );
                let name = prodrome_data::event::seal_hash(&change);
                prints.insert(name.clone(), canonical_envelope(&change));
                head = Some(name);
            }
            heads.extend(head);
        }
    });
    timed("adopt them", || {
        for head in &heads {
            store
                .adopt_objects(&prints, head, prodrome_data::husk::Sender::Stranger)
                .expect("adopted");
        }
    });
    let mut each = Vec::new();
    timed("append the last lines, one at a time", || {
        for held in LINES - APPENDED..LINES {
            for id in &ids {
                let started = std::time::Instant::now();
                store.append(line(id, held)).expect("appended");
                each.push(started.elapsed());
            }
        }
    });
    let mean =
        each.iter().sum::<std::time::Duration>() / u32::try_from(each.len()).expect("a count");
    println!(
        "  one append into {} lines (mean of {})   {:>6.1} ms",
        CONVERSATIONS * LINES,
        each.len(),
        mean.as_secs_f64() * 1e3
    );
    let on_disk: u64 = std::fs::read_dir(scratch.0.join("objects"))
        .expect("objects")
        .map(|file| file.expect("a file").metadata().expect("metadata").len())
        .sum();
    println!("  objects on disk: {on_disk} B");

    let objects = timed("read: load and rehash every object", || objects_of(&store));
    let all = timed("fold: every transcript, Stored and owed", || {
        let all = transcript::of_objects(objects, &key).expect("reads");
        for read in all.values() {
            let _ = read.owed();
        }
        all
    });
    assert_eq!(all.len(), CONVERSATIONS);
    let door: Vec<Entry> = entries
        .iter()
        .map(|entry| scrubbed(&ids[0], entry))
        .collect();
    assert_eq!(all[&ids[0]].entries(), door);
    let findings = timed("verify: the store's fsck", || store.verify());
    assert!(findings.is_empty(), "{findings:?}");
}
