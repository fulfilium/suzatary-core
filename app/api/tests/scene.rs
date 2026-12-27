//! The box and its tabs as the laws over a hand-over state them: a box holding the secretary's
//! opening, a tab that pulled it, the skeleton the box serves, the lines a tab seals, and the
//! hand-over of those through the lines' rule, answered line by line as a tab is answered.

use std::collections::BTreeMap;

use prodrome_data::event::{Envelope, Hash, canonical_envelope};
use prodrome_data::literal::Datetime;
use prodrome_store::store::frontier::{Frontiers, KEPT, Since};
use suzatary_api::routes::{self, Books, Cut};
use suzatary_api::sync::Holding;
use suzatary_base::capability::Entropy;
use suzatary_base::conversation_id::DEFAULT;
use suzatary_conversations::secretary::store::{Entry, Kind};
use suzatary_lines::secretary::held_replica::{
    HeldReplica, NotAnAnswer, NotSealed, Question, Sealing,
};
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_lines::secretary::lines_rule::{LinesRule, SlotKeys};
use suzatary_lines::secretary::own_line::OwnLine;
use suzatary_lines::secretary::transcript;
use suzatary_lines::wire::lines::SkeletonPayload;
use suzatary_memory::secretary::key_ring::KeyRing;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_memory::secretary::words::Words;
use suzatary_signatures::wire::signatures::RefusalKind;
use suzatary_store::admission::Beside as _;
use suzatary_store::replica::held::Node as _;
use suzatary_store::replica::writes::{Answer, Fit, Own, Refusal};
use suzatary_store::store::{Doc as _, Prodrome as _, Reads as _};
use suzatary_stores::stores::conversations::InMemory;

use crate::kit::{ON_A_DEVICE, TRUSTING, at};

pub fn secretary_opening<T>() -> Entry<T> {
    Entry::Opened {
        at: at(0),
        title: Words::kept("Secretary".to_owned()),
        model: "a-cli/small".to_owned(),
        kind: Kind::Default,
    }
}

/// A box holding the default conversation's opening alone.
pub fn opened_box() -> InMemory {
    let lines = InMemory::default();
    transcript::start(lines.conversations(), &DEFAULT, &secretary_opening()).expect("opened");
    lines
}

/// A tab that pulled the box's skeleton.
pub fn pulled(lines: &InMemory) -> HeldReplica {
    HeldReplica::pulled(|_| Ok::<_, NotAnAnswer>(skeleton(lines))).expect("the tab pulled")
}

/// What a pull reads beside the lines: the box's epochs and frontier records.
pub struct Ledgers {
    epochs: suzatary_signatures::epoch::Epochs,
    pub frontiers: Frontiers,
}

impl Ledgers {
    pub fn new() -> Self {
        Self {
            epochs: suzatary_signatures::epoch::Epochs::remembered(),
            frontiers: Frontiers::remembered(KEPT),
        }
    }

    pub fn books(&self) -> Books<'_> {
        Books {
            epochs: &self.epochs,
            frontiers: &self.frontiers,
        }
    }
}

/// The box's answer to a pull from `since` at `now`, cut as `cut`.
pub fn skeleton_at(
    books: Books<'_>,
    conversations: suzatary_lines::secretary::conversations::Conversations<'_>,
    since: &Since,
    now: Datetime,
    cut: Cut,
) -> SkeletonPayload {
    routes::lines_skeleton(conversations, since, books, now, cut).expect("the skeleton")
}

/// The box's skeleton, whole.
pub fn skeleton(lines: &InMemory) -> SkeletonPayload {
    let ledgers = Ledgers::new();
    skeleton_at(
        ledgers.books(),
        lines.conversations(),
        &Since::Nothing,
        at(59),
        Cut::Whole,
    )
}

/// `piece` taken by `replica` with the keys it sends.
pub fn take_piece(replica: &mut HeldReplica, piece: SkeletonPayload, fetched: u64) {
    let given = piece
        .keys
        .iter()
        .map(|(name, key)| (KeyName::new(name.clone()).expect("a key name"), key.clone()))
        .collect();
    replica
        .piece(piece, KeyRing::of(&given), fetched)
        .expect("a piece");
}

/// The tab lands what the box serves, with its keys, as the `seq`th piece.
pub fn land(tab: &mut HeldReplica, lines: &InMemory, seq: u64) {
    take_piece(tab, skeleton(lines), seq);
    let _ = tab.land();
}

/// The tab lands what the box serves with no key beside it, as a receipt lands a line.
pub fn land_keyless(tab: &mut HeldReplica, lines: &InMemory, seq: u64) {
    tab.piece(skeleton(lines), KeyRing::default(), seq)
        .expect("a piece");
    let _ = tab.land();
}

/// [`land`], and the tab reads every line the box holds.
pub fn land_and_read(tab: &mut HeldReplica, lines: &InMemory, seq: u64) {
    land(tab, lines, seq);
    let names: Vec<Hash> = lines
        .lines
        .objects()
        .expect("held")
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let prints: Vec<_> = names
        .iter()
        .zip(lines.lines.literals(&names).expect("reads"))
        .filter_map(|(name, literal)| Some((*name, literal?.into_bytes())))
        .collect();
    tab.lines.hold(prints, &[]);
}

pub fn question(text: &str) -> Question {
    Question {
        text: text.to_owned(),
        references: Vec::new(),
        attachments: Vec::new(),
        seat: suzatary_signatures::signatures::Seat::Device,
    }
}

/// A question on the default conversation.
pub fn say(text: &str) -> Sealing {
    Sealing::Say {
        conversation: DEFAULT.clone(),
        question: question(text),
    }
}

/// `sealing` sealed by `tab` for Ada at second `second` and held there: the writes it moved, and the
/// name of the one the sealing is of.
pub fn kept(
    tab: &mut HeldReplica,
    sealing: Sealing,
    second: u32,
    entropy: &dyn Entropy,
) -> Result<(Vec<Own<OwnLine>>, Hash), NotSealed> {
    let lines = tab.seal(
        sealing,
        at(second),
        &suzatary_testkit::world::ada(),
        entropy,
    )?;
    let name = *lines[0].name();
    let owned = tab.writing(lines);
    tab.take_own(&owned);
    Ok((owned, name))
}

/// [`kept`] of a sealing the tab can write.
pub fn sealed(
    tab: &mut HeldReplica,
    sealing: Sealing,
    second: u32,
    entropy: &dyn Entropy,
) -> (Vec<Own<OwnLine>>, Hash) {
    kept(tab, sealing, second, entropy).expect("sealed")
}

/// What `tab` holds unsent, as the lines of a hand-over.
pub fn unsent_lines(tab: &HeldReplica) -> Vec<OwnLine> {
    let fit = Fit {
        most: 1000,
        bytes: usize::MAX,
    };
    tab.unsent(fit, |_| 1)
        .into_iter()
        .flatten()
        .filter(|own| matches!(own, OwnLine::Line { .. }))
        .cloned()
        .collect()
}

/// `own` beside the phone's signature of it, as a tab posts it.
pub fn signed_objects(own: &OwnLine) -> [String; 2] {
    let signed: Envelope<LineEvent> = Envelope::Signed(
        suzatary_connect::cast::keys::secret(suzatary_connect::cast::keys::PHONE).sign(own.name()),
    );
    [own.print().to_owned(), canonical_envelope(&signed)]
}

/// The box's answer to a line it took: taken at the epoch it now serves.
pub fn taken(lines: &InMemory) -> Answer {
    Answer::Taken {
        epoch: skeleton(lines).epoch,
    }
}

/// `posted` beside the phone's signatures of it, and its slots' keys.
fn literals_and_keys(posted: &[OwnLine]) -> (Vec<String>, BTreeMap<String, Vec<String>>) {
    let literals = posted.iter().flat_map(signed_objects).collect();
    let keys = posted
        .iter()
        .map(|own| (own.name().to_hex(), own.keys().into_values().collect()))
        .collect();
    (literals, keys)
}

/// `posted` handed over as a tab posts it, beside its signatures and its slots' keys, and taken
/// by the lines' rule as the route takes it, the keys kept: each line's answer, as the tab
/// is given it, and the keys posted.
pub fn handed_with_keys(
    lines: &InMemory,
    posted: &[OwnLine],
    writer: &prodrome_data::event::Actor,
) -> (Vec<(Hash, Answer)>, SlotKeys) {
    let (literals, keys) = literals_and_keys(posted);
    let history = lines.lines.objects().expect("held").into_iter().collect();
    let slot_keys = SlotKeys::parse(&keys).expect("the keys parse");
    let received = suzatary_api::sync::receive_changes::<LinesRule>(
        Holding {
            history: &history,
            world: &ON_A_DEVICE,
        },
        &literals,
        &slot_keys,
        writer,
        &TRUSTING,
    )
    .expect("a whole history");
    for own in posted {
        if received
            .outcome
            .taken
            .iter()
            .any(|(name, _)| name == own.name())
        {
            for key in slot_keys.of(own.name()) {
                lines.keys.set(&key.name(), key).expect("kept");
            }
        }
    }
    lines.lines.accept(&received.outcome.taken).expect("taken");
    let answers = posted
        .iter()
        .map(|own| {
            let answer = match received
                .outcome
                .refused
                .iter()
                .find(|r| r.name.as_ref() == Some(own.name()))
            {
                Some(refused) => Answer::Refused {
                    kind: match refused.reason.kind() {
                        RefusalKind::Final | RefusalKind::Outdated => Refusal::Final,
                        RefusalKind::Trust | RefusalKind::Later => Refusal::Later,
                    },
                    reason: format!("{:?}", refused.reason),
                },
                None => taken(lines),
            };
            (*own.name(), answer)
        })
        .collect();
    (answers, slot_keys)
}

/// [`handed_with_keys`], the answers alone.
pub fn handed(
    lines: &InMemory,
    posted: &[OwnLine],
    writer: &prodrome_data::event::Actor,
) -> Vec<(Hash, Answer)> {
    handed_with_keys(lines, posted, writer).0
}

/// The box's cut into pieces of `bytes`.
pub fn cut_of(bytes: usize) -> Cut {
    Cut::bytes(std::num::NonZeroUsize::new(bytes).expect("a budget of at least a byte"))
}
