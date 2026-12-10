//! Waking a phone, a capability the agent's bundle does not carry.

use std::num::NonZeroUsize;

use prodrome_data::literal::{Value, print_literal};
use suzatary_base::capability::Datetime;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::MailHash;
use suzatary_inbox::secretary::inbox::ProposalId;

/// What a push says happened; every field is a count, a day or an id the box minted, so no
/// stored text has a field to ride in: a relay (Google's, ntfy's) carries it in the clear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Push {
    /// Objects of the agent's reached a chain.
    Agent {
        /// Todos authored or rewritten.
        authored: usize,
        /// Completions, cancellations, reopenings, tendings and spec revisions.
        changes: usize,
    },
    /// Things newly waiting for the owner.
    Waiting {
        count: NonZeroUsize,
        /// The one proposal, when exactly one waits and it is a proposal (its id is a hash).
        open: Option<ProposalId>,
    },
    /// A day's briefing is saved.
    Brief {
        /// Its day.
        day: chrono::NaiveDate,
    },
    /// The morning brief was due and was not written.
    NoBrief,
    /// The secretary finished a round nobody was watching.
    Answered {
        conversation: ConversationId,
        /// Whether the round was the morning's brief.
        brief: bool,
    },
    /// Conversations the store holds do not read, newly: their reviews are left out of the rest.
    Unreadable {
        conversations: NonZeroUsize,
        /// Today's review, which names them.
        round: ConversationId,
    },
    /// A message a watch waited for synced.
    Expected {
        /// The message.
        message: MailHash,
    },
    /// The secretary's review has failed `passes` passes running.
    ReviewDown {
        /// Cards left open.
        standing: usize,
        passes: NonZeroUsize,
    },
}

/// A [`Push`] as the channels send it: a heading and a line composed here, and the link a tap
/// follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printed {
    pub title: &'static str,
    /// Composed from the push's numbers and day alone.
    pub body: String,
    /// Where tapping it lands, inside `app`.
    pub click: String,
    /// The relay's icon shorthand (ntfy's `Tags`), naming a shape, never a subject.
    pub tag: &'static str,
}

/// The text of `app/wit/schemas/push.schema`: the event a sink's `render` reads.
pub const SCHEMA: &str = include_str!("../../../wit/schemas/push.schema");

/// The `actor` of every push object, which the schema requires of an event.
const ACTOR: &str = "box";

impl Printed {
    /// The object for one push to one address, printed at `at`: the topic for ntfy, the
    /// registration token for FCM. The time makes two equal pushes two objects, so each is
    /// claimed and sent once.
    #[must_use]
    pub fn object(&self, to: &str, at: Datetime) -> Vec<u8> {
        let fields = [
            ("to", Value::str(to)),
            ("at", Value::Datetime(at)),
            ("actor", Value::str(ACTOR)),
            ("title", Value::str(self.title)),
            ("body", Value::str(&self.body)),
            ("click", Value::str(&self.click)),
            ("tag", Value::str(self.tag)),
        ];
        let fields = fields.map(|(name, value)| (name.to_owned(), value));
        print_literal(&Value::call("Pushed", fields.into())).into_bytes()
    }
}

impl Push {
    #[must_use]
    pub fn printed(&self, app: &str) -> Printed {
        let plural = |n: usize, one: &str, many: &str| {
            format!("{n} {}", suzatary_base::spelling::plural(n, one, many))
        };
        match self {
            Push::Agent { authored, changes } => Printed {
                title: "Suzatary",
                body: {
                    let parts: Vec<String> = [
                        (*authored, "new or updated todo", "new or updated todos"),
                        (*changes, "change", "changes"),
                    ]
                    .into_iter()
                    .filter(|(n, _, _)| *n > 0)
                    .map(|(n, one, many)| plural(n, one, many))
                    .collect();
                    if parts.is_empty() {
                        "Nothing new from the agent".to_owned()
                    } else {
                        format!("{} from the agent", parts.join(" and "))
                    }
                },
                click: format!("{app}/#/"),
                tag: "inbox_tray",
            },
            Push::Waiting { count, open } => Printed {
                title: "Suzatary needs you",
                body: format!(
                    "{} waiting for you",
                    plural(count.get(), "thing is", "things are")
                ),
                click: match open {
                    Some(id) => format!(
                        "{app}/#/inbox?open={}",
                        suzatary_base::form::percent_encode(id.as_str())
                    ),
                    None => format!("{app}/#/inbox"),
                },
                tag: "bell",
            },
            Push::Brief { day } => Printed {
                title: "Your morning brief",
                body: format!("The brief for {day} is ready."),
                click: format!("{app}/#/briefings/{day}"),
                tag: "newspaper",
            },
            Push::NoBrief => Printed {
                title: "No morning brief",
                body: "This morning's brief was not written; the box's log says why.".to_owned(),
                click: format!("{app}/#/secretary"),
                tag: "warning",
            },
            Push::Answered {
                conversation,
                brief,
            } => Printed {
                title: if *brief {
                    "Your brief is ready"
                } else {
                    "The secretary answered"
                },
                body: "Open the conversation to read it.".to_owned(),
                click: format!("{app}/#/secretary/{}", conversation.as_str()),
                tag: "speech_balloon",
            },
            Push::Unreadable {
                conversations,
                round,
            } => Printed {
                title: "Conversations do not read",
                body: format!(
                    "{} the box cannot read; the review says which",
                    plural(conversations.get(), "conversation", "conversations")
                ),
                click: format!("{app}/#/secretary/{}", round.as_str()),
                tag: "warning",
            },
            Push::Expected { message } => Printed {
                title: "The mail you were waiting for",
                body: "A message you asked to hear about has arrived.".to_owned(),
                click: format!("{app}/#/mail/{}", message.as_str()),
                tag: "envelope",
            },
            Push::ReviewDown { standing, passes } => Printed {
                title: "The secretary's review is down",
                body: format!(
                    "{} waiting; it has failed {} running",
                    plural(*standing, "card", "cards"),
                    plural(passes.get(), "pass", "passes")
                ),
                click: format!("{app}/#/inbox"),
                tag: "warning",
            },
        }
    }
}

/// How many devices the service accepted a [`Notify`] for; only the interpreter can say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delivered(usize);

impl Delivered {
    /// Zero is a normal answer, logged and never thrown.
    #[must_use]
    pub fn to_devices(count: usize) -> Self {
        Self(count)
    }

    #[must_use]
    pub fn devices(self) -> usize {
        self.0
    }
}

#[derive(Debug, thiserror::Error)]
pub enum NotifyError {
    /// The service was unreachable or answered something unintelligible.
    #[error("the push service could not be reached: {0}")]
    Unreachable(String),
    /// The service rejected the message itself; the token store is what to correct.
    #[error("the push service refused the message: {0}")]
    Refused(String),
}

pub trait Notify: Sync {
    fn push(&self, message: &Push) -> Result<Delivered, NotifyError>;
}
