//! A line the tab seals, as the box takes it. The laws:
//! - the node the tab computes for its own line equals the node the box serves for it once the
//!   box takes it, so a reading of the tab's own line and of the box's are one;
//! - a line the tab seals and the line the box seals from the same words and keys read alike;
//! - an own line reads back from its print and its keys alone, the device's whole record of it.

use std::collections::BTreeMap;

use prodrome_data::event::{Actor, Envelope, canonical_envelope};
use prodrome_store::store::frontier::{Frontiers, KEPT, Since};
use suzatary_api::routes;
use suzatary_base::conversation_id::{ConversationId, DEFAULT};
use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::store::{Entry, Namer, Title};
use suzatary_lines::secretary::conversations;
use suzatary_lines::secretary::held_replica::{
    AskedAgain, HeldReplica, NotAnAnswer, Sealing, Seeking, Whole,
};
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_lines::secretary::lines_rule::SlotKeys;
use suzatary_lines::secretary::own_line::OwnLine;
use suzatary_lines::secretary::spoken::Spoken;
use suzatary_lines::secretary::spoken::widened;
use suzatary_lines::secretary::transcript;
use suzatary_memory::secretary::key_ring::KeyRing;
use suzatary_memory::secretary::words::{Gone, Words};
use suzatary_store::admission::Beside as _;
use suzatary_store::replica::held::Node as _;
use suzatary_store::replica::writes::Answer;
use suzatary_store::store::{Doc as _, Gets as _, Reads as _};
use suzatary_stores::stores::conversations::InMemory;

use crate::kit::{Given, ON_A_DEVICE, at, fixed, heard};
use crate::scene::{
    handed_with_keys, kept, land, land_keyless, opened_box, pulled, question, say, sealed,
    secretary_opening, signed_objects, skeleton, take_piece, taken,
};

/// `own` handed over as a tab posts it and taken by the lines' rule as the route takes it: the
/// keys posted.
fn handed_over(lines: &InMemory, own: &OwnLine, ada: &Actor) -> SlotKeys {
    let (answers, keys) = handed_with_keys(lines, std::slice::from_ref(own), ada);
    assert!(
        answers
            .iter()
            .all(|(_, answer)| matches!(answer, Answer::Taken { .. })),
        "{answers:?}"
    );
    keys
}

#[test]
fn the_tab_s_own_line_is_the_line_the_box_serves() {
    let lines = opened_box();
    let first = skeleton(&lines);
    let mut tab =
        HeldReplica::pulled(|_| Ok::<_, NotAnAnswer>(first.clone())).expect("the tab pulled");

    let ada = suzatary_testkit::world::ada();
    let title = Title::new("The zephyr filing").expect("a title");
    let (owned, name) = sealed(
        &mut tab,
        Sealing::Rename {
            conversation: DEFAULT.clone(),
            title: title.clone(),
        },
        1,
        &fixed(9),
    );
    let OwnLine::Line { node, print, .. } = &owned[0].node else {
        panic!("a seal writes a line");
    };
    assert_eq!(*node.name(), name);

    // The device keeps the print and the keys alone; they read back to the same own line.
    let back = OwnLine::read(print.clone(), &owned[0].node.keys()).expect("reads back");
    assert_eq!(back, owned[0].node);

    // The box takes it by the lines' rule, beside its signature and its key.
    let slot_keys = handed_over(&lines, &owned[0].node, &ada);

    let served = skeleton(&lines);
    let theirs = served
        .nodes
        .iter()
        .find(|n| n.hash == name.to_hex())
        .expect("the box serves the tab's line");
    assert_eq!(
        theirs,
        node.given(),
        "the node the tab computed is the box's"
    );
    let read = conversations::read(lines.conversations(), &DEFAULT).expect("read");
    assert_eq!(
        read.title.get().map(String::as_str),
        Some("The zephyr filing")
    );

    // The box sealing the same words with the same key reads alike.
    let entry = Entry::Titled {
        at: at(1),
        title: Words::kept(title),
        by: Namer::Person {
            actor: "ada".to_owned(),
        },
    };
    let (boxed, box_keys) =
        LineEvent::write(DEFAULT.clone(), ada, 1, &entry, &fixed(9)).expect("a line");
    assert_reads_alike(&boxed, &box_keys, print, slot_keys.of(&name));
}

/// A tab erases words it wrote: its `Erased` line names the slot by the key the tab drew, the box's
/// rule takes it as it takes the tab's other lines, and the words read as erased from then on.
#[test]
fn a_tab_erases_the_words_it_wrote() {
    let lines = opened_box();
    let first = skeleton(&lines);
    let mut tab =
        HeldReplica::pulled(|_| Ok::<_, NotAnAnswer>(first.clone())).expect("the tab pulled");
    let ada = suzatary_testkit::world::ada();
    let (renamed, rename) = sealed(
        &mut tab,
        Sealing::Rename {
            conversation: DEFAULT.clone(),
            title: Title::new("The zephyr filing").expect("a title"),
        },
        1,
        &fixed(9),
    );
    let (erased, _) = sealed(
        &mut tab,
        Sealing::Erase {
            conversation: DEFAULT.clone(),
            lines: suzatary_conversations::nonempty::NonEmpty::new(rename, Vec::new()),
        },
        2,
        &fixed(10),
    );
    let _ = handed_over(&lines, &renamed[0].node, &ada);
    let read = conversations::read(lines.conversations(), &DEFAULT).expect("read");
    assert!(read.title.get().is_some(), "the words read before");
    let _ = handed_over(&lines, &erased[0].node, &ada);
    let read = conversations::read(lines.conversations(), &DEFAULT).expect("read");
    assert!(
        read.title.get().is_none(),
        "and are erased once the box holds the line"
    );
}

/// What `keys` open: each slot under its key, any other gone.
fn opens(
    keys: &[suzatary_memory::secretary::locked_text::TextKey],
) -> impl Fn(
    &suzatary_memory::secretary::locked_text::KeyName,
) -> Words<suzatary_memory::secretary::locked_text::TextKey> {
    let keys: Vec<_> = keys
        .iter()
        .map(|k| (k.name(), k.bytes().to_vec()))
        .collect();
    move |name| {
        keys.iter()
            .find(|(n, _)| n == name)
            .and_then(|(n, b)| suzatary_memory::secretary::locked_text::TextKey::parse(n, b))
            .map_or_else(
                || suzatary_memory::secretary::words::Gone::Missing.into(),
                Words::kept,
            )
    }
}

/// The box's line and the tab's print have one shape and, each under its own keys, one entry.
fn assert_reads_alike(
    boxed: &LineEvent,
    box_keys: &[suzatary_memory::secretary::locked_text::TextKey],
    tabbed_print: &str,
    tab_keys: &[suzatary_memory::secretary::locked_text::TextKey],
) {
    let envelope: Envelope<LineEvent> = prodrome_data::event::parse_envelope(
        &suzatary_lines::secretary::line_event::LineVocabulary,
        tabbed_print,
    )
    .expect("parses");
    let tabbed = envelope.event().expect("a line");
    assert_eq!(boxed.shape(), tabbed.shape());
    assert_eq!(
        boxed.entry(&opens(box_keys)),
        tabbed.entry(&opens(tab_keys))
    );
}

/// `own` posted to the lines' route as a tab posts it, the slot keys kept as the route keeps them.
fn through_the_route(
    lines: &InMemory,
    own: &OwnLine,
    ada: &Actor,
) -> suzatary_lines::wire::lines::ReceiptPayload {
    let objects = signed_objects(own);
    let keys: BTreeMap<String, Vec<String>> =
        [(own.name().to_hex(), own.keys().into_values().collect())].into();
    let slot_keys = SlotKeys::parse(&keys).expect("the keys parse");
    let keep = |taken: &[prodrome_data::event::Hash]| {
        for name in taken {
            for key in slot_keys.of(name) {
                lines.keys.set(&key.name(), key)?;
            }
        }
        Ok(())
    };
    let chain = suzatary_stores::stores::phone_trusted(&["ada"]);
    let asks: suzatary_stores::stores::InMemory<suzatary_stores::asks::AskEvent> =
        suzatary_stores::stores::InMemory::default();
    routes::receive_changes(
        &lines.lines,
        &routes::Posted {
            objects: &objects,
            since: &Since::Nothing,
        },
        &routes::Beside {
            posted: &slot_keys,
            keep: &keep,
            world: &ON_A_DEVICE as &dyn suzatary_lines::secretary::lines_rule::World,
        },
        routes::Books {
            epochs: &suzatary_signatures::epoch::Epochs::remembered(),
            frontiers: &Frontiers::remembered(KEPT),
        },
        routes::Writer {
            actor: ada,
            chains: &suzatary_signatures::signatures::Keeping::stores(&[&chain]),
            root: &suzatary_connect::cast::keys::root(),
        },
        routes::Recording {
            asks: &asks,
            at: at(59),
        },
    )
    .expect("answered")
}

/// The lines' route keeps the slot keys of each line it adopts: a tab's rename and its question,
/// posted one after the other, are both adopted and every key they name is held after.
#[test]
fn a_line_posted_through_the_route_is_adopted_with_its_keys_kept() {
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let ada = suzatary_testkit::world::ada();
    let rename = Sealing::Rename {
        conversation: DEFAULT.clone(),
        title: Title::new("Permits").expect("a title"),
    };
    for (n, sealing) in [rename, say("is the permit due?")].into_iter().enumerate() {
        let n = u8::try_from(n).expect("two lines");
        let (owned, name) = sealed(&mut tab, sealing, 10 + u32::from(n), &fixed(40 + n));
        let own = &owned[0].node;
        let receipt = through_the_route(&lines, own, &ada);
        assert!(
            receipt.adopted.contains(&name.to_hex()),
            "taken: {receipt:?}"
        );
        for key in own.keys().into_keys() {
            assert!(lines.keys.get(&key).expect("reads").is_some(), "{key} kept");
        }
    }
}

/// No post makes an erased slot readable: the box destroys the key of the default
/// conversation's title, then a device that kept the key's bytes seals a rename under it and
/// posts it to the lines' route. The line is refused for good, the key store does not take the
/// key back, and the erased title stays closed.
#[test]
fn a_posted_key_never_opens_erased_words() {
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let objects = lines.lines.objects().expect("held");
    let line = objects
        .iter()
        .find_map(|(_, o)| o.event())
        .expect("the opening");
    let name = line.keys().next().expect("a slot").clone();
    let kept: [u8; 32] = *lines.keys.get(&name).expect("reads").expect("kept").bytes();
    // The erasure's sweep destroys the key.
    lines.keys.remove(&name).expect("destroyed");

    let ada = suzatary_testkit::world::ada();
    let (owned, posted) = sealed(
        &mut tab,
        Sealing::Rename {
            conversation: DEFAULT.clone(),
            title: Title::new("Garden").expect("a title"),
        },
        1,
        &Given(kept),
    );
    let own = &owned[0].node;
    assert_eq!(
        own.keys().keys().next(),
        Some(&name),
        "sealed under the destroyed key"
    );
    let receipt = through_the_route(&lines, own, &ada);
    assert!(receipt.adopted.is_empty(), "{receipt:?}");
    assert!(
        receipt.refused.iter().any(|r| r.hash == posted.to_hex()),
        "{receipt:?}"
    );
    assert!(
        lines.keys.get(&name).expect("reads").is_none(),
        "the key stays destroyed"
    );
    let read = conversations::read(lines.conversations(), &DEFAULT).expect("read");
    assert_eq!(read.title.get(), None, "the erased title stays closed");
}

/// Laws 3 and 4 of the stage's note: a question the tab seals reads as the box's from the same
/// words, actor, instant and stamp, and once a claim covers it, carries the taint the box's does;
/// and no number its person typed (an SSN, a code) is in any byte the tab keeps or posts.
#[test]
fn a_tab_s_question_reads_as_the_box_s_and_holds_no_number_it_was_typed_with() {
    use suzatary_inbox::secretary::stamp::{Speaker, Stamp};
    let typed = "my number is 123-45-6789 and the verification code is 482913.";
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let ada = suzatary_testkit::world::ada();
    let (owned, name) = sealed(&mut tab, say(typed), 1, &fixed(11));
    let own = &owned[0].node;
    let kept: Vec<String> = std::iter::once(own.print().to_owned())
        .chain(own.keys().into_values())
        .collect();
    for number in ["123-45-6789", "123456789", "482913"] {
        assert!(
            kept.iter().all(|bytes| !bytes.contains(number)),
            "{number} is in what the tab keeps and posts"
        );
    }
    let slot_keys = handed_over(&lines, own, &ada);

    // The box sealing the same turn reads alike.
    let entry = Entry::Said {
        at: at(1),
        turn: Spoken::person(typed.to_owned(), Vec::new(), Vec::new()),
        by: Some(Stamp::Actor(Speaker::device("ada"))),
    };
    let (boxed, box_keys) =
        LineEvent::write(DEFAULT.clone(), ada, 1, &entry, &fixed(11)).expect("a line");
    assert_reads_alike(&boxed, &box_keys, own.print(), slot_keys.of(&name));

    // Unjudged, the tab's turn reads tainted; once a claim judges it, it reads as the box's.
    let taint = || {
        let read = transcript::read(lines.conversations(), &DEFAULT).expect("reads");
        suzatary_conversations::secretary::taint::turn(&read.stored().turns[0])
    };
    assert_eq!(
        taint(),
        suzatary_conversations::secretary::taint::Taint::Tainted
    );
    let run = lines.conversations().runs.begin().expect("a run");
    transcript::claim(
        lines.conversations(),
        &DEFAULT,
        &run.run,
        at(2),
        transcript::Retry::Allowed,
        &|_| true,
        |_| Vec::new(),
    )
    .expect("claims");
    let boxed_read = suzatary_conversations::secretary::store::Stored::of(
        &DEFAULT,
        &[widened(secretary_opening()), boxed.entry(&opens(&box_keys))],
    )
    .expect("a conversation");
    assert_eq!(
        taint(),
        suzatary_conversations::secretary::taint::turn(&boxed_read.turns[0])
    );
}

/// A tab's own turn keeps its words once the box took it and the tab's landed row names it: the
/// hand-over's receipt lands the line's node with no key beside it (a receipt answers nodes, not
/// keys), a later pull starts past it, and the tab holds the line's print so it fetches no content
/// for it; the key the tab sealed it under is the one that opens it, and a purge keeps it.
#[test]
fn an_own_turn_reads_its_words_after_the_skeleton_names_it() {
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let ada = suzatary_testkit::world::ada();
    let said = "Is the zephyr permit due this week?";
    let (owned, _) = sealed(&mut tab, say(said), 1, &fixed(13));
    handed_over(&lines, &owned[0].node, &ada);

    // The line landed as a receipt lands it, no key beside it; the opening's content fetched.
    let served = skeleton(&lines);
    let opening: Vec<_> = served
        .nodes
        .iter()
        .filter(|n| n.hash != owned[0].node.name().to_hex())
        .map(|n| prodrome_data::event::Hash::new(n.hash.clone()).expect("a name"))
        .collect();
    tab.piece(
        served,
        suzatary_memory::secretary::key_ring::KeyRing::default(),
        1,
    )
    .expect("a piece");
    let _ = tab.land();
    let prints: Vec<_> = opening
        .iter()
        .zip(lines.lines.literals(&opening).expect("reads"))
        .filter_map(|(name, literal)| Some((*name, literal?.into_bytes())))
        .collect();
    tab.lines.hold(prints, &[]);
    // A purge husks each line no key held opens; the own line's key is held.
    let _ = tab.forget(std::collections::BTreeSet::new());
    let whole = tab.transcript(&DEFAULT);
    let Some(Whole::Read(Ok(read))) = whole else {
        panic!("the tab reads the conversation whole: {whole:?}");
    };
    let turns = &read.stored().turns;
    assert!(
        matches!(&turns[0].turn, Turn::Person { text, .. } if text == said),
        "{:?}",
        turns[0].turn
    );
}

/// A taken own line's record may be let go once the landed rows hold its keys, and not before:
/// the box's skeleton hands a line's keys beside its node, so a pull that lands the line frees it.
#[test]
fn a_taken_own_line_is_free_once_its_keys_land() {
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let ada = suzatary_testkit::world::ada();
    let (owned, name) = sealed(
        &mut tab,
        say("Is the zephyr permit due this week?"),
        1,
        &fixed(17),
    );
    handed_over(&lines, &owned[0].node, &ada);
    let _ = heard(&mut tab, vec![(name, taken(&lines))]);
    let free = |tab: &HeldReplica| -> Vec<bool> {
        tab.own_taken()
            .into_iter()
            .filter(|(own, _)| *own.name() == name)
            .map(|(_, free)| free)
            .collect()
    };
    assert_eq!(free(&tab), [false], "taken, and its keys in no landed row");

    land(&mut tab, &lines, 1);
    assert_eq!(free(&tab), [true], "its keys landed with its node");
}

/// An erasure reaches a tab's own line as it reaches a landed one: the owner erases the tab's
/// question from another device, and the tab, which lands the skeleton and fetches no content,
/// holds the line's key no longer, and may let its own record go.
#[test]
fn an_own_line_erased_elsewhere_lets_its_key_go() {
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let ada = suzatary_testkit::world::ada();
    let (owned, name) = sealed(
        &mut tab,
        say("Is the zephyr permit due this week?"),
        1,
        &fixed(19),
    );
    let key_names: std::collections::BTreeSet<_> = owned[0].node.keys().into_keys().collect();
    handed_over(&lines, &owned[0].node, &ada);
    let _ = heard(&mut tab, vec![(name, taken(&lines))]);

    transcript::erase(
        lines.conversations(),
        &DEFAULT,
        key_names.clone(),
        suzatary_memory::secretary::erasure::Erasure::Asked { by: ada.clone() },
        at(2),
    )
    .expect("erased");
    // The skeleton lands with the keys the box still sends; no content is fetched.
    land(&mut tab, &lines, 1);

    let (_, read) = tab.reading();
    for key in &key_names {
        assert!(
            !read.key_ring().holds(key),
            "{key} still opens the erased words"
        );
    }
    let free: Vec<bool> = tab
        .own_taken()
        .into_iter()
        .filter(|(own, _)| *own.name() == name)
        .map(|(_, free)| free)
        .collect();
    assert_eq!(free, [true], "an erased line's record may go");
}

/// A question the box took, then erased and rewrote away in a later epoch, shows its words on no
/// device: neither one that slept through it, nor one opened after, which reads the old record
/// back beside rows that know nothing of the line.
#[test]
fn an_own_line_the_box_took_and_holds_no_more_shows_no_words() {
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let ada = suzatary_testkit::world::ada();
    let (owned, name) = sealed(
        &mut tab,
        say("Is the zephyr permit due this week?"),
        1,
        &fixed(23),
    );
    handed_over(&lines, &owned[0].node, &ada);
    let taking = taken(&lines);
    let _ = heard(&mut tab, vec![(name, taking)]);
    let record: Vec<_> = tab.own().iter().cloned().collect();

    let mut later = skeleton(&opened_box());
    later.epoch += 1;
    let _ = tab.start_over();
    take_piece(&mut tab, later.clone(), 2);
    let _ = tab.land();
    let mut opened = HeldReplica::default();
    take_piece(&mut opened, later, 1);
    let _ = opened.land();
    let _ = opened.take_own(&record);

    for (which, device) in [("asleep", &mut tab), ("opened after", &mut opened)] {
        if let Some(read) = device.transcript(&DEFAULT) {
            let shown = format!("{read:?}");
            assert!(!shown.contains("zephyr"), "{which}: {shown}");
        }
        let (_, read) = device.reading();
        for key in owned[0].node.keys().into_keys() {
            assert!(!read.key_ring().holds(&key), "{which}: {key} still opens");
        }
        assert!(device.stranded().is_empty(), "{which}: nothing is stranded");
        let free: Vec<bool> = device.own_taken().iter().map(|(_, free)| *free).collect();
        assert_eq!(free, [true], "{which}: the record may go");
    }
}

/// A line the box took and served back, whose receipt was lost, was taken: a device that starts over
/// does not ask it again.
#[test]
fn a_line_the_rows_held_is_taken_when_the_device_starts_over() {
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let (owned, _) = sealed(&mut tab, say("Is the kiln free?"), 1, &fixed(23));
    handed_over(&lines, &owned[0].node, &suzatary_testkit::world::ada());
    take_piece(&mut tab, skeleton(&lines), 2);
    let _ = tab.land();

    let mut later = skeleton(&opened_box());
    later.epoch += 1;
    let _ = tab.start_over();
    take_piece(&mut tab, later, 3);
    let _ = tab.land();
    assert!(tab.stranded().is_empty());
    assert!(tab.held().is_empty());
}

/// Each ruling by the name of the own line it is of.
fn names(
    rulings: Vec<(&OwnLine, suzatary_lines::secretary::held_replica::Ruling)>,
) -> Vec<(
    prodrome_data::event::Hash,
    suzatary_lines::secretary::held_replica::Ruling,
)> {
    rulings
        .into_iter()
        .map(|(own, ruling)| (*own.name(), ruling))
        .collect()
}

/// A ruling is of a line the box does not hold: an own line whose post's answer was lost after the
/// box took it reads `Unsent` until a pull lands it, and none after, whatever its answer says.
#[test]
fn a_line_the_rows_hold_has_no_ruling_whatever_its_answer() {
    use suzatary_lines::secretary::held_replica::Ruling;
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let ada = suzatary_testkit::world::ada();
    let (owned, name) = sealed(
        &mut tab,
        say("Is the zephyr permit due this week?"),
        1,
        &fixed(23),
    );
    assert_eq!(names(tab.rulings(&DEFAULT)), [(name, Ruling::Unsent)]);
    // The box takes it, and its answer never reaches the tab.
    handed_over(&lines, &owned[0].node, &ada);
    land_keyless(&mut tab, &lines, 1);
    assert_eq!(names(tab.rulings(&DEFAULT)), [], "the landed rows hold it");
}

/// A line the box refused for good leaves the tab's transcript at once, as it leaves the
/// skeleton's outlines: the reading is the box's again, and the words stay on the ruling. Before,
/// its print stayed among the prints every transcript reads, so a refused question still read as
/// a turn until the device evicted it.
#[test]
fn a_refused_own_line_leaves_the_tab_s_transcript() {
    use suzatary_lines::secretary::held_replica::Ruling;
    use suzatary_store::replica::writes::{Answer, Refusal};
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let held: Vec<_> = lines.lines.objects().expect("held").into_iter().collect();
    tab.lines.hold(
        held.iter()
            .map(|(name, object)| (*name, canonical_envelope(object).into_bytes()))
            .collect(),
        &[],
    );
    let (_, name) = sealed(
        &mut tab,
        say("Is the zephyr permit due this week?"),
        1,
        &fixed(29),
    );
    let turns = |tab: &mut HeldReplica| match tab.transcript(&DEFAULT) {
        Some(Whole::Read(Ok(read))) => read.stored().turns.len(),
        other => panic!("the tab reads {other:?}"),
    };
    assert_eq!(turns(&mut tab), 1, "the question reads at once");
    let never = Answer::Refused {
        kind: Refusal::Final,
        reason: "never".to_owned(),
    };
    let _ = heard(&mut tab, vec![(name, never)]);
    assert_eq!(turns(&mut tab), 0, "the refused question is no turn");
    assert!(
        matches!(names(tab.rulings(&DEFAULT)).as_slice(), [(n, Ruling::Refused { .. })] if *n == name),
        "its words stay on its ruling"
    );
}

/// A stop refused for good gives no words back, and is ruled all the same: the page names what the
/// box refused, where it once heard nothing of it.
#[test]
fn a_refused_stop_is_ruled_though_it_gives_no_words_back() {
    use suzatary_lines::secretary::held_replica::{Ruling, Sealing};
    use suzatary_lines::secretary::own_line::Act;
    use suzatary_store::replica::writes::{Answer, Refusal};
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let (_, name) = sealed(
        &mut tab,
        Sealing::Stop {
            conversation: DEFAULT.clone(),
        },
        1,
        &fixed(31),
    );
    let never = Answer::Refused {
        kind: Refusal::Final,
        reason: "never".to_owned(),
    };
    let _ = heard(&mut tab, vec![(name, never)]);
    assert!(
        matches!(names(tab.rulings(&DEFAULT)).as_slice(), [(n, Ruling::Declined { act: Act::Stop, .. })] if *n == name),
        "{:?}",
        names(tab.rulings(&DEFAULT))
    );
    // The shell tells a refusal as soon as it comes; the row stays until the person acts on it.
    let told = tab
        .rulings(&DEFAULT)
        .into_iter()
        .map(|(own, _)| own.print().to_owned())
        .collect();
    assert!(tab.releasable(&told).refused.is_empty());
    // The device's signature of the Stop rests on it: told too, and let go with the refusal.
    let signature = format!(
        "Signed(object='{}', key='{}', signature='{}')",
        name.to_hex(),
        "5".repeat(64),
        "6".repeat(128)
    );
    let own = OwnLine::read(signature, &std::collections::BTreeMap::new()).expect("a signature");
    let _ = tab.answer_own(|w| w.write(vec![own]));
    let told = tab
        .rulings(&DEFAULT)
        .into_iter()
        .map(|(own, _)| own.print().to_owned())
        .chain(tab.own().iter().map(|o| o.node.print().to_owned()))
        .collect();
    let released = tab.releasable(&told);
    let _ = tab.acted(&released.refused.iter().copied().collect());
    assert!(
        matches!(names(tab.rulings(&DEFAULT)).as_slice(), [(n, Ruling::Declined { .. })] if *n == name),
        "after the shell lets the signature go: {:?}",
        names(tab.rulings(&DEFAULT))
    );
    // A device that reads the row again reads the same.
    let mut again = pulled(&lines);
    let kept: Vec<_> = tab.own().iter().cloned().collect();
    let _ = again.take_own(&kept);
    assert!(
        matches!(names(again.rulings(&DEFAULT)).as_slice(), [(n, Ruling::Declined { act: Act::Stop, .. })] if *n == name),
        "{:?}",
        names(again.rulings(&DEFAULT))
    );
}

/// An edit's question refused for good gives its words back as an edit of the question it edited,
/// so the composer takes them back in its editing mode and Send seals a fresh pair.
#[test]
fn a_refused_edit_gives_its_words_back_as_an_edit() {
    use suzatary_lines::secretary::held_replica::Ruling;
    use suzatary_store::replica::writes::{Answer, Refusal};
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let (_, asked) = sealed(&mut tab, say("Is the zephyr permit due?"), 1, &fixed(31));
    let (owned, again) = sealed(
        &mut tab,
        Sealing::Again {
            conversation: DEFAULT.clone(),
            question: asked,
            how: AskedAgain::Edit(question("Is the zephyr permit due this week?")),
            seen: vec![asked],
        },
        2,
        &fixed(37),
    );
    let edited = owned
        .iter()
        .find(|own| own.node.rests_on().contains(&again))
        .map(|own| *own.node.name())
        .expect("the edit's question");
    let never = Answer::Refused {
        kind: Refusal::Final,
        reason: "never".to_owned(),
    };
    let _ = heard(&mut tab, vec![(edited, never)]);
    let ruled = names(tab.rulings(&DEFAULT));
    assert!(
        ruled.iter().any(|(name, ruling)| *name == edited
            && matches!(ruling, Ruling::Refused { words: suzatary_lines::secretary::own_line::Words::Edit { question, text, .. }, .. }
                if *question == asked && text == "Is the zephyr permit due this week?")),
        "{ruled:?}"
    );
}

/// A refused topic is defined by what the device wrote: a conversation whose opening is one of its
/// own lines refused for good. Its opening's title and the question resting on it are elsewhere; a
/// refused question of a conversation the device holds is not, and is not after the rows start
/// over either, when they lack it. A refused line the rows hold all the same has no ruling.
#[test]
fn a_refused_topic_is_one_whose_opening_this_device_wrote() {
    use suzatary_store::replica::writes::{Answer, Refusal};
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let ada = suzatary_testkit::world::ada();
    let (begun, opening) = sealed(
        &mut tab,
        Sealing::Open {
            title: Some(Title::new("Permits").expect("a title")),
        },
        1,
        &fixed(31),
    );
    let topic = begun
        .iter()
        .find_map(|own| own.node.conversation())
        .expect("its conversation")
        .to_owned();
    sealed(
        &mut tab,
        Sealing::Say {
            conversation: ConversationId::new(topic.clone()).expect("an id"),
            question: question("Is the permit due?"),
        },
        1,
        &fixed(35),
    );
    let (_, held_question) = sealed(
        &mut tab,
        Sealing::Say {
            conversation: DEFAULT.clone(),
            question: question("And the fee?"),
        },
        2,
        &fixed(41),
    );
    let never = |name: &prodrome_data::event::Hash| {
        (
            *name,
            Answer::Refused {
                kind: Refusal::Final,
                reason: "say something".to_owned(),
            },
        )
    };
    let _ = heard(&mut tab, vec![never(&opening), never(&held_question)]);
    assert_eq!(
        tab.refused_topics(Seeking::First)
            .keys()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        [topic.as_str()],
        "the held conversation's refused question is no refused topic"
    );
    let _ = tab.start_over();
    let words: std::collections::BTreeSet<_> = tab
        .rulings(&ConversationId::new(topic.clone()).expect("an id"))
        .into_iter()
        .map(|(own, _)| *own.name())
        .collect();
    let _ = tab.acted(&words);
    assert!(
        tab.refused_topics(Seeking::First).is_empty(),
        "a refused topic whose words the person acted on whole is absent"
    );

    // Another tab's post took the held question all the same: the rows hold it, and it has no ruling.
    let mut fresh = pulled(&lines);
    let (owned, name) = sealed(
        &mut fresh,
        Sealing::Say {
            conversation: DEFAULT.clone(),
            question: question("Is the deed signed?"),
        },
        3,
        &fixed(51),
    );
    let _ = heard(&mut fresh, vec![never(&name)]);
    assert_eq!(
        fresh.rulings(&DEFAULT).len(),
        1,
        "refused, and the rows lack it"
    );
    handed_over(&lines, &owned[0].node, &ada);
    fresh
        .piece(
            skeleton(&lines),
            suzatary_memory::secretary::key_ring::KeyRing::default(),
            1,
        )
        .expect("a piece");
    let _ = fresh.land();
    assert!(fresh.holds(&name));
    assert!(
        fresh.rulings(&DEFAULT).is_empty(),
        "a line the rows hold has no ruling"
    );
}

/// A tab that missed the wake of a let-go never posts the record again nor keeps it unsent: one tab
/// is told of a refused question, the person acts on it, and the tab lets it go; another, which
/// read the question from the row before its refusal, reads the act before it seals, so the
/// question is refused for good to it too ([`suzatary_lines::secretary::held_replica::LET_GO`]):
/// it posts nothing of it, and its new question rests on what the conversation holds instead.
#[test]
fn a_tab_that_missed_a_let_go_never_posts_it_again() {
    use std::collections::BTreeSet;
    use suzatary_store::replica::writes::{Answer, Fit, Refusal};
    let lines = opened_box();
    let mut first = pulled(&lines);
    let (_, refused) = sealed(&mut first, say("Is the permit due?"), 1, &fixed(81));
    // The second tab reads the row before the box's refusal reaches it: to it the line is unsent.
    let mut second = pulled(&lines);
    let _ = second.take_own(&first.own().iter().cloned().collect::<Vec<_>>());
    let _ = heard(
        &mut first,
        vec![(
            refused,
            Answer::Refused {
                kind: Refusal::Final,
                reason: "never".to_owned(),
            },
        )],
    );
    let acted: BTreeSet<_> = [refused].into();
    let _ = first.acted(&acted);
    let released = first.releasable(&BTreeSet::new());
    assert_eq!(released.refused, acted, "let go as refused, by name");
    // The second reads the row, which no longer holds it, and the acts, as a seal does.
    let _ = second.acted(&acted);
    let posts = |tab: &HeldReplica| -> Vec<prodrome_data::event::Hash> {
        tab.unsent(
            Fit {
                most: 1000,
                bytes: usize::MAX,
            },
            |_| 1,
        )
        .into_iter()
        .flatten()
        .map(|own| *own.name())
        .collect()
    };
    assert!(!posts(&second).contains(&refused), "never posted again");
    let (owned, asked) = sealed(&mut second, say("And the fee?"), 2, &fixed(91));
    let new = owned
        .iter()
        .find(|own| *own.node.name() == asked)
        .expect("the new line");
    assert!(
        !new.node.rests_on().contains(&refused),
        "it rests on what the conversation holds"
    );
    assert!(
        owned.iter().all(|own| *own.node.name() != refused),
        "nothing of the refused question is kept again: {owned:?}"
    );
    assert!(posts(&second).contains(&asked));
    assert!(!posts(&second).contains(&refused));
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(48))]

    /// The core alone answers which own records the device may let go, and a reload of what the
    /// device keeps after it let them go reads the same: for a topic begun with no name and the
    /// three questions that rest on it in a chain, any of them refused, told of and acted on in any
    /// measure, no record goes while a line resting on it is still held back, every refused line
    /// that gives words back stays ruled until the person acts on it, and the reloaded tab, asked
    /// again, lets go of nothing a line it keeps rests on.
    #[test]
    fn no_refused_record_goes_while_a_line_resting_on_it_is_held_back(
        refused in proptest::collection::vec(proptest::prelude::any::<bool>(), 4),
        told in proptest::collection::vec(proptest::prelude::any::<bool>(), 4),
        acted in proptest::collection::vec(proptest::prelude::any::<bool>(), 4),
    ) {
        use std::collections::BTreeSet;
        use suzatary_store::replica::writes::{Answer, Refusal};
        let lines = opened_box();
        let mut tab = pulled(&lines);
        let question = |n: usize| question(&format!("question {n}"));
        // The opening (no name, so no words) and the chain of questions resting on it, in order.
        let (begun, opening) = sealed(&mut tab, Sealing::Open { title: None }, 1, &fixed(61));
        let topic = suzatary_base::conversation_id::ConversationId::new(
            begun.iter().find_map(|own| own.node.conversation()).expect("its conversation"),
        )
        .expect("an id");
        let (_, first) = sealed(&mut tab, Sealing::Say { conversation: topic.clone(), question: question(0) }, 1, &fixed(62));
        let mut chain = vec![opening, first];
        // Four records deep on purpose: the opening, its question, and two questions over it.
        for n in 1..3usize {
            let (_, name) = sealed(&mut tab, Sealing::Say { conversation: topic.clone(), question: question(n) }, 2 + u32::try_from(n).expect("small"), &fixed(70 + u8::try_from(n).expect("small")));
            chain.push(name);
        }
        let never = Answer::Refused { kind: Refusal::Final, reason: "never".to_owned() };
        let _ = heard(&mut tab,
            chain.iter().zip(&refused).filter(|(_, r)| **r).map(|(name, _)| (*name, never.clone())).collect(),
        );
        let prints: BTreeMap<_, _> = tab.own().iter().map(|own| (*own.node.name(), own.node.print().to_owned())).collect();
        let told: BTreeSet<String> = chain.iter().zip(&told).filter(|(_, t)| **t).map(|(name, _)| prints[name].clone()).collect();
        let acted: BTreeSet<prodrome_data::event::Hash> = chain.iter().zip(&acted).filter(|(_, a)| **a).map(|(name, _)| *name).collect();
        let _ = tab.acted(&acted);
        let going = tab.releasable(&told).prints;
        let held_back: BTreeSet<_> = tab.own().refusals().into_iter().map(|(own, _, _)| *own.name()).collect();

        // No record goes while a line still held back rests on it.
        for own in tab.own().iter() {
            if !held_back.contains(own.node.name()) || going.contains(own.node.print()) {
                continue;
            }
            // A line rests on its genesis too, which is no own record.
            for print in own.node.rests_on().iter().filter_map(|parent| prints.get(parent)) {
                proptest::prop_assert!(!going.contains(print), "a parent of a line still held back goes");
            }
        }
        // The device keeps what does not go, and a reload reads the same rulings.
        let mut reloaded = pulled(&lines);
        let kept: Vec<_> = tab.own().iter().filter(|own| !going.contains(own.node.print())).cloned().collect();
        let _ = reloaded.take_own(&kept);
        let _ = reloaded.acted(&acted);
        let ruled: BTreeSet<_> = names(reloaded.rulings(&topic))
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        for name in &chain {
            let worded = name != &chain[0];
            if held_back.contains(name) && worded && !acted.contains(name) {
                proptest::prop_assert!(ruled.contains(name), "a refused question not acted on is ruled after a reload");
                proptest::prop_assert!(!going.contains(&prints[name]));
            }
        }
        // The reloaded tab asked again: what it keeps rests on nothing either answer let go.
        let again = reloaded.releasable(&told).prints;
        let gone: BTreeSet<&String> = going.iter().chain(&again).collect();
        for own in reloaded.own().iter().filter(|own| !gone.contains(&own.node.print().to_owned())) {
            for print in own.node.rests_on().iter().filter_map(|parent| prints.get(parent)) {
                proptest::prop_assert!(!gone.contains(print), "a line kept rests on a record let go");
            }
        }
    }
}

/// One step of two tabs over the device's row, as the tab's worker takes it.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// The row read into the tab's core and settled: its records, then its acts, then what the
    /// core lets go removed, the refused ones kept as acted on.
    Settle,
    /// The row read, a question sealed over what the tab holds, and kept in the row.
    Seal,
    /// The row read, the latest question either tab sealed asked again over itself, in new
    /// words (`true`) or as it was, and kept in the row.
    Again(bool),
    /// The box refuses the tab's first unsent question for good, and the tab keeps the answer; the
    /// person acts on it at once (`true`), or not yet.
    Refuse(bool),
    /// The box takes the tab's first unsent question it can take; the answer reaches the tab, or
    /// is lost (`true`).
    Take(bool),
    /// The tab lands what the box serves, with its keys.
    Land,
    /// The tab hands over what it holds unsent, after reading the row.
    Post,
    /// The person acts on every refusal with words the tab shows.
    Act,
}

fn step() -> impl proptest::strategy::Strategy<Value = (usize, Step)> {
    use proptest::prelude::*;
    (
        0usize..2,
        prop_oneof![
            Just(Step::Settle),
            Just(Step::Seal),
            any::<bool>().prop_map(Step::Again),
            any::<bool>().prop_map(Step::Refuse),
            any::<bool>().prop_map(Step::Take),
            Just(Step::Land),
            Just(Step::Post),
            Just(Step::Act),
        ],
    )
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(1000))]

    /// For any order of two tabs' reads, seals (questions, regenerates and edits), takings (the
    /// answer lost or not), refusals,
    /// landings and acts over one row: no record stays in the row whose line the rows hold once
    /// its keys are held, whatever answer it carries; no record let go as refused is posted again
    /// by either tab; every refusal for good with words the person has not acted on stays ruled
    /// and is let go by no settle; the box takes every line a tab hands over whose parents it
    /// holds; and every line a tab seals rests on parents none of which lies beneath another, once
    /// the box holds them all.
    #[test]
    fn two_tabs_over_one_row_keep_no_taken_record_and_post_no_let_go_one(
        steps in proptest::collection::vec(step(), 1..24),
    ) {
        two_tabs(steps)?;
    }
}

/// The case the law above found: tab one seals P, then A on P; the box takes P and the answer is
/// lost; tab one lands P and lets P's record go. Tab two reads the row and finds A alone, not the
/// line it rests on, so it seals nothing until a pull brings P, and then seals over A alone;
/// before, it sealed C over A and the opening, which P already rests on, and the box took C.
#[test]
fn a_tab_that_lacks_what_a_line_rests_on_seals_nothing_over_it() {
    let sealed = two_tabs(vec![
        (0, Step::Seal),
        (0, Step::Seal),
        (0, Step::Take(true)),
        (0, Step::Land),
        (0, Step::Settle),
        (1, Step::Seal),
        (0, Step::Take(false)),
        (1, Step::Take(false)),
        (1, Step::Land),
        (1, Step::Seal),
        (1, Step::Take(false)),
    ])
    .expect("the law holds");
    let [p, a, d] = sealed.as_slice() else {
        panic!("tab one's two lines, then tab two's once it pulled: {sealed:?}");
    };
    assert!(a.rests_on().contains(p.name()));
    assert!(
        d.rests_on().contains(a.name()) && !d.rests_on().contains(p.name()),
        "tab two's line rests on A, and on nothing beneath it: {:?}",
        d.rests_on()
    );
}

#[expect(
    clippy::too_many_lines,
    reason = "one law: the two tabs, the row, the box, each step"
)]
/// The law over `steps`: the lines the tabs sealed, in order.
fn two_tabs(
    steps: Vec<(usize, Step)>,
) -> Result<Vec<OwnLine>, proptest::test_runner::TestCaseError> {
    use std::collections::BTreeSet;
    use suzatary_store::replica::writes::{Answer, Fit, Refusal, Writes};
    let lines = opened_box();
    let ada = suzatary_testkit::world::ada();
    let mut tabs = [pulled(&lines), pulled(&lines)];
    let mut row: Writes<OwnLine> = Writes::default();
    let mut acted_row: BTreeSet<prodrome_data::event::Hash> = BTreeSet::new();
    let mut told: BTreeSet<String> = BTreeSet::new();
    let mut let_go: BTreeSet<prodrome_data::event::Hash> = BTreeSet::new();
    let mut sealed: Vec<OwnLine> = Vec::new();
    let fit = Fit {
        most: 1000,
        bytes: usize::MAX,
    };
    let unsent_lines = |tab: &HeldReplica| -> Vec<OwnLine> {
        tab.unsent(fit, |_| 1)
            .into_iter()
            .flatten()
            .filter(|own| matches!(own, OwnLine::Line { .. }))
            .cloned()
            .collect()
    };
    let read = |tab: &mut HeldReplica,
                row: &Writes<OwnLine>,
                acted_row: &BTreeSet<prodrome_data::event::Hash>| {
        let _ = tab.take_own(&row.iter().cloned().collect::<Vec<_>>());
        let _ = tab.acted(acted_row);
    };
    let held = || -> BTreeSet<prodrome_data::event::Hash> {
        lines
            .lines
            .objects()
            .expect("held")
            .into_iter()
            .map(|(n, _)| n)
            .collect()
    };
    for (n, (t, step)) in steps.into_iter().enumerate() {
        let seq = u8::try_from(n).expect("few steps");
        match step {
            Step::Settle => {
                read(&mut tabs[t], &row, &acted_row);
                // Every refusal for good with words the person has not acted on stays ruled.
                let worded: Vec<OwnLine> = tabs[t]
                    .own()
                    .refusals()
                    .into_iter()
                    .filter(|(own, _, _)| own.words().is_some() && !tabs[t].holds(own.name()))
                    .filter(|(own, _, _)| !acted_row.contains(own.name()))
                    .map(|(own, _, _)| own.clone())
                    .collect();
                let ruled = names(tabs[t].rulings(&DEFAULT));
                let released = tabs[t].releasable(&told);
                for own in &worded {
                    use suzatary_lines::secretary::held_replica::Ruling;
                    proptest::prop_assert!(
                        ruled.iter().any(|(name, ruling)| name == own.name()
                            && matches!(ruling, Ruling::Refused { .. })),
                        "a refusal with words not acted on is not ruled"
                    );
                    proptest::prop_assert!(
                        !released.prints.contains(own.print())
                            && !released.refused.contains(own.name()),
                        "a refusal with words not acted on is let go"
                    );
                }
                acted_row.extend(released.refused.iter().copied());
                let_go.extend(released.refused);
                row = Writes::of(
                    &row.iter()
                        .filter(|own| !released.prints.contains(own.node.print()))
                        .cloned()
                        .collect::<Vec<_>>(),
                );
                // Nothing whose line this tab's rows hold stays, whatever its answer: a landing
                // holds a line's keys beside its node.
                for own in row.iter() {
                    proptest::prop_assert!(
                        !tabs[t].holds(own.node.name()),
                        "a record the rows hold stayed, answered {:?}",
                        own.answer
                    );
                }
            }
            Step::Seal => {
                read(&mut tabs[t], &row, &acted_row);
                if let Ok((owned, _)) = kept(
                    &mut tabs[t],
                    say(&format!("question {n}")),
                    1 + u32::from(seq),
                    &fixed(seq.wrapping_mul(7).wrapping_add(3)),
                ) {
                    sealed.extend(owned.iter().take(1).map(|own| own.node.clone()));
                    row.apply(&owned);
                }
            }
            Step::Again(edit) => {
                read(&mut tabs[t], &row, &acted_row);
                let Some(asked) = sealed
                    .iter()
                    .rev()
                    .find(|own| own.drawn_on() == own.name())
                    .map(|own| *own.name())
                else {
                    continue;
                };
                let how = if edit {
                    AskedAgain::Edit(question(&format!("edited {n}")))
                } else {
                    AskedAgain::Regenerate
                };
                if let Ok((owned, _)) = kept(
                    &mut tabs[t],
                    Sealing::Again {
                        conversation: DEFAULT.clone(),
                        question: asked,
                        how,
                        seen: vec![asked],
                    },
                    1 + u32::from(seq),
                    &fixed(seq.wrapping_mul(7).wrapping_add(3)),
                ) {
                    sealed.extend(owned.iter().take(1).map(|own| own.node.clone()));
                    row.apply(&owned);
                }
            }
            Step::Refuse(act) => {
                if let Some(line) = unsent_lines(&tabs[t]).first() {
                    // The box answers as its door does: a line it holds is taken already, and a
                    // taken line has no ruling to act on.
                    if held().contains(line.name()) {
                        let (moved, _) = heard(&mut tabs[t], vec![(*line.name(), taken(&lines))]);
                        row.apply(&moved);
                        continue;
                    }
                    told.insert(line.print().to_owned());
                    let never = Answer::Refused {
                        kind: Refusal::Final,
                        reason: "never".to_owned(),
                    };
                    let (moved, _) = heard(&mut tabs[t], vec![(*line.name(), never)]);
                    row.apply(&moved);
                    if act {
                        let names: BTreeSet<_> = [*line.name()].into();
                        acted_row.extend(names.iter().copied());
                        let _ = tabs[t].acted(&names);
                    }
                }
            }
            Step::Post => {
                // A hand-over reads the row first; what it posts is what the tab holds unsent.
                read(&mut tabs[t], &row, &acted_row);
                for line in unsent_lines(&tabs[t]) {
                    proptest::prop_assert!(
                        !let_go.contains(line.name()),
                        "a record let go as refused is posted again"
                    );
                }
            }
            Step::Take(lost) => {
                read(&mut tabs[t], &row, &acted_row);
                let held = held();
                let takeable = unsent_lines(&tabs[t])
                    .into_iter()
                    .find(|line| line.rests_on().iter().all(|p| held.contains(p)));
                if let Some(line) = takeable {
                    // The door's answer: taken (and that answer lost, or not), or refused by the
                    // rule, as a regenerate of a question with no answer is.
                    let answers = crate::scene::handed(&lines, std::slice::from_ref(&line), &ada);
                    let taken = answers
                        .iter()
                        .all(|(_, answer)| matches!(answer, Answer::Taken { .. }));
                    if !taken {
                        told.insert(line.print().to_owned());
                    }
                    if !lost || !taken {
                        let (moved, _) = heard(&mut tabs[t], answers);
                        row.apply(&moved);
                    }
                }
            }
            Step::Land => land(&mut tabs[t], &lines, u64::from(seq) + 1),
            Step::Act => {
                use suzatary_lines::secretary::held_replica::Ruling;
                let names: BTreeSet<_> = names(tabs[t].rulings(&DEFAULT))
                    .into_iter()
                    .filter(|(_, r)| matches!(r, Ruling::Refused { .. }))
                    .map(|(name, _)| name)
                    .collect();
                acted_row.extend(names.iter().copied());
                let _ = tabs[t].acted(&names);
            }
        }
    }
    // Every line sealed whose parents the box holds rests on no parent beneath another.
    let dag: prodrome_dag::dag::Dag<LineEvent> =
        lines.lines.objects().expect("held").into_iter().collect();
    for line in &sealed {
        let parents = line.rests_on();
        if parents.iter().all(|p| dag.objects().contains_key(p)) {
            // Its deps: what it rests on, less the genesis every line names.
            let deps: Vec<_> = parents
                .iter()
                .filter(|p| !matches!(dag.get(p), Some(Envelope::Genesis(_))))
                .collect();
            for parent in &deps {
                let beneath = dag.closure(
                    deps.iter()
                        .filter(|other| *other != parent)
                        .map(|other| *(*other)),
                );
                proptest::prop_assert!(
                    !beneath.contains(*parent),
                    "{} rests on {parent}, which another of its parents rests on",
                    line.name()
                );
            }
        }
    }
    Ok(sealed)
}

/// A question refused for good in a topic the box held and another device then erased has a page:
/// the topic is a refused topic, its words come back, and acting on them lets the record go.
#[test]
fn a_refused_question_of_an_erased_topic_has_a_page() {
    use suzatary_store::replica::writes::{Answer, Refusal};
    let lines = opened_box();
    let ada = suzatary_testkit::world::ada();
    let mut other = pulled(&lines);
    let (begun, _) = sealed(
        &mut other,
        Sealing::Open {
            title: Some(Title::new("Permits").expect("a title")),
        },
        1,
        &fixed(31),
    );
    let topic = ConversationId::new(
        begun
            .iter()
            .find_map(|own| own.node.conversation())
            .expect("its conversation"),
    )
    .expect("an id");
    for own in &begun {
        handed_over(&lines, &own.node, &ada);
    }
    let mut tab = pulled(&lines);
    let (_, asked) = sealed(
        &mut tab,
        Sealing::Say {
            conversation: topic.clone(),
            question: question("Is the permit due?"),
        },
        2,
        &fixed(35),
    );
    let (_, held) = sealed(
        &mut tab,
        Sealing::Say {
            conversation: DEFAULT.clone(),
            question: question("And the fee?"),
        },
        3,
        &fixed(41),
    );
    let never = |name| {
        (
            name,
            Answer::Refused {
                kind: Refusal::Final,
                reason: "say something".to_owned(),
            },
        )
    };
    let _ = heard(&mut tab, vec![never(asked), never(held)]);
    assert!(
        tab.refused_topics(Seeking::Pulled).is_empty(),
        "the rows hold the topic"
    );

    // Another device erases the topic: the box serves none of it, and the rows lose it.
    let _ = tab.start_over();
    assert!(
        tab.refused_topics(Seeking::First).is_empty(),
        "before a pull the box may still hold both, so the first look asks the box"
    );
    land(&mut tab, &opened_box(), 2);
    assert!(
        tab.refused_topics(Seeking::First).is_empty(),
        "another device opened it, so the first look still asks the box"
    );
    assert!(
        tab.refused_topics(Seeking::Pulled).contains_key(&topic),
        "after a whole pull the topic gives its words back"
    );
    let words: std::collections::BTreeSet<_> = tab
        .rulings(&topic)
        .into_iter()
        .map(|(own, _)| *own.name())
        .collect();
    assert_eq!(words, [asked].into(), "the refused question's words");
    let _ = tab.acted(&words);
    assert!(tab.refused_topics(Seeking::Pulled).is_empty());
    assert!(tab.rulings(&topic).is_empty(), "the record goes");
}

/// A line that rests on one the box took and a rewrite then took away is to be sealed again,
/// whichever reaches the tab first: the later epoch's rows, or the device's record that the box
/// took the line below. The line the box took is never among them.
#[test]
fn a_line_over_one_a_rewrite_took_away_is_stranded_in_either_order() {
    let lines = opened_box();
    let mut tab = pulled(&lines);
    let ada = suzatary_testkit::world::ada();
    let (owned, first) = sealed(&mut tab, say("Is the permit due?"), 1, &fixed(17));
    handed_over(&lines, &owned[0].node, &ada);
    let epoch = skeleton(&lines).epoch;
    let _ = heard(&mut tab, vec![(first, Answer::Taken { epoch })]);
    let (_, second) = sealed(&mut tab, say("And the fee?"), 2, &fixed(27));
    let (_, third) = sealed(&mut tab, say("And the form?"), 3, &fixed(37));
    let row: Vec<_> = tab.own().iter().cloned().collect();
    assert_eq!(tab.stranded(), [], "the box may hold it, unpulled");

    let mut rewritten = skeleton(&opened_box());
    rewritten.epoch += 1;
    let mut records_first = pulled(&lines);
    let _ = records_first.take_own(&row);
    let _ = records_first.start_over();
    assert_eq!(records_first.stranded(), [], "the epoch is not whole");
    take_piece(&mut records_first, rewritten.clone(), 3);
    let _ = records_first.land();
    let mut rows_first =
        HeldReplica::pulled(|_| Ok::<_, NotAnAnswer>(rewritten.clone())).expect("the tab pulled");
    let _ = rows_first.take_own(&row);
    assert_eq!(
        records_first.stranded(),
        [second, third],
        "the records, then the epoch"
    );
    assert_eq!(
        rows_first.stranded(),
        [second, third],
        "the epoch, then the records"
    );
    let _ = rows_first.acted(&[second].into());
    assert_eq!(rows_first.stranded(), [third], "one acted on is dealt with");
}

/// A pulled tab holding the prints of a question the box took, its piece taken and not yet
/// landed, with no key if `keyless`.
fn asked_and_not_landed(keyless: bool) -> HeldReplica {
    let lines = opened_box();
    let mut tab = pulled(&lines);
    transcript::push(
        lines.conversations(),
        &DEFAULT,
        &Entry::Said {
            at: at(2),
            turn: Spoken::person(
                "is the zephyr permit due?".to_owned(),
                Vec::new(),
                Vec::new(),
            ),
            by: None,
        },
    )
    .expect("said");
    if keyless {
        tab.piece(skeleton(&lines), KeyRing::default(), 1)
            .expect("a piece");
    } else {
        take_piece(&mut tab, skeleton(&lines), 1);
    }
    let names: Vec<_> = lines
        .lines
        .objects()
        .expect("held")
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let prints = names
        .iter()
        .zip(lines.lines.literals(&names).expect("reads"))
        .filter_map(|(name, literal)| Some((*name, literal?.into_bytes())))
        .collect();
    tab.lines.hold(prints, &[]);
    tab
}

/// The conversation's last turn, read whole.
fn last(tab: &mut HeldReplica) -> Turn {
    match tab.transcript(&DEFAULT) {
        Some(Whole::Read(Ok(read))) => read.stored().turns.last().expect("a turn").turn.clone(),
        other => panic!("the tab reads the conversation whole: {other:?}"),
    }
}

/// The tab's last turn, the one question said after it pulled, read while the piece naming its
/// line, sent with its keys or `keyless`, is held and not yet landed, its content taken, and read
/// again once the piece is landed.
fn read_before_and_after_landing(keyless: bool) -> (Turn, Turn) {
    let mut tab = asked_and_not_landed(keyless);
    let before = last(&mut tab);
    let _ = tab.land();
    (before, last(&mut tab))
}

#[test]
fn words_that_come_before_their_line_lands_are_not_read_as_lost() {
    let (before, after) = read_before_and_after_landing(false);
    for turn in [before, after] {
        assert!(
            matches!(&turn, Turn::Person { text, .. } if text == "is the zephyr permit due?"),
            "{turn:?}"
        );
    }
}

#[test]
fn a_line_the_box_answers_with_no_key_reads_as_lost() {
    let (before, after) = read_before_and_after_landing(true);
    for turn in [before, after] {
        assert!(
            matches!(&turn, Turn::Erased { words, .. }
                if words.iter().all(|word| matches!(word, Words::Gone { gone: Gone::Missing }))),
            "{turn:?}"
        );
    }
}

#[test]
fn a_replica_started_over_reads_no_line_before_the_box_answers_for_it() {
    let mut tab = asked_and_not_landed(false);
    let _ = tab.land();
    let _ = tab.start_over();
    match tab.transcript(&DEFAULT) {
        None => {}
        Some(Whole::Read(Ok(read))) => assert!(read.stored().turns.is_empty()),
        other => panic!("no line is read: {other:?}"),
    }
}
