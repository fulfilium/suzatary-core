//! The small values every admission law of the lines builds from: the day's instants, the device,
//! bytes that draw one key, the box's clock as a rule reads it, the trust, and one entry of each
//! kind a tab or the box writes, each a line of its own.

use prodrome_data::event::{Actor, Hash};
use suzatary_api::routes;
use suzatary_api::wire::TodoPayload;
use suzatary_base::capability::{Datetime, Entropy};
use suzatary_base::capability::{Rejected, RenderError, Typeset};
use suzatary_base::chains::ChainPolicy;
use suzatary_base::escape::Escaped;
use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::store::{Covered, Entry, Kind, Namer, Rewind, RunId, Title};
use suzatary_conversations::secretary::taint::Taint;
use suzatary_inbox::secretary::stamp::{Speaker, Stamp};
use suzatary_lines::secretary::held_replica::{HeldReplica, Moved};
use suzatary_lines::secretary::own_line::OwnLine;
use suzatary_lines::secretary::spoken::Spoken;
use suzatary_memory::secretary::erasure::Erasure;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_memory::secretary::words::Words;
use suzatary_signatures::chain_set::Read;
use suzatary_store::replica::writes::{Answer, Own};
use suzatary_todo::render::{Cached, Html, Render};
use suzatary_todo::template::Called;

/// Second `second` of 09:00 on the day of the laws.
pub fn at(second: u32) -> Datetime {
    Datetime::new(2026, 11, 17, 9, 0, second, 0).expect("an instant")
}

/// 09:`minute`:00 on the day of the laws.
pub fn minute(minute: u32) -> Datetime {
    Datetime::new(2026, 11, 17, 9, minute, 0, 0).expect("an instant")
}

/// The device a tab posts from.
pub fn ada() -> Actor {
    Actor::new("device0").expect("an actor")
}

/// The box's `answers` to a post `tab` has just made, each write in the turn `tab` holds it in.
pub fn heard(tab: &mut HeldReplica, answers: Vec<(Hash, Answer)>) -> (Vec<Own<OwnLine>>, Moved) {
    let turn = |name: &Hash| (name.clone(), tab.own().turn(name));
    let posted = answers.iter().map(|(name, _)| turn(name)).collect();
    tab.answered(&posted, answers)
}

/// The same bytes every time they are asked: two sealers drawing from equal ones draw one key.
pub struct Given(pub [u8; 32]);

impl Entropy for Given {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), String> {
        bytes.copy_from_slice(&self.0[..bytes.len()]);
        Ok(())
    }
}

pub fn fixed(byte: u8) -> Given {
    Given([byte; 32])
}

/// The smallest PNG: one transparent pixel.
pub const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

/// What the box's rule reads beside a post, from a device: its clock reads 09:`minute`:00 on the
/// day of the laws, and it keeps the one file `holds`, if any. With `root_is_operator`, a signature
/// by the root key sits at the operator's seat and every other at a device's.
pub struct Clocked {
    pub minute: u32,
    pub root_is_operator: bool,
    pub holds: Option<&'static [u8]>,
}

/// The box's clock a minute into the day.
pub const ON_A_DEVICE: Clocked = Clocked {
    minute: 1,
    root_is_operator: false,
    holds: None,
};

/// The box's clock once it has moved past every line the laws date ahead, and a put has delivered
/// [`PNG`].
pub const MOVED: Clocked = Clocked {
    minute: 20,
    root_is_operator: false,
    holds: Some(PNG),
};

/// The box's seats by key.
pub const BY_KEY: Clocked = Clocked {
    minute: 1,
    root_is_operator: true,
    holds: None,
};

impl suzatary_lines::secretary::lines_rule::World for Clocked {
    fn release(&self) -> &suzatary_services::plugin::Release {
        suzatary_services::plugin::Release::none()
    }

    fn now(&self) -> prodrome_data::literal::Datetime {
        prodrome_data::literal::Datetime::new(2026, 11, 17, 9, self.minute, 0, 0)
            .expect("an instant")
    }

    fn seat(&self, key: &prodrome_data::sign::PublicKey) -> suzatary_signatures::signatures::Seat {
        if self.root_is_operator && *key == suzatary_connect::cast::keys::root() {
            suzatary_signatures::signatures::Seat::Operator
        } else {
            suzatary_signatures::signatures::Seat::Device
        }
    }

    fn upload(
        &self,
        id: &suzatary_held::attachment::AttachmentId,
    ) -> Result<Option<suzatary_lines::secretary::lines_rule::Upload>, String> {
        Ok(self
            .holds
            .filter(|bytes| suzatary_held::attachment::AttachmentId::of(bytes) == *id)
            .and_then(|bytes| suzatary_held::attachment::Attachment::accept(bytes).ok())
            .map(suzatary_lines::secretary::lines_rule::Upload::Here))
    }
}

/// The phones the laws trust: the box's rule admits a post signed by the phone's key for each.
pub static TRUSTING: std::sync::LazyLock<suzatary_signatures::signatures::Trusting> =
    std::sync::LazyLock::new(|| {
        suzatary_signatures::signatures::Trusting::held(
            &suzatary_signatures::signatures::Keeping::stores(&[
                &suzatary_stores::stores::phone_trusted(&["device0", "ada", "bob"]),
            ]),
            &suzatary_connect::cast::keys::root(),
        )
        .expect("reads")
    });

/// A conversation's opening as a tab writes it: an untitled topic.
pub fn opened<T>(second: u32) -> Entry<T> {
    topic(second, "The garden")
}

/// A topic's opening, titled `title`.
pub fn topic<T>(second: u32, title: &str) -> Entry<T> {
    Entry::Opened {
        at: at(second),
        title: Words::kept(title.to_owned()),
        model: String::new(),
        kind: Kind::Topic,
    }
}

/// `by`'s rename of a conversation to `title`.
pub fn titled<T>(second: u32, by: &str, title: &str) -> Entry<T> {
    Entry::Titled {
        at: at(second),
        title: Words::kept(Title::new(title).expect("a title")),
        by: Namer::Person {
            actor: by.to_owned(),
        },
    }
}

/// The device's question, stamped as its poster.
pub fn question<T: From<Spoken>>(second: u32, text: &str) -> Entry<T> {
    question_at(at(second), text)
}

/// A person's turn that is only [`PNG`], the file as a put keeps it.
pub fn pictured<T: From<Spoken>>(second: u32) -> Entry<T> {
    let photo = suzatary_held::attachment::Attachment::accept(PNG).expect("a photo");
    Entry::Said {
        at: at(second),
        turn: Spoken::person(String::new(), Vec::new(), vec![photo]).into(),
        by: Some(Stamp::Actor(Speaker::device("device0"))),
    }
}

/// [`question`] at any instant.
pub fn question_at<T: From<Spoken>>(when: Datetime, text: &str) -> Entry<T> {
    Entry::Said {
        at: when,
        turn: Spoken::person(text.to_owned(), Vec::new(), Vec::new()).into(),
        by: Some(Stamp::Actor(Speaker::device("device0"))),
    }
}

/// A turn with no stamp on it, as the box writes one.
pub fn unstamped(second: u32, turn: Turn) -> Entry {
    Entry::Said {
        at: at(second),
        turn,
        by: None,
    }
}

/// A person's turn of `text`, with no reference or upload.
pub fn person(text: &str) -> Turn {
    Turn::Person {
        text: text.to_owned(),
        references: Vec::new(),
        attachments: Vec::new(),
    }
}

/// The box's turn of `text`, calling nothing.
pub fn model(text: &str) -> Turn {
    Turn::Model {
        text: text.to_owned(),
        calls: Vec::new(),
    }
}

/// The box's answer to a question.
pub fn answer(second: u32) -> Entry {
    unstamped(second, model("Here it is."))
}

/// The box's claim of a round over `covers`.
pub fn claim<T>(second: u32, covers: &Hash) -> Entry<T> {
    Entry::Began {
        at: at(second),
        covers: vec![Covered {
            line: *covers,
            taint: Taint::Clean,
        }],
        run: RunId::of([3; 16]),
    }
}

/// `by`'s stop of what is being answered.
pub fn stopped<T>(second: u32, by: &str) -> Entry<T> {
    Entry::Stopped {
        at: at(second),
        by: by.to_owned(),
    }
}

/// `by`'s erasure of the words sealed under `keys`.
pub fn erased<T>(second: u32, by: &str, keys: &[KeyName]) -> Entry<T> {
    Entry::Erased {
        at: at(second),
        keys: keys.iter().cloned().collect(),
        erasure: Erasure::Asked {
            by: Actor::new(by).expect("an actor"),
        },
    }
}

/// The device asks `question` again, `how`.
pub fn again<T>(second: u32, question: &Hash, how: Rewind) -> Entry<T> {
    Entry::Again {
        at: at(second),
        question: *question,
        how,
        by: "device0".to_owned(),
    }
}

/// A Proton setup's opening: every one of them at one instant names one id.
pub fn proton_setup<T>(second: u32) -> Entry<T> {
    use suzatary_connect::connect::TemplateId;
    Entry::SetUp {
        at: at(second),
        title: Words::kept(TemplateId::Proton.template().called()),
        template: TemplateId::Proton,
    }
}

/// A renderer for a law that reads no HTML.
struct Unrendered;

impl Typeset for Unrendered {
    fn closed(&self, _source: &str) -> Result<String, Rejected> {
        Err(Rejected::whole("a law renders nothing"))
    }
}

impl Render for Unrendered {
    fn html(&self, _markup: &Escaped) -> Result<Html, RenderError> {
        Err(RenderError::Unavailable("a law renders nothing".into()))
    }

    fn cached(&self, _markup: &Escaped) -> Cached {
        Cached::Awaited
    }

    fn warm(&self, _markup: &[Escaped]) -> usize {
        0
    }

    fn page(&self, _page: &Called) -> Result<Html, RenderError> {
        Err(RenderError::Unavailable("a law renders nothing".into()))
    }
}

/// The page of `todo` as the route answers it at `now`, in UTC.
pub fn page(read: &Read, policy: &ChainPolicy, now: Datetime, todo: &str) -> TodoPayload {
    routes::todo(
        &Unrendered,
        policy,
        suzatary_base::zone::Zone::UTC,
        &read.set(now),
        todo,
        None,
    )
    .expect("the todo's page")
}
