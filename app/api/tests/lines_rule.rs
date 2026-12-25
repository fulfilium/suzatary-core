//! The lines' admission rule ([`LinesRule`]), as the box runs it on a tab's post
//! (`sync::receive_changes`): it takes a tab's rename, opening and setup sealed as the box seals
//! them, and refuses, each for good unless said:
//! - a slot whose scrub under the current rules changes its words;
//! - a slot sealed under other rules (outdated, so a newer page seals it again);
//! - a slot that does not open with the key posted beside it;
//! - a rename naming anyone but its poster, the actor the signature proves;
//! - an opening under any conversation but its own id, or of one the store holds;
//! - a rename of a conversation neither held nor begun in the post, so no tab names an id the
//!   box mints first;
//! - a line carried from another store;
//! - a slot sealed under a key a held line names, or another slot of the same post names;
//! - any shape the box alone writes;
//! - a person's turn not stamped as its poster where the post came from, naming an upload the
//!   box does not hold (for now: posted again once a put delivers it), or past a full queue;
//! - a stop of a conversation with nothing being answered;
//! - an erasure naming anyone but its poster, a fact forgotten, no words, or a key that is no slot of
//!   the conversation by its first key;
//! - an `Again` that does not rest on every live line descending from its question, asks again
//!   of a question a running round covers, or regenerates a question with no answer yet.
//!
//! The same object posted again is answered `already` and changes nothing.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::Dag;
use prodrome_data::change::mk_change;
use prodrome_data::event::{Actor, Envelope, Hash, canonical_envelope, seal_hash};
use prodrome_data::genesis::mk_genesis;
use suzatary_base::conversation_id::ConversationId;
use suzatary_conversations::secretary::model::{ToolCall, Turn};
use suzatary_conversations::secretary::store::{Entry, Kind, Rewind};
use suzatary_held::redact::Rules;
use suzatary_inbox::secretary::stamp::{Speaker, Stamp};
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_lines::secretary::line_shape::LineShape;
use suzatary_lines::secretary::lines_rule::World;
use suzatary_lines::secretary::spoken::{Plain, widened};
use suzatary_memory::secretary::locked_text::TextKey;
use suzatary_memory::secretary::scrubbed_under::ScrubbedUnder;
use suzatary_memory::secretary::words::Words;

use crate::door::{Door, Posted, Seal, stored};
use crate::kit::{
    BY_KEY, MOVED, ON_A_DEVICE, ada, again, answer, at, claim, erased, fixed, minute, opened,
    person, pictured, proton_setup, question, question_at, stopped, titled, topic, unstamped,
};
use crate::verdict::{Said, Want, expect};

/// A tab's opening, its rename in the same post, a setup and a rename of a held conversation
/// are taken; each again is `already`, and changes nothing.
#[test]
fn a_tab_s_lines_sealed_as_the_box_seals_them_are_taken_once() {
    let mut door = Door::new();
    let open = door.opening(&opened(1));
    let rename = door.seal(
        &titled(2, "device0", "The zephyr filing"),
        Seal::of(open.conversation().as_str()).on(&[&open.name()]),
    );
    let setup = door.opening(&proton_setup(3));
    let renamed = door.seal(&titled(4, "device0", "Secretary"), Seal::default());
    let posts = [&open, &rename, &setup, &renamed];
    let received =
        door.judges_together("a tab's lines", &posts.map(|posted| (posted, Want::Taken)));
    assert!(received.recorded.is_empty());
    door.take(&received);
    let again = door.post(&posts);
    assert!(again.outcome.taken.is_empty() && again.outcome.refused.is_empty());
    assert_eq!(
        again.outcome.already.len(),
        8,
        "four lines, four signatures"
    );
}

/// The refusals, each of a line alone in its post.
#[test]
fn the_rule_refuses_what_the_signer_does_not_prove_and_words_the_box_would_not_seal() {
    let door = Door::new();
    let default = || ConversationId::new("default").expect("a slug");
    let unscrubbed = "Your verification code is 482913.";
    let written_under = |rules: ScrubbedUnder, title: &str| {
        let (line, keys) = LineEvent::written_under(
            &rules,
            default(),
            ada(),
            0,
            &titled(5, "device0", title),
            &door.entropy,
        )
        .expect("a line");
        door.change(line, keys)
    };
    let older = ScrubbedUnder::Version(
        Rules::new("67d7f8df2fd4d019fd90b6d59f17f44b046e102ea2d8ad4da122d6e7517c4f4a")
            .expect("a rules name"),
    );
    // A slot posted with another line's key.
    let mut wrong = door.seal(&titled(6, "device0", "Garden"), Seal::default());
    wrong.keys = door
        .seal(&titled(7, "device0", "Invoices"), Seal::default())
        .keys;
    let review = door.opening(&Entry::Opened {
        at: at(11),
        title: Words::kept("Review".to_owned()),
        model: "claude".to_owned(),
        kind: Kind::Review,
    });
    let mut cases = vec![
        (
            "a slot the current rules would change".to_owned(),
            written_under(
                ScrubbedUnder::Version(Rules::current(()).clone()),
                unscrubbed,
            ),
            Want::Final("as the box would seal them"),
        ),
        (
            "another line's key".to_owned(),
            wrong,
            Want::Final("does not open"),
        ),
        (
            "a rename naming someone else".to_owned(),
            door.seal(&titled(8, "bob", "Garden"), Seal::default()),
            Want::Final("someone else"),
        ),
        (
            "an opening of a kind the box opens".to_owned(),
            review,
            Want::Final("a tab opens a topic"),
        ),
        (
            "a person's turn the signer does not stamp".to_owned(),
            door.seal(&unstamped(5, person(unscrubbed)), Seal::default()),
            Want::Final("stamped as its poster"),
        ),
        (
            "a shape the box alone writes".to_owned(),
            door.seal(&unstamped(5, crate::kit::model("Done.")), Seal::default()),
            Want::Final("the box alone writes"),
        ),
    ];
    // An opening under an id that is not its own, and one the box mints.
    for id in [
        "0123456789abcdef0123456789abcdef",
        "2026-11-18-review",
        "2026-11-17-3",
        "setup",
    ] {
        cases.push((
            format!("an opening under {id}"),
            door.seal(&opened(9), Seal::of(id)),
            Want::Final("named by its opening"),
        ));
    }
    // A rename of a conversation the store does not hold and the post does not begin: no tab
    // names tomorrow's round, a dated id or a fixed one before the box does.
    for id in [
        "2026-11-18-review",
        "2026-11-18-sweep",
        "2026-11-17-3",
        "setup",
    ] {
        cases.push((
            format!("a rename of {id}"),
            door.seal(&titled(10, "device0", "Mine"), Seal::of(id)),
            Want::Final("to rename"),
        ));
    }
    for (step, posted, want) in &cases {
        door.judges(step, posted, *want);
    }

    // A slot under rules older than the box's: outdated, not final, and recorded.
    let stale = written_under(older, "Garden");
    let received = door.post(&[&stale]);
    expect(
        "a slot under older rules",
        &received,
        &stale.name(),
        Want::Outdated,
    );
    assert_eq!(received.recorded.len(), 1, "an outdated line is recorded");
}

/// Only the box claims a round, so no tab can say a turn of its own was answered or judged: a
/// posted `Began` is refused for good, whatever it names.
#[test]
fn a_posted_claim_is_refused_for_good() {
    let door = Door::new();
    let began = door.seal(
        &claim(12, &Hash::new("a".repeat(64)).expect("a name")),
        Seal::default(),
    );
    door.judges(
        "a Began",
        &began,
        Want::Final("the box alone writes a Began"),
    );
}

/// The rule reads the words it opened as the box reads them: a rename's are a title (one line,
/// at most 80 characters, held as it reads); an opening's are empty or a title; a setup's are its
/// template's own name. Each other title, and an opening naming a model, is refused for good;
/// an empty opening is taken.
#[test]
fn the_rule_takes_a_title_only_as_the_box_reads_one() {
    use suzatary_conversations::secretary::store::Namer;
    use suzatary_memory::secretary::line_words::LineWords;
    let door = Door::new();
    let renamed = |title: &str, second: u32| {
        let (line, keys) = LineEvent::sealed_as(
            ConversationId::new("default").expect("a slug"),
            at(second),
            ada(),
            1,
            LineShape::Titled {
                by: Namer::Person {
                    actor: "device0".to_owned(),
                },
            },
            &[LineWords::Title {
                title: title.to_owned(),
            }],
            &door.entropy,
        )
        .expect("a line");
        door.change(line, keys)
    };
    let opening = |title: &str, model: &str, second: u32| {
        door.opening(&Entry::Opened {
            at: at(second),
            title: Words::kept(title.to_owned()),
            model: model.to_owned(),
            kind: Kind::Topic,
        })
    };
    let long = "a".repeat(81);
    let mut cases = Vec::new();
    for (second, title) in [
        (20, long.as_str()),
        (21, "two\nlines"),
        (22, ""),
        (23, " padded "),
    ] {
        cases.push((
            format!("a rename to {title:?}"),
            renamed(title, second),
            Want::Final("title"),
        ));
    }
    for (second, title) in [(24, long.as_str()), (25, "two\nlines")] {
        cases.push((
            format!("an opening titled {title:?}"),
            opening(title, "", second),
            Want::Final("title"),
        ));
    }
    cases.push((
        "an untitled topic".to_owned(),
        opening("", "", 26),
        Want::Taken,
    ));
    cases.push((
        "an opening naming a model".to_owned(),
        opening("Garden", "a-cli/small", 27),
        Want::Final("names no model"),
    ));
    let elsewhere = door.opening(&Entry::SetUp {
        at: at(28),
        title: Words::kept("Garden".to_owned()),
        template: suzatary_connect::connect::TemplateId::Proton,
    });
    cases.push((
        "a setup titled otherwise".to_owned(),
        elsewhere,
        Want::Final("titled by its template"),
    ));
    for (step, posted, want) in &cases {
        door.judges(step, posted, *want);
    }
}

/// No post brings back a key a line the store holds names, whether the box keeps it for that
/// line or an erasure destroyed it: a line sealed under one is refused for good, so the store's
/// key store never takes it again and the words it opened stay closed.
#[test]
fn a_key_a_held_line_names_is_never_taken_again() {
    let mut door = Door::new();
    let held = door.seal(
        &titled(29, "device0", "Invoices"),
        Seal::default()
            .by("assistant")
            .held(1)
            .on(&[])
            .under(fixed(7)),
    );
    door.keep(&held);
    let reused = door.seal(
        &titled(31, "device0", "Garden"),
        Seal::default().held(2).under(fixed(7)),
    );
    door.judges(
        "a key a held line names",
        &reused,
        Want::Final("a key of its own"),
    );
}

/// No two lines the box takes share a key: of a new topic's opening and its first question sealed
/// under one key, the opening is judged first and taken, and the question is refused for good as
/// naming a key a held line names; a line whose own two slots share one is refused, whatever its
/// shape.
#[test]
fn no_two_slots_of_one_post_share_a_key() {
    let door = Door::new();
    let (opening, keys) = LineEvent::begin(ada(), &opened(40), &fixed(9)).expect("a line");
    let opening = door.change(opening, keys);
    let first = door.seal(
        &question(41, "Is the permit due?"),
        Seal::of(opening.conversation().as_str())
            .held(1)
            .on(&[&opening.name()])
            .under(fixed(9)),
    );
    door.judges_together(
        "an opening and its question under one key",
        &[
            (&opening, Want::Taken),
            (&first, Want::Final("already names")),
        ],
    );
    let called = door.seal(
        &unstamped(
            42,
            Turn::Model {
                text: "Looking.".to_owned(),
                calls: vec![ToolCall {
                    verb: "your_memory".into(),
                    args: BTreeMap::new(),
                }],
            },
        ),
        Seal::default().under(fixed(11)),
    );
    door.judges(
        "a line whose slots share a key",
        &called,
        Want::Final("two of its slots"),
    );
}

proptest::proptest! {
    /// Over a generated post of renames, each sealed under a key drawn from a small pool: of the
    /// lines under one key, the one judged first (the least name, since all are ready together) is
    /// taken, and every other is refused for good as naming a key a held line names.
    #[test]
    fn a_line_is_refused_for_a_shared_key_exactly_when_another_names_it(
        drawn in proptest::collection::vec(20u8..24, 1..6),
    ) {
        let door = Door::new();
        let lines: Vec<Posted> = drawn
            .iter()
            .zip(0u32..)
            .map(|(byte, n)| {
                door.seal(&titled(50 + n, "device0", "Garden"), Seal::default().under(fixed(*byte)))
            })
            .collect();
        let received = door.post_all(&lines);
        for (posted, byte) in lines.iter().zip(&drawn) {
            let first = lines
                .iter()
                .zip(&drawn)
                .filter(|(_, other)| *other == byte)
                .map(|(one, _)| one.name())
                .min()
                .expect("itself");
            match Said::of(&received, &posted.name()) {
                Said::Taken => proptest::prop_assert_eq!(posted.name(), first),
                Said::Refused(suzatary_signatures::wire::signatures::RefusalKind::Final, why) => {
                    proptest::prop_assert!(posted.name() != first && why.contains("already names"), "{why}");
                }
                other @ Said::Refused(..) => proptest::prop_assert!(false, "{other:?}"),
            }
        }
    }
}

/// A line a tab writes is written here: each shape a tab posts (an opening, a setup, a rename) is
/// refused for good when it says it was carried from another store, whose object the digest would
/// read as its leaf.
#[test]
fn a_tab_s_line_carried_from_elsewhere_is_refused() {
    let door = Door::new();
    let elsewhere = Hash::new("a".repeat(64)).expect("a name");
    let carried = |entry: &Plain, conversation: Option<&str>| {
        let (line, keys) = match conversation {
            Some(id) => LineEvent::older(
                ConversationId::new(id).expect("a slug"),
                ada(),
                0,
                &widened(entry.clone()),
                &door.entropy,
            ),
            None => LineEvent::begin(ada(), entry, &door.entropy),
        }
        .expect("a line");
        door.change(line.carried_from(elsewhere), keys)
    };
    for (step, posted) in [
        ("an opening", carried(&opened(20), None)),
        ("a setup", carried(&proton_setup(21), None)),
        (
            "a rename",
            carried(&titled(22, "device0", "Garden"), Some("default")),
        ),
    ] {
        door.judges(step, &posted, Want::Final("carried from another store"));
    }
}

/// A tab's question stamped as its poster is taken; one naming an upload the box does not hold yet
/// is posted again later, and taken once a put has delivered the file.
#[test]
fn a_tab_s_question_naming_an_upload_the_box_does_not_hold_yet_waits_for_it() {
    let mut door = Door::new();
    let asked = door.seal(&question(1, "Is the permit due?"), Seal::default());
    door.judges("a question", &asked, Want::Taken);

    let pictured = door.seal(&pictured(21), Seal::default());
    door.judges(
        "an upload the box lacks",
        &pictured,
        Want::Later("no upload"),
    );
    door.world = &MOVED;
    door.judges("the upload put", &pictured, Want::Taken);
}

/// A stop is taken only where something beneath it is being answered.
#[test]
fn a_stop_stops_only_what_is_being_answered() {
    let mut door = Door::new();
    let idle = door.seal(&stopped(1, "device0"), Seal::default());
    door.judges("a stop of nothing", &idle, Want::Final("nothing stops"));

    let asked = door.seal(&question(2, "Is the permit due?"), Seal::default());
    door.adopt(&[&asked]);
    let on_it = || Seal::default().on(&[&asked.name()]);
    door.judges(
        "a stop of a question",
        &door.seal(&stopped(3, "device0"), on_it()),
        Want::Taken,
    );
    door.judges(
        "a stop naming someone else",
        &door.seal(&stopped(4, "bob"), on_it()),
        Want::Final("someone else"),
    );
}

/// An erasure is taken only as its poster's, naming words the conversation holds by the first key of
/// their slot; a fact forgotten erases its copies, and the box alone writes that.
#[test]
fn an_erasure_is_its_poster_s_and_names_slots_the_conversation_holds() {
    let mut door = Door::new();
    let asked = door.seal(&question(1, "Is the permit due?"), Seal::default());
    door.adopt(&[&asked]);
    let key = asked.keys[0].name();
    let on_it = || Seal::default().on(&[&asked.name()]);
    let elsewhere = door.seal(&question(2, "Other?"), Seal::default()).keys[0].name();
    let forgot = Entry::Erased {
        at: at(5),
        keys: [key.clone()].into(),
        erasure: suzatary_memory::secretary::erasure::Erasure::Forgot {
            fact: suzatary_memory::secretary::memory::FactId(1),
        },
    };
    let cases = [
        (
            "an erasure of a slot",
            erased(3, "device0", std::slice::from_ref(&key)),
            Want::Taken,
        ),
        (
            "an erasure naming someone else",
            erased(4, "bob", std::slice::from_ref(&key)),
            Want::Final("someone else"),
        ),
        (
            "a forgotten fact's",
            forgot,
            Want::Final("the box alone writes"),
        ),
        (
            "an erasure of nothing",
            erased(6, "device0", &[]),
            Want::Final("each by the first key"),
        ),
        (
            "an erasure of a key no slot holds",
            erased(7, "device0", &[elsewhere]),
            Want::Final("each by the first key"),
        ),
    ];
    for (step, entry, want) in cases {
        door.judges(step, &door.seal(&entry, on_it()), want);
    }
}

/// Law 11: an `Again` is taken only when it rests on every live line descending from its
/// question, and refused while a running round covers its question; a regenerate asks again
/// only of an answered question.
#[test]
fn an_again_is_refused_unless_it_saw_the_whole_answer_and_no_round_runs() {
    let mut door = Door::new();
    let asked = door.seal(&question(1, "Is the permit due?"), Seal::default());
    door.adopt(&[&asked]);
    let q = asked.name();
    let ask_again = |door: &Door, second, of: &Hash, how, on: &Hash| {
        door.seal(&again(second, of, how), Seal::default().on(&[on]))
    };

    let early = ask_again(&door, 2, &q, Rewind::Regenerate, &q);
    door.judges("before any answer", &early, Want::Final("no answer yet"));

    let began = door.box_wrote(&claim(3, &q), &[&q]);
    let running = ask_again(&door, 4, &q, Rewind::Edit, &began);
    door.judges("while a round runs", &running, Want::Final("stop it first"));

    let answered = door.box_wrote(&answer(5), &[&began]);
    let unseen = ask_again(&door, 6, &q, Rewind::Regenerate, &began);
    door.judges("without the answer", &unseen, Want::Final("moved on"));

    for how in [Rewind::Regenerate, Rewind::Edit] {
        let seen = ask_again(&door, 7, &q, how, &answered);
        door.judges(&format!("{how:?} of the whole answer"), &seen, Want::Taken);
    }

    let of_answer = ask_again(&door, 8, &answered, Rewind::Edit, &answered);
    door.judges(
        "an edit of an answer",
        &of_answer,
        Want::Final("live question"),
    );
}

/// A regenerate makes its answered question owed again, so it asks the queue's bound as a
/// question does: beside fifteen owed questions, asked beside it, it is taken; beside sixteen it
/// is not taken yet.
#[test]
fn an_again_that_makes_a_question_owed_asks_the_queue() {
    for (owed, want) in [(15, Want::Taken), (16, Want::Later("already wait"))] {
        let mut door = Door::new();
        let opening = door.default_opening();
        let asked = door.seal(&question(1, "Is the permit due?"), Seal::default());
        door.adopt(&[&asked]);
        let q = asked.name();
        let began = door.box_wrote(&claim(2, &q), &[&q]);
        let answered = door.box_wrote(&answer(3), &[&began]);
        let mut last = opening;
        for n in 0..owed {
            let more = door.seal(&question(4 + n, "and this?"), Seal::default().on(&[&last]));
            let received = door.adopt(&[&more]);
            expect(
                &format!("question {n}"),
                &received,
                &more.name(),
                Want::Taken,
            );
            last = more.name();
        }
        let regenerate = door.seal(
            &again(30, &q, Rewind::Regenerate),
            Seal::default().on(&[&answered, &last]),
        );
        door.judges(&format!("beside {owed} owed"), &regenerate, want);
    }
}

/// A seat is proven by a signature the trust admits, never by one merely posted: a device's
/// question stamped at the operator's seat, beside a worthless signature naming the root key, is
/// refused for good, and the same question at the device's seat is taken.
#[test]
fn a_seat_is_proven_only_by_an_admitted_signature() {
    use suzatary_signatures::signatures::Seat;
    let door = Door::new();
    let at_seat = |seat, second| {
        door.seal(
            &Entry::Said {
                at: at(second),
                turn: person("Is the permit due?"),
                by: Some(Stamp::Actor(Speaker::at("device0", seat))),
            },
            Seal::default(),
        )
    };
    let claimed = at_seat(Seat::Operator, 1);
    // A signature that names the root key over the line, made with another key: it never verifies.
    let phone = suzatary_connect::cast::keys::secret(suzatary_connect::cast::keys::PHONE);
    let mut worthless = phone.sign(&claimed.name());
    worthless.key = suzatary_connect::cast::keys::root();
    let worthless: Envelope<LineEvent> = Envelope::Signed(worthless);
    let received = door.post_in(&[&claimed], &[canonical_envelope(&worthless)], &BY_KEY);
    expect(
        "an operator's seat by a worthless signature",
        &received,
        &claimed.name(),
        Want::Final("where the post came from"),
    );

    let honest = at_seat(Seat::Device, 2);
    let received = door.post_in(&[&honest], &[], &BY_KEY);
    expect("a device's seat", &received, &honest.name(), Want::Taken);
}

/// The queue's bound counts what a question rests on, held or posted beneath it: of a tab's
/// seventeen questions, each resting on the one before, sixteen are taken and the seventeenth waits
/// on the device, whether they come in one post or in two.
#[test]
fn the_queue_counts_what_a_question_rests_on() {
    let chain = asked_in_a_row(&Door::new(), 17);
    let taken = |posts: &[&[Posted]]| -> Vec<bool> {
        let mut door = Door::new();
        let mut verdicts = BTreeMap::new();
        for post in posts {
            let received = door.adopt(&post.iter().collect::<Vec<_>>());
            for q in *post {
                verdicts.insert(q.name(), Said::of(&received, &q.name()).is_taken());
            }
        }
        chain.iter().map(|q| verdicts[&q.name()]).collect()
    };
    let expected: Vec<bool> = (0..17).map(|k| k < 16).collect();
    assert_eq!(taken(&[&chain]), expected, "one post");
    assert_eq!(
        taken(&[&chain[..16], &chain[16..]]),
        expected,
        "sixteen, then one"
    );
    let mut door = Door::new();
    door.adopt(&chain[..16].iter().collect::<Vec<_>>());
    door.judges("the seventeenth", &chain[16], Want::Later("already wait"));
}

/// `n` questions of `default` a tab seals one after another, each resting on the one before.
fn asked_in_a_row(door: &Door, n: u32) -> Vec<Posted> {
    let mut head = door.default_opening();
    (0..n)
        .map(|k| {
            let q = door.seal(
                &question(30 + k, &format!("question {k}")),
                Seal::default().on(&[&head]),
            );
            head = q.name();
            q
        })
        .collect()
}

/// One line a tab writes in `default`, for the split law.
#[derive(Debug, Clone, Copy)]
enum Written {
    Ask,
    /// A question with no words, which the rule refuses for good.
    Empty,
    Stop,
}

/// The lines a tab writes, each resting on the one before it, over a store holding `owed` of the
/// box's questions in `default`: the door that holds them, and the lines.
fn written_in_a_row(owed: u32, script: &[Written]) -> (Door, Vec<Posted>) {
    let mut door = Door::new();
    let mut head = door.default_opening();
    for k in 0..owed {
        head = door.box_wrote(&question(10 + k, "asked before"), &[&head]);
    }
    let mut lines = Vec::new();
    for (k, written) in script.iter().enumerate() {
        let second = 30 + u32::try_from(k).expect("few lines");
        let entry = match written {
            Written::Ask => question(second, "Is the permit due?"),
            Written::Empty => question(second, " "),
            Written::Stop => stopped(second, "device0"),
        };
        let line = door.seal(&entry, Seal::default().on(&[&head]));
        head = line.name();
        lines.push(line);
    }
    (door, lines)
}

/// When a line the box holds back for now (its parent not held yet, the queue full) goes again.
#[derive(Debug, Clone, Copy)]
enum Resent {
    /// With the next post, as a tab sends it, and after the last.
    WithTheNext,
    /// After the last post alone, so the posts are judged in the order they are given.
    AfterTheLast,
}

/// What a store holds, handed `lines` in `posts` (each a list of indices into `lines`): what the
/// box holds back for now goes again as `resent` says, and at the end, once the box's clock reads
/// as `later` does, until nothing moves. The door after, and the names taken.
fn handed_over(
    mut door: Door,
    lines: &[Posted],
    posts: &[Vec<usize>],
    resent: Resent,
    later: &'static dyn World,
) -> (Door, BTreeSet<Hash>) {
    let mut taken = BTreeSet::new();
    let mut again: Vec<usize> = Vec::new();
    let mut hand = |door: &mut Door, these: Vec<usize>| -> Vec<usize> {
        if these.is_empty() {
            return these;
        }
        let received = door.adopt(&these.iter().map(|&k| &lines[k]).collect::<Vec<_>>());
        these
            .into_iter()
            .filter(|&k| {
                let said = Said::of(&received, &lines[k].name());
                if said.is_taken() {
                    taken.insert(lines[k].name());
                }
                !said.is_settled()
            })
            .collect()
    };
    for post in posts {
        match resent {
            Resent::WithTheNext => {
                let these = again.iter().chain(post).copied().collect();
                again = hand(&mut door, these);
            }
            Resent::AfterTheLast => again.extend(hand(&mut door, post.clone())),
        }
    }
    door.world = later;
    loop {
        let before = again.len();
        again = hand(&mut door, again);
        if again.is_empty() || again.len() == before {
            break;
        }
    }
    (door, taken)
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(96))]

    /// THE SPLIT LAW: the lines the box takes of what a tab writes are the same however the tab
    /// splits them across posts and orders them within each and among the posts. A line's verdict
    /// reads the store and what the line rests on, never what else its post carries.
    #[test]
    fn the_lines_taken_do_not_depend_on_how_they_are_posted(
        owed in 0u32..18,
        script in proptest::collection::vec(
            proptest::prop_oneof![
                4 => proptest::strategy::Just(Written::Ask),
                1 => proptest::strategy::Just(Written::Empty),
                2 => proptest::strategy::Just(Written::Stop),
            ],
            1..12,
        ),
        cuts in proptest::collection::vec(proptest::prelude::any::<proptest::sample::Index>(), 0..4),
        order in proptest::prelude::any::<proptest::sample::Index>(),
        shuffle in proptest::prelude::any::<u64>(),
    ) {
        let (_, lines) = written_in_a_row(owed, &script);
        let taken_in = |posts: &[Vec<usize>]| {
            let door = written_in_a_row(owed, &script).0;
            handed_over(door, &lines, posts, Resent::WithTheNext, &ON_A_DEVICE).1
        };
        let whole = taken_in(&[(0..lines.len()).collect()]);
        // The lines cut into pieces, each piece shuffled, and the pieces turned.
        let mut at: Vec<usize> = cuts.iter().map(|cut| cut.index(lines.len() + 1)).collect();
        at.extend([0, lines.len()]);
        at.sort_unstable();
        at.dedup();
        let mut posts: Vec<Vec<usize>> = at.windows(2).map(|w| (w[0]..w[1]).collect()).collect();
        let mut seed = shuffle;
        for post in &mut posts {
            for k in (1..post.len()).rev() {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                post.swap(k, usize::try_from(seed >> 33).expect("fits") % (k + 1));
            }
        }
        let turn = order.index(posts.len());
        posts.rotate_left(turn);
        let split = taken_in(&posts);
        proptest::prop_assert_eq!(whole, split, "posts {:?}", posts);
    }
}

/// A tab's line rests on its conversation's opening, held or posted beside it: a question resting
/// on nothing is refused for good, and so is one beside an opening the box refused, and one resting
/// on an opening this post's rule refuses is refused with it.
#[test]
fn a_tab_s_line_rests_on_its_conversation_s_opening() {
    let door = Door::new();
    let loose = door.seal(&question(40, "Is the permit due?"), Seal::default().on(&[]));
    door.judges("a question on nothing", &loose, Want::Final("opening"));

    // An opening the box refuses (it names a model), and a question of it resting on nothing.
    let refused_opening = door.opening(&Entry::Opened {
        at: at(41),
        title: Words::kept("The garden".to_owned()),
        model: "a-cli/small".to_owned(),
        kind: Kind::Topic,
    });
    let id = refused_opening.conversation().as_str().to_owned();
    let orphan = door.seal(&question(42, "and this?"), Seal::of(&id));
    door.judges_together(
        "a question beside a refused opening",
        &[
            (&refused_opening, Want::Final("names no model")),
            (&orphan, Want::Refused),
        ],
    );

    let resting = door.seal(
        &question(43, "and on it?"),
        Seal::of(&id).on(&[&refused_opening.name()]),
    );
    door.judges_together(
        "a question on a refused opening",
        &[
            (&refused_opening, Want::Final("names no model")),
            (&resting, Want::Final("which this box refused")),
        ],
    );
}

/// A stop posted with the question it stops, as a tab sends both while the box is away, stops it.
#[test]
fn a_stop_posted_with_its_question_is_taken() {
    let door = Door::new();
    let asked = door.seal(&question(50, "Is the permit due?"), Seal::default());
    let stop = door.seal(
        &stopped(51, "device0"),
        Seal::default().on(&[&asked.name()]),
    );
    door.judges_together(
        "a question and its stop",
        &[(&asked, Want::Taken), (&stop, Want::Taken)],
    );
}

/// A tab's line dated more than `MAX_AHEAD_SECONDS` ahead of the box's clock is refused for now,
/// to be posted again then, never for good; one a little ahead is taken.
#[test]
fn a_line_dated_ahead_of_the_box_is_posted_again_later() {
    let door = Door::new();
    // The box's clock reads 09:01:00 (`ON_A_DEVICE`).
    let dated = |m: u32| question_at(minute(m), &format!("asked at {m}"));
    let far = door.seal(&dated(11), Seal::default());
    door.judges(
        "ten minutes ahead",
        &far,
        Want::Later("ahead of the box's clock"),
    );
    let near = door.seal(&dated(5), Seal::default());
    door.judges("a little ahead", &near, Want::Taken);

    // A line resting on one that waits waits with it, and says so: never "refused".
    let after = door.seal(
        &question(50, "and then?"),
        Seal::default().on(&[&far.name()]),
    );
    let received = door.post(&[&far, &after]);
    expect(
        "a line on one that waits",
        &received,
        &after.name(),
        Want::Later("has not taken yet, and waits with it"),
    );
    let Said::Refused(_, why) = Said::of(&received, &after.name()) else {
        panic!("waiting with what it rests on");
    };
    assert!(!why.contains("refused"), "{why}");
}

/// A conversation is opened once however its openings arrive: a second opening of one id is
/// refused once the first is held, so two tabs never join one conversation, and two openings of
/// one id in one post open it once.
#[test]
fn a_conversation_is_opened_once() {
    let mut door = Door::new();
    let first = door.opening(&opened(12));
    let beside = door.opening(&opened(12));
    assert_eq!(first.conversation(), beside.conversation(), "one id");
    let received = door.post(&[&first, &beside]);
    let both = [first, beside];
    assert_eq!(
        Door::taken_of(&received, &both),
        1,
        "{:?}",
        received.outcome
    );
    let [first, _] = both;

    door.adopt(&[&first]);
    let later = door.opening(&opened(12));
    assert_ne!(later.name(), first.name(), "other keys, another object");
    door.judges("a second opening", &later, Want::Final("already exists"));
}

/// The queue's bound holds over a post of questions that rest on one head beside each other: of
/// the box's fifteen owed and twenty more posted at once, one is taken, and of five hundred
/// resting on the opening alone, sixteen.
#[test]
fn sibling_questions_never_pass_the_queue() {
    let (door, _) = written_in_a_row(15, &[]);
    let head = door.lines.last().expect("a held line").0;
    let siblings: Vec<Posted> = (0..20)
        .map(|k| {
            door.seal(
                &question(30 + k, &format!("beside {k}")),
                Seal::default().on(&[&head]),
            )
        })
        .collect();
    let received = door.post_all(&siblings);
    assert_eq!(
        Door::taken_of(&received, &siblings),
        1,
        "{:?}",
        received.outcome.refused.first()
    );

    let door = Door::new();
    let opening = door.default_opening();
    let many: Vec<Posted> = (0..500)
        .map(|k| {
            door.seal(
                &question(k % 59, &format!("many {k}")),
                Seal::default().on(&[&opening]),
            )
        })
        .collect();
    let received = door.post_all(&many);
    assert_eq!(
        Door::taken_of(&received, &many),
        suzatary_conversations::secretary::queue::MAX_PENDING
    );
}

/// One line a tab writes, for the post laws: where each rests is an index into what came before
/// it (the store's own lines first), read modulo how many there are.
#[derive(Debug, Clone, Copy)]
enum Wrote {
    /// A question, sealed under one of the renames' four keys where `key` says so (the first is
    /// a held line's).
    Ask {
        on: usize,
        key: Option<u8>,
    },
    Stop {
        on: usize,
    },
    /// An edit, or a regenerate, which makes an answered question owed again.
    Again {
        of: usize,
        on: usize,
        regenerate: bool,
    },
    /// A rename sealed under one of four keys, so lines share them.
    Rename {
        key: u8,
        on: usize,
    },
    /// An opening of the one topic every opening here names, in one of two forms.
    Open {
        form: bool,
    },
    AskTopic {
        on: usize,
    },
    /// A question dated ten minutes past the box's clock.
    Ahead {
        on: usize,
    },
    /// A turn that is only a file the box holds once a put has delivered it.
    Pictured {
        on: usize,
    },
    /// A question resting on a line no one holds.
    Orphan,
    /// An opening of the topic the store already holds, in one of two forms.
    Reopen {
        form: bool,
    },
    /// A setup's opening: every one here names one id.
    SetUp,
    /// A regenerate of the store's answered question, resting on its answer and on another line.
    Regenerate {
        on: usize,
    },
}

fn wrote() -> impl proptest::strategy::Strategy<Value = Wrote> {
    use proptest::prelude::*;
    prop_oneof![
        4 => (any::<usize>(), proptest::option::of(0u8..4)).prop_map(|(on, key)| Wrote::Ask { on, key }),
        2 => any::<usize>().prop_map(|on| Wrote::Stop { on }),
        2 => (any::<usize>(), any::<usize>(), any::<bool>())
            .prop_map(|(of, on, regenerate)| Wrote::Again { of, on, regenerate }),
        2 => (0u8..4, any::<usize>()).prop_map(|(key, on)| Wrote::Rename { key, on }),
        2 => any::<bool>().prop_map(|form| Wrote::Open { form }),
        2 => any::<usize>().prop_map(|on| Wrote::AskTopic { on }),
        1 => any::<usize>().prop_map(|on| Wrote::Ahead { on }),
        1 => any::<usize>().prop_map(|on| Wrote::Pictured { on }),
        1 => Just(Wrote::Orphan),
        1 => any::<bool>().prop_map(|form| Wrote::Reopen { form }),
        1 => Just(Wrote::SetUp),
        2 => any::<usize>().prop_map(|on| Wrote::Regenerate { on }),
    ]
}

/// The lines `script` writes over [`law_store`]: its door, and the lines, siblings and chains
/// alike.
fn written_beside(owed: u32, script: &[Wrote]) -> (Door, Vec<Posted>) {
    let (door, asked, answered) = law_store(owed);
    let mut default: Vec<Hash> = door.lines.iter().map(|(name, _)| *name).collect();
    let mut questions: Vec<Hash> = door.lines.iter().skip(1).map(|(name, _)| *name).collect();
    let mut topic_lines: Vec<Hash> = Vec::new();
    let mut lines = Vec::new();
    for (k, wrote) in script.iter().enumerate() {
        let second = 30 + u32::try_from(k).expect("few lines");
        let pick = |from: &[Hash], at: usize| from[at % from.len()];
        let line = match *wrote {
            Wrote::Ask { on, key } => {
                let on = Seal::default().on(&[&pick(&default, on)]);
                match key {
                    None => door.seal(&question(second, "asked"), on),
                    Some(key) => door.seal(
                        &question(second, "asked under a shared key"),
                        on.under(fixed(200 + key)),
                    ),
                }
            }
            Wrote::Stop { on } => door.seal(
                &stopped(second, "device0"),
                Seal::default().on(&[&pick(&default, on)]),
            ),
            Wrote::Again { of, on, regenerate } if !questions.is_empty() => door.seal(
                &again(
                    second,
                    &pick(&questions, of),
                    [Rewind::Edit, Rewind::Regenerate][usize::from(regenerate)],
                ),
                Seal::default().on(&[&pick(&default, on)]),
            ),
            Wrote::Again { .. } => continue,
            Wrote::Rename { key, on } => door.seal(
                &titled(second, "device0", "Garden"),
                Seal::default()
                    .on(&[&pick(&default, on)])
                    .under(fixed(200 + key)),
            ),
            Wrote::Open { form } => door.opening(&topic_opening(form)),
            Wrote::AskTopic { .. } if topic_lines.is_empty() => continue,
            Wrote::AskTopic { on } => door.seal(
                &question(second, "and the trip?"),
                Seal::of(&topic_id()).on(&[&pick(&topic_lines, on)]),
            ),
            Wrote::Ahead { on } => door.seal(
                &question_at(minute(11), "ahead"),
                Seal::default().on(&[&pick(&default, on)]),
            ),
            Wrote::Pictured { on } => door.seal(
                &pictured(second),
                Seal::default().on(&[&pick(&default, on)]),
            ),
            Wrote::Orphan => door.seal(
                &question(second, "on nothing held"),
                Seal::default().on(&[&Hash::new("f".repeat(64)).expect("a name")]),
            ),
            Wrote::Reopen { form } => door.opening(&held_topic(form)),
            Wrote::Regenerate { on } => {
                let beside = pick(&default, on);
                let deps: Vec<&Hash> = if beside == answered {
                    vec![&answered]
                } else {
                    vec![&answered, &beside]
                };
                door.seal(
                    &again(second, &asked, Rewind::Regenerate),
                    Seal::default().on(&deps),
                )
            }
            Wrote::SetUp => door.opening(&proton_setup(6)),
        };
        let name = line.name();
        match wrote {
            Wrote::Open { .. } | Wrote::AskTopic { .. } => topic_lines.push(name),
            Wrote::Ask { .. } | Wrote::Ahead { .. } | Wrote::Pictured { .. } => {
                questions.push(name);
                default.push(name);
            }
            Wrote::Stop { .. }
            | Wrote::Again { .. }
            | Wrote::Regenerate { .. }
            | Wrote::Rename { .. }
            | Wrote::Orphan => {
                default.push(name);
            }
            Wrote::Reopen { .. } | Wrote::SetUp => {}
        }
        lines.push(line);
    }
    (door, lines)
}

/// The store the post laws write over: `owed` of the box's questions in `default`, an answered
/// question beside them sealed under the renames' first key, and a tab's topic. The door, the
/// answered question, and its answer.
fn law_store(owed: u32) -> (Door, Hash, Hash) {
    let (mut door, _) = written_in_a_row(owed, &[]);
    let opening = door.default_opening();
    let asked = door.seal(
        &question(8, "answered before"),
        Seal::default()
            .by("assistant")
            .on(&[&opening])
            .under(fixed(200)),
    );
    let asked = door.keep(&asked);
    let began = door.box_wrote(&claim(8, &asked), &[&asked]);
    let answered = door.box_wrote(&answer(9), &[&began]);
    let topic = door.opening(&held_topic(true));
    door.keep(&topic);
    (door, asked, answered)
}

/// An opening of the one topic every such opening of [`written_beside`] names, in one of two
/// forms.
fn topic_opening<T>(form: bool) -> Entry<T> {
    topic(5, if form { "The garden" } else { "The trip" })
}

/// The opening of the topic [`written_beside`]'s store holds, in one of two forms: one id.
fn held_topic<T>(form: bool) -> Entry<T> {
    topic(7, if form { "The permit" } else { "The lease" })
}

/// The id every opening of [`written_beside`] names.
fn topic_id() -> String {
    let (line, _) = LineEvent::begin(ada(), &opened(5), &fixed(1)).expect("a line");
    line.conversation().as_str().to_owned()
}

/// `lines` in the order the box judges one post of them: parents first, ties by name.
fn canonical_order(lines: &[Posted]) -> Vec<usize> {
    let names: Vec<Hash> = lines.iter().map(Posted::name).collect();
    let parents = |k: usize| -> Vec<usize> {
        let Envelope::Change(change) = &lines[k].change else {
            return Vec::new();
        };
        change
            .deps
            .iter()
            .filter_map(|dep| names.iter().position(|n| n == dep))
            .collect()
    };
    let mut done: Vec<usize> = Vec::new();
    while done.len() < lines.len() {
        let next = (0..lines.len())
            .filter(|k| !done.contains(k) && parents(*k).iter().all(|p| done.contains(p)))
            .min_by_key(|k| names[*k])
            .expect("a dag");
        done.push(next);
    }
    done
}

/// The store's invariants: each conversation opened once, no key named by two lines, and no
/// conversation owing more than the bound, or than the box owed before (`owed`).
fn invariants(door: &Door, owed: u32) -> Result<(), String> {
    let mut openings: BTreeMap<String, usize> = BTreeMap::new();
    let mut keys: BTreeSet<suzatary_memory::secretary::locked_text::KeyName> = BTreeSet::new();
    for (_, object) in &door.lines {
        let Envelope::Change(change) = object else {
            continue;
        };
        if matches!(
            change.event.shape(),
            LineShape::Opened { .. } | LineShape::SetUp { .. }
        ) {
            *openings
                .entry(change.event.conversation().as_str().to_owned())
                .or_default() += 1;
        }
        for key in change.event.keys() {
            if !keys.insert(key.clone()) {
                return Err(format!("the key {key:?} is named twice"));
            }
        }
    }
    if let Some((id, n)) = openings.iter().find(|(_, n)| **n > 1) {
        return Err(format!("{id} is opened {n} times"));
    }
    let keyless = |_: &suzatary_memory::secretary::locked_text::KeyName| -> Words<TextKey> {
        suzatary_memory::secretary::words::Gone::Missing.into()
    };
    let genesis: Envelope<LineEvent> =
        Envelope::Genesis(mk_genesis("lines", &"0".repeat(32)).expect("a genesis"));
    let objects = door
        .lines
        .iter()
        .cloned()
        .chain([(seal_hash(&genesis), genesis)]);
    let read = suzatary_lines::secretary::transcript::of_objects(objects, &keyless)
        .map_err(|failed| failed.to_string())?;
    let bound = suzatary_conversations::secretary::queue::MAX_PENDING
        .max(usize::try_from(owed).expect("few"));
    for (id, transcript) in &read {
        let now = transcript.owed().len();
        if now > bound {
            return Err(format!("{id} owes {now}, past {bound}"));
        }
    }
    Ok(())
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(96))]

    /// THE POST LAWS, over generated posts of siblings and chains, openings of one id and of an id
    /// the store holds, setups, stops, edits and regenerates, renames and questions under a shared
    /// key and under a held line's, lines dated ahead (taken once the box's clock moves), turns
    /// naming a file (taken once it is put) and lines resting on nothing held: (i) a post takes
    /// exactly what its lines posted one by one in the box's order take, a line held back going again
    /// after the last of them (sent again sooner, a question the full queue held back could be
    /// judged before a line that shares its key, once a stop made room); (ii) however they are cut
    /// into posts and the posts ordered, the store keeps its invariants. (iii), a writer's own
    /// chain taken the same however it is split, is
    /// [`the_lines_taken_do_not_depend_on_how_they_are_posted`]: over these siblings it does not
    /// hold, since of two conflicting lines the one judged first is taken.
    #[test]
    fn a_post_is_its_lines_one_at_a_time(
        owed in 0u32..18,
        script in proptest::collection::vec(wrote(), 1..14),
        cuts in proptest::collection::vec(proptest::prelude::any::<proptest::sample::Index>(), 0..4),
        turn in proptest::prelude::any::<proptest::sample::Index>(),
    ) {
        let (_, lines) = written_beside(owed, &script);
        proptest::prop_assume!(!lines.is_empty());
        let handed = |posts: &[Vec<usize>], resent: Resent| {
            handed_over(written_beside(owed, &script).0, &lines, posts, resent, &MOVED)
        };
        let whole = handed(&[(0..lines.len()).collect()], Resent::AfterTheLast);
        let one_by_one: Vec<Vec<usize>> = canonical_order(&lines).into_iter().map(|k| vec![k]).collect();
        let single = handed(&one_by_one, Resent::AfterTheLast);
        proptest::prop_assert_eq!(&whole.1, &single.1, "(i)");
        proptest::prop_assert_eq!(invariants(&whole.0, owed), Ok(()), "(ii) in one post");

        let mut at: Vec<usize> = cuts.iter().map(|cut| cut.index(lines.len() + 1)).collect();
        at.extend([0, lines.len()]);
        at.sort_unstable();
        at.dedup();
        let mut posts: Vec<Vec<usize>> = at.windows(2).map(|w| (w[0]..w[1]).rev().collect()).collect();
        let first = turn.index(posts.len());
        posts.rotate_left(first);
        let (door, _) = handed(&posts, Resent::WithTheNext);
        proptest::prop_assert_eq!(invariants(&door, owed), Ok(()), "(ii) in {:?}", posts);
    }
}

/// A rename of `conversation` by the device, under keys of its own drawn from `n`, resting on
/// `deps` under the genesis `genesis`.
fn renamed(conversation: &ConversationId, n: u8, genesis: &Hash, deps: Vec<Hash>) -> Posted {
    let (line, keys) = LineEvent::older(
        conversation.clone(),
        ada(),
        0,
        &titled(50 + u32::from(n), "device0", "Garden"),
        &fixed(100 + n),
    )
    .expect("a line");
    Posted {
        change: Envelope::Change(mk_change(*genesis, deps, line).expect("a change")),
        keys,
    }
}

/// What the store's own check reports of `history`, as a store a tab writes verifies.
fn findings(history: &Dag<LineEvent>) -> Vec<String> {
    suzatary_signatures::signatures::findings_of(history, &prodrome_data::policy::Untrusted::none())
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// `default` held three deep (its opening, then two lines of the box's, each on the one before),
/// and the opening of a second conversation: the door the laws below post to, and the names held.
fn deep() -> (Door, ConversationId, [Hash; 4]) {
    let mut door = Door::new();
    let opening = door.default_opening();
    let first = door.box_wrote(&titled(10, "assistant", "One"), &[&opening]);
    let second = door.box_wrote(&titled(11, "assistant", "Two"), &[&first]);
    let (begun, _) = LineEvent::begin(
        Actor::new("assistant").expect("an actor"),
        &opened(12),
        &door.entropy,
    )
    .expect("a line");
    let other = begun.begun_id();
    let garden = door.hold(begun, &[]);
    (door, other, [opening, first, second, garden])
}

/// Each finding the store's check makes of one change against the store it joins, and the door
/// refuses: a dep beneath another dep, a dep that is not a write to its entity, a genesis that is
/// no genesis the store holds, and a parent of another genesis. Each is refused for good in the
/// check's sentence, and the line the door takes beside them leaves the store reporting nothing.
#[test]
fn the_door_refuses_each_finding_of_one_change_in_the_check_s_words() {
    let (mut door, other, [opening, first, second, garden]) = deep();
    let default = ConversationId::new("default").expect("a slug");
    let genesis = door.genesis;
    // A second prodrome in the store, with a line of its own.
    let elsewhere: Envelope<LineEvent> =
        Envelope::Genesis(mk_genesis("lines", &"1".repeat(32)).expect("a genesis"));
    let elsewhere_name = seal_hash(&elsewhere);
    door.history.extend([(elsewhere_name, elsewhere)]);
    let (line, _) = LineEvent::older(
        default.clone(),
        Actor::new("assistant").expect("an actor"),
        0,
        &titled(13, "assistant", "Three"),
        &door.entropy,
    )
    .expect("a line");
    let theirs = stored(&elsewhere_name, line, Vec::new());
    door.history.extend([theirs.clone()]);
    door.lines.push(theirs.clone());
    let before = findings(&door.history);
    assert_eq!(before, Vec::<String>::new(), "the store reports nothing");

    let redundant = renamed(&default, 0, &genesis, vec![second, first]);
    let foreign = renamed(&other, 1, &genesis, vec![garden, opening]);
    let stranger = renamed(&default, 2, &second, vec![second]);
    let crossing = renamed(&default, 3, &genesis, vec![second, theirs.0]);
    let whole = renamed(&default, 4, &genesis, vec![second]);
    let received = door.post(&[&redundant, &foreign, &stranger, &crossing, &whole]);
    let reported = "the store's check would report it for ever once held: ";
    for (posted, finding) in [
        (
            &redundant,
            format!("depends on {first}, which its dep {second} already rests on"),
        ),
        (
            &foreign,
            format!("depends on {opening}, which is not a write to its entity"),
        ),
        (
            &stranger,
            format!("names genesis {second}, which the store does not hold"),
        ),
        (
            &crossing,
            format!("rests on {}, of another genesis", theirs.0),
        ),
    ] {
        for part in [reported, finding.as_str()] {
            expect("a finding", &received, &posted.name(), Want::Final(part));
        }
    }
    expect("the whole change", &received, &whole.name(), Want::Taken);
    door.take(&received);
    assert_eq!(
        findings(&door.history),
        before,
        "the store reports what it reported"
    );
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(128))]

    /// For any post the door takes, the store's findings after it are its findings before it,
    /// and each line it refuses as the check's the check reports once the store holds it: over
    /// generated posts of renames of either conversation, each resting on any set of the lines
    /// held and of those posted before it, under the store's genesis or a held line's name.
    #[test]
    fn the_store_reports_after_any_post_what_it_reported_before(
        drawn in proptest::collection::vec(
            (
                proptest::prelude::any::<bool>(),
                proptest::collection::btree_set(0usize..10, 0..4),
                proptest::prelude::any::<bool>(),
            ),
            1..6,
        ),
    ) {
        let (mut door, other, held) = deep();
        let default = ConversationId::new("default").expect("a slug");
        let before = findings(&door.history);
        let mut pool: Vec<Hash> = held.to_vec();
        let mut posted = Vec::new();
        for (n, (of_default, deps, stranger)) in drawn.into_iter().enumerate() {
            let n = u8::try_from(n).expect("few lines");
            let deps = deps.into_iter().filter_map(|i| pool.get(i).copied()).collect();
            let genesis = if stranger { held[1] } else { door.genesis };
            let line = renamed(if of_default { &default } else { &other }, n, &genesis, deps);
            pool.push(line.name());
            posted.push(line);
        }
        let received = door.adopt(&posted.iter().collect::<Vec<_>>());
        proptest::prop_assert_eq!(findings(&door.history), before.clone(), "{:?}", received);
        for refused in &received.outcome.refused {
            let (Some(name), suzatary_api::sync::Reason::Reported(said)) = (&refused.name, &refused.reason) else {
                continue;
            };
            let line = posted.iter().find(|line| line.name() == *name).expect("posted");
            let mut held = door.history.clone();
            held.extend([(*name, line.change.clone())]);
            proptest::prop_assert!(
                findings(&held).iter().any(|finding| finding.contains(&name.to_hex()) && !before.contains(finding)),
                "refused as {:?}, and the check reports nothing of it once held", said
            );
        }
    }
}
