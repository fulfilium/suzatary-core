//! A proposal's act as the inbox stores it, over every arm of every sum it holds: each stored line
//! of `acts.golden` reads back through the walker that reads every other field of an `Asked` and
//! prints as it was stored; no line of a golden file is removed or changed against master; and no
//! constructor of an act is an inbox event's or a term's.

use prodrome_data::event::EventVocabulary;
use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::{Table, Vocabulary as _, parse_literal, print_literal};
use suzatary_inbox::secretary::act_vocabulary::SIGNATURES;
use suzatary_inbox::secretary::changes::Act;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary};
use suzatary_inbox::secretary::proposal::Proposal;

/// Every act, as stored, one per line: no change of code may move a byte.
#[test]
fn every_stored_act_reads_back_and_prints_as_stored() {
    let words = EventVocabulary::<InboxEvent>::new(&InboxVocabulary);
    for line in include_str!("acts.golden").lines() {
        let value = parse_literal(line, &words).unwrap_or_else(|failed| panic!("{line}: {failed}"));
        let proposal =
            Proposal::from_value(&value).unwrap_or_else(|failed| panic!("{line}: {failed}"));
        assert_eq!(print_literal(&proposal.to_value()), line);
        let Proposal::Changes(changeset) = &proposal else {
            continue;
        };
        for act in changeset.acts() {
            let printed = print_literal(&act.to_value());
            let level = printed.starts_with("Reprice(") && printed.contains("priority=FlatPrice");
            let retired = !level
                && ["priority=FlatPrice", "priority=DeadlinePrice"]
                    .iter()
                    .any(|price| printed.contains(price));
            assert_eq!(
                matches!(act, Act::Retired { .. }),
                retired,
                "an act whose price the box does not read is retired: {printed}"
            );
        }
    }
}

/// A golden file only grows: each line of it as `origin/master` holds it, or as the first parent
/// holds it where there is no `origin/master` (a pull request's merge on GitHub), stands here.
fn only_grows(golden: &str, here: &str) {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests"))
            .args(args)
            .output()
            .expect("git runs")
    };
    let base = if git(&["rev-parse", "--verify", "--quiet", "origin/master"])
        .status
        .success()
    {
        "origin/master"
    } else {
        "HEAD^1"
    };
    let shown = git(&["show", &format!("{base}:./{golden}")]);
    assert!(shown.status.success(), "git show {base}:{golden}");
    let held: std::collections::BTreeSet<&str> = here.lines().collect();
    for line in String::from_utf8(shown.stdout).expect("text").lines() {
        assert!(
            held.contains(line),
            "{golden} lost or changed a line of {base}: {line}"
        );
    }
}

/// A stored line read by every later build: no change removes or rewrites one.
#[test]
fn no_golden_line_is_removed_or_changed() {
    only_grows("acts.golden", include_str!("acts.golden"));
    only_grows("inbox_events.golden", include_str!("inbox_events.golden"));
}

#[test]
fn no_constructor_of_an_act_is_an_events_or_a_terms() {
    let terms = prodrome_term::term::schema::signatures();
    let events = Table(suzatary_inbox::secretary::inbox_event::SIGNATURES);
    for (name, _) in SIGNATURES.iter() {
        assert!(terms.signature(name).is_none(), "{name} is a term's");
        assert!(events.find(name).is_none(), "{name} is an inbox event's");
    }
    let mut names: Vec<&str> = SIGNATURES.iter().map(|(name, _)| *name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), SIGNATURES.len(), "no constructor twice");
}

/// What a shipped store holds of each consent, read by today's code: the constructors and their
/// one field never change, so a value written before the slot existed still reads.
#[test]
fn a_stored_consent_of_each_shipped_kind_reads_as_its_slot() {
    use suzatary_inbox::secretary::acts::Act;
    use suzatary_mail::mail::slot::Slot;
    let words = EventVocabulary::<InboxEvent>::new(&InboxVocabulary);
    for (stored, slot) in [
        ("Auth(account='her@example.test')", Slot::Imap),
        ("AuthSend(account='her@example.test')", Slot::Smtp),
        ("AuthCalendar(account='her@example.test')", Slot::Calendar),
    ] {
        let value = parse_literal(stored, &words).unwrap_or_else(|failed| panic!("{failed}"));
        let act = Act::from_value(&value).expect("a stored consent");
        assert!(matches!(&act, Act::Consent { slot: read, .. } if *read == slot));
        assert_eq!(print_literal(&act.to_value()), stored);
    }
}

/// A slot's act is read by the constructor the slot names, so each must be in the stored
/// vocabulary: a slot declared without its constructor would print and never parse.
#[test]
fn every_slot_names_a_stored_constructor() {
    use suzatary_mail::mail::slot::Slot;
    for slot in Slot::ALL {
        assert!(
            SIGNATURES.contains(&slot.constructor()),
            "{} is in no stored vocabulary",
            slot.constructor().0
        );
    }
}

/// Each event of the inbox as stored, written out by hand: no change of code may move a byte,
/// and each line reads back to the line that printed it.
#[test]
fn every_inbox_event_prints_as_stored() {
    use prodrome_data::event::{canonical, parse_event};
    let golden = include_str!("inbox_events.golden");
    for line in golden.lines() {
        let event = parse_event::<InboxEvent>(&InboxVocabulary, line).unwrap_or_else(|failed| {
            panic!("{line}: {failed}");
        });
        assert_eq!(canonical(&event), line);
    }
    for (name, _) in suzatary_inbox::secretary::inbox_event::SIGNATURES {
        assert!(
            golden
                .lines()
                .any(|line| line.starts_with(&format!("{name}("))),
            "{name} is pinned by no line"
        );
    }
}
