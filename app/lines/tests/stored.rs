//! Every constructor a line is stored under, once, whole: its head, its shape, and each slot of
//! words as `Scrubbed`, `Locked`, `Dropped` or `DroppedLocked`. The golden holds each box as its
//! length and each digest of random-looking bytes as `<hash>`, so no row looks like a secret to the
//! leak guard; the keys are `a`-and-`1` runs and stay whole. A line already stored reads back only
//! while these prints do not move. `SUZATARY_UPDATE_STORED=1` rewrites the file after a change
//! that means to move them.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use prodrome_data::event::{Actor, Hash, canonical, parse_event};
use prodrome_data::husk::Husking as _;
use suzatary_base::capability::{Datetime, Entropy};
use suzatary_base::conversation_id::ConversationId;
use suzatary_connect::connect::TemplateId;
use suzatary_conversations::secretary::model::SessionId;
use suzatary_conversations::secretary::store::{
    Covered, Decision, Entry, Kind, Namer, Rewind, RunId, Scope, Title,
};
use suzatary_conversations::secretary::taint::Taint;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_lines::secretary::line_event::{HuskVocabulary, LineEvent, LineVocabulary};
use suzatary_lines::secretary::line_shape::{CodingShape, LineShape};
use suzatary_lines::secretary::spoken::{Plain, Spoken};
use suzatary_memory::secretary::erasure::Erasure;
use suzatary_memory::secretary::line_words::LineWords;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_memory::secretary::scrubbed_under::ScrubbedUnder;
use suzatary_memory::secretary::words::Words;

/// Each draw the next number, so the keys are fixed.
#[derive(Default)]
struct Counting(AtomicU64);

impl Entropy for Counting {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), String> {
        bytes.fill(0);
        bytes[..8].copy_from_slice(&self.0.fetch_add(1, Ordering::Relaxed).to_le_bytes());
        Ok(())
    }
}

fn at() -> Datetime {
    Datetime::new(2026, 11, 3, 9, 30, 0, 0).expect("an instant")
}

fn conversation() -> ConversationId {
    ConversationId::new("2026-11-03-1").expect("a slug")
}

fn actor() -> Actor {
    Actor::new("assistant").expect("an actor")
}

fn hash(digit: char) -> Hash {
    Hash::new(digit.to_string().repeat(64)).expect("a name")
}

fn key(digit: char) -> KeyName {
    KeyName::new(digit.to_string().repeat(64)).expect("a key name")
}

fn session() -> SessionId {
    SessionId::new("96f709a3-43d7-4453-bf59-6fb5291b5a3c").expect("a uuid")
}

fn coding_id() -> suzatary_inbox::coding::SessionId {
    "cse_01fixture".parse().expect("an id")
}

fn title(text: &str) -> LineWords {
    LineWords::Title {
        title: text.to_owned(),
    }
}

fn why(text: &str) -> LineWords {
    LineWords::Why {
        why: text.to_owned(),
    }
}

/// A line of `shape` holding `words`, sealed under the current rules.
fn line(held: u32, shape: LineShape, words: &[LineWords]) -> LineEvent {
    LineEvent::sealed_as(
        conversation(),
        at(),
        actor(),
        held,
        shape,
        words,
        &Counting::default(),
    )
    .expect("a line")
    .0
}

fn said(turn: &str) -> Plain {
    Entry::Said {
        at: at(),
        turn: Spoken::person(turn.to_owned(), Vec::new(), Vec::new()),
        by: Some("ada".into()),
    }
}

fn titled() -> LineEvent {
    line(
        1,
        LineShape::Titled {
            by: Namer::Person {
                actor: "ada".to_owned(),
            },
        },
        &[title("Garden")],
    )
}

fn opening_lines() -> Vec<(&'static str, LineEvent)> {
    let entropy = Counting::default();
    let (person, _) = LineEvent::write(conversation(), actor(), 2, &said("Is it due?"), &entropy)
        .expect("a said line");
    let (edited, _) = LineEvent::edited(conversation(), actor(), 3, &said("Is it due?"), &entropy)
        .expect("an edited line");
    vec![
        (
            "opened",
            line(
                0,
                LineShape::Opened {
                    model: "a-cli/small".to_owned(),
                    kind: Some(Kind::Topic),
                },
                &[title("The garden")],
            ),
        ),
        (
            "opened, no kind",
            line(
                0,
                LineShape::Opened {
                    model: "a-cli/small".to_owned(),
                    kind: None,
                },
                &[title("The garden")],
            ),
        ),
        (
            "set up",
            line(
                0,
                LineShape::SetUp {
                    template: TemplateId::Proton,
                },
                &[title("Connect")],
            ),
        ),
        ("titled", titled()),
        ("said", person),
        ("edited", edited),
    ]
}

fn review_lines() -> Vec<(&'static str, LineEvent)> {
    vec![
        (
            "proposed",
            line(
                5,
                LineShape::Proposed {
                    object: ProposalId::new("p0").expect("an id"),
                    revises: Some(1),
                },
                &[],
            ),
        ),
        (
            "reviewed, settled",
            line(
                6,
                LineShape::Reviewed {
                    chain: "life".to_owned(),
                    batch: "card".to_owned(),
                    decision: Decision::read("accepted", &["a".to_owned(), "b".to_owned()])
                        .expect("a decision"),
                },
                &[why("Done.")],
            ),
        ),
        (
            "reviewed, held",
            line(
                7,
                LineShape::Reviewed {
                    chain: "life".to_owned(),
                    batch: "card".to_owned(),
                    decision: Decision::Held,
                },
                &[why("Not yet.")],
            ),
        ),
        (
            "review failed",
            line(
                8,
                LineShape::ReviewFailed { standing: 3 },
                &[why("No model answered.")],
            ),
        ),
        (
            "stopped",
            line(
                9,
                LineShape::Stopped {
                    by: "ada".to_owned(),
                },
                &[],
            ),
        ),
        (
            "rewound",
            line(
                10,
                LineShape::Rewound {
                    to: 2,
                    by: "ada".to_owned(),
                },
                &[],
            ),
        ),
    ]
}

fn session_lines() -> Vec<(&'static str, LineEvent)> {
    vec![
        (
            "memory seen",
            line(11, LineShape::MemorySeen { version: 7 }, &[]),
        ),
        (
            "session",
            line(
                12,
                LineShape::Session {
                    session: session(),
                    model: "a-cli/small".to_owned(),
                    cwd: "/srv".to_owned(),
                    surface: Some("ab".repeat(32)),
                },
                &[],
            ),
        ),
        (
            "unheard",
            line(
                13,
                LineShape::Unheard {
                    session: session(),
                    model: "a-cli/small".to_owned(),
                },
                &[],
            ),
        ),
        (
            "kept",
            line(
                14,
                LineShape::Kept {
                    session: session(),
                    model: "a-cli/small".to_owned(),
                    cwd: "/srv".to_owned(),
                    surface: None,
                    from: 3,
                },
                &[],
            ),
        ),
        (
            "scoped",
            line(
                15,
                LineShape::Scoped {
                    scope: Scope::Transcript,
                },
                &[],
            ),
        ),
    ]
}

fn coding_lines() -> Vec<(&'static str, LineEvent)> {
    vec![
        (
            "coding, fired",
            line(
                16,
                LineShape::Coding {
                    proposal: 0,
                    session: CodingShape::Fired {
                        id: coding_id(),
                        url: "https://claude.ai/code/cse_01fixture"
                            .parse()
                            .expect("a url"),
                        link: "0123456789ab".to_owned().try_into().expect("a link"),
                        at: "2026-11-30T23:38:36.133167".to_owned(),
                    },
                },
                &[],
            ),
        ),
        (
            "coding, unlinked",
            line(
                17,
                LineShape::Coding {
                    proposal: 0,
                    session: CodingShape::Unlinked {
                        id: coding_id(),
                        url: "https://claude.ai/code/cse_01fixture"
                            .parse()
                            .expect("a url"),
                        at: "2026-11-30T23:38:36.133167".to_owned(),
                    },
                },
                &[],
            ),
        ),
        (
            "coding, reported",
            line(
                18,
                LineShape::Coding {
                    proposal: 0,
                    session: CodingShape::Reported {
                        id: coding_id(),
                        branch: "claude/fixture".to_owned().try_into().expect("a branch"),
                    },
                },
                &[why("Done on the branch.")],
            ),
        ),
        (
            "coding, merged",
            line(
                19,
                LineShape::Coding {
                    proposal: 0,
                    session: CodingShape::Merged {
                        id: coding_id(),
                        sha: "c".repeat(40).try_into().expect("a commit"),
                    },
                },
                &[],
            ),
        ),
        (
            "coding, dropped",
            line(
                20,
                LineShape::Coding {
                    proposal: 0,
                    session: CodingShape::Dropped { id: coding_id() },
                },
                &[why("Dropped.")],
            ),
        ),
    ]
}

fn closing_lines() -> Vec<(&'static str, LineEvent)> {
    vec![
        (
            "erased, asked",
            LineEvent::erasure(
                conversation(),
                at(),
                actor(),
                21,
                BTreeSet::from([key('1'), key('2')]),
                Erasure::Asked {
                    by: Actor::new("ada").expect("an actor"),
                },
            ),
        ),
        (
            "resealed",
            line(
                22,
                LineShape::Resealed {
                    of: key('1'),
                    from: key('2'),
                },
                &[title("The garden")],
            ),
        ),
        (
            "began",
            line(
                23,
                LineShape::Began {
                    covers: vec![Covered {
                        line: hash('a'),
                        taint: Taint::Clean,
                    }],
                    run: RunId::of([3; 16]),
                },
                &[],
            ),
        ),
        (
            "again",
            line(
                24,
                LineShape::Again {
                    question: hash('b'),
                    how: Rewind::Regenerate,
                    by: "ada".to_owned(),
                },
                &[],
            ),
        ),
    ]
}

/// A slot with no rules, a carried line and the two husks.
fn slot_lines() -> Vec<(&'static str, LineEvent)> {
    let (unversioned, _) = LineEvent::written_under(
        &ScrubbedUnder::Unversioned,
        conversation(),
        actor(),
        4,
        &Entry::Titled {
            at: at(),
            title: Words::kept(Title::new("Garden").expect("a title")),
            by: Namer::Job {
                model: "a-cli/small".to_owned(),
            },
        },
        &Counting::default(),
    )
    .expect("an unversioned line");
    let titled = titled();
    let dropped = |live: &LineEvent| live.drop_sealed().expect("a line with words");
    vec![
        ("slot locked, no rules", unversioned.clone()),
        ("carried", titled.clone().carried_from(hash('d'))),
        ("husk, scrubbed slot", dropped(&titled)),
        ("husk, locked slot", dropped(&unversioned)),
    ]
}

/// One line of each constructor, and each form of a slot, beside its name.
fn lines() -> Vec<(&'static str, LineEvent)> {
    [
        opening_lines(),
        review_lines(),
        session_lines(),
        coding_lines(),
        closing_lines(),
        slot_lines(),
    ]
    .concat()
}

/// `print` with each box as its length and each 64-digit name of mixed digits as `<hash>`.
fn masked(print: &str) -> String {
    let mut out = String::new();
    let mut rest = print;
    while let Some(at) = rest.find('\'') {
        let (before, quoted) = rest.split_at(at + 1);
        out.push_str(before);
        let end = quoted.find('\'').unwrap_or(quoted.len());
        let (text, after) = quoted.split_at(end);
        let mixed = text.len() == 64
            && text.bytes().all(|b| b.is_ascii_hexdigit())
            && text.bytes().any(|b| b != text.as_bytes()[0]);
        if before.ends_with("box='") {
            let _ = write!(out, "<box {}>", text.len());
        } else if mixed {
            out.push_str("<hash>");
        } else {
            out.push_str(text);
        }
        out.push('\'');
        rest = after.get(1..).unwrap_or_default();
    }
    out.push_str(rest);
    out
}

/// Every line, one per row: its name, then its print.
fn printed() -> String {
    let mut out = String::new();
    for (name, line) in lines() {
        let _ = writeln!(out, "{name}\t{}", masked(&canonical(&line)));
    }
    out
}

#[test]
fn every_constructor_a_line_is_stored_under_prints_as_stored() {
    let out = printed();
    if std::env::var_os("SUZATARY_UPDATE_STORED").is_some() {
        std::fs::write(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stored.golden"),
            &out,
        )
        .expect("updates");
    }
    assert_eq!(out, include_str!("stored.golden"));
}

/// Each stored line reads back as itself, a husk through the husk's own reader.
#[test]
fn every_stored_line_reads_back() {
    for (name, line) in lines() {
        let print = canonical(&line);
        if name.starts_with("husk") {
            let read = LineEvent::read_dropped(
                &prodrome_data::literal::parse_literal(&print, &HuskVocabulary).expect("a literal"),
            )
            .expect("a husk reads");
            assert_eq!(read, line, "{name}");
        } else {
            let read: LineEvent = parse_event(&LineVocabulary, &print).expect(name);
            assert_eq!(read, line, "{name}");
        }
    }
}
