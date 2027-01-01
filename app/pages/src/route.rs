//! The address of one page: the one grammar of the app's links. The host reads a route as data.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tiles::{Address, Home, Px, Shape, Share};
use ts_rs::TS;

use crate::destination;
use crate::measure;
use crate::settings::Section;

/// An address of the desktop is a page's and then `~` and the windows, so no page's own holds a `~`.
fn whole(spelled: &str) -> String {
    spelled.replace('~', "%7E")
}

fn component(s: &str) -> String {
    whole(&prosopon::component(s))
}

fn search(fields: &[(&str, &str)]) -> String {
    whole(&prosopon::search(fields))
}

/// Every string reads as one; `print` gives the hash back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Route {
    Todos,
    /// The list with the add sheet up, its words in the fragment.
    Add {
        text: String,
        title: String,
    },
    Todo {
        id: String,
    },
    /// The Typst list, with the row it has open (`""` for none).
    Typst {
        open: String,
    },
    Inbox {
        open: Option<String>,
    },
    /// `""` is the inbox, and every account.
    Mail {
        query: String,
        account: String,
    },
    Message {
        id: String,
    },
    Thread {
        id: String,
    },
    About,
    Settings {
        at: Section,
    },
    Briefings,
    Briefing {
        date: String,
    },
    /// `""` is today.
    Calendar {
        date: String,
    },
    Secretary {
        topics: Vec<String>,
    },
    Memory,
    /// The conversations, as a list.
    Conversations,
    Conversation {
        id: String,
        focus: bool,
        #[ts(type = "number | null")]
        at: Option<u64>,
    },
    /// The talk about one thing, by its reference's text.
    Talk {
        about: String,
    },
    /// The address as it was written, without `#`.
    Unknown {
        hash: String,
    },
}

/// The date that names today's briefing in an address.
const TODAY: &str = "today";

/// The largest integer a JavaScript number holds exactly, `Number.MAX_SAFE_INTEGER`.
const SAFE: u64 = (1 << 53) - 1;

/// Pages of one kind have their line at one place, whichever window they stand in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Todos,
    Typst,
    Todo,
    Inbox,
    Mail,
    Message,
    About,
    Settings,
    Briefing,
    Briefings,
    Calendar,
    Secretary,
    Conversation,
    Memory,
    Talk,
    Unknown,
}

/// `decodeURIComponent`: `None` where a `%` escape is malformed or the bytes are not UTF-8.
fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let [hi, lo] = b.get(i + 1..i + 3)? else {
                return None;
            };
            // Two hex digits, never a sign: `from_str_radix` would take `%+1`.
            let digit = |c: &u8| char::from(*c).to_digit(16);
            out.push(u8::try_from(digit(hi)? * 16 + digit(lo)?).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A hash's query half; a pair that will not decode reads as absent, and the last of a name wins.
fn params(query: &str) -> BTreeMap<String, String> {
    query
        .split('&')
        .filter(|p| !p.is_empty())
        .filter_map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            let (name, value) = (decode(name)?, decode(value)?);
            (!name.is_empty()).then_some((name, value))
        })
        .collect()
}

/// A comma-separated field, empty entries dropped.
fn list(value: Option<&String>) -> Vec<String> {
    value
        .map(|v| {
            v.split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

impl Route {
    /// Total: `hash` with or without its `#`.
    #[must_use]
    pub fn parse(hash: &str) -> Route {
        Route::read(hash.strip_prefix('#').unwrap_or(hash))
    }

    /// A hash without its `#`.
    fn read(bare: &str) -> Route {
        let unknown = || Route::Unknown { hash: whole(bare) };
        let said = bare.strip_prefix('/').unwrap_or(bare);
        let (path, query) = said.split_once('?').unwrap_or((said, ""));
        let q = params(query);
        let field = |n: &str| q.get(n).cloned().unwrap_or_default();
        let (head, rest) = path.split_once('/').unwrap_or((path, ""));
        let id = |s: &str| decode(s).filter(|d| !d.is_empty());
        let focus = q.get("focus").is_some_and(|f| f == "1");
        let parsed = match head {
            "" | "todos" => Some(Route::Todos),
            "add" => Some(Route::Add {
                text: field("text"),
                title: field("title"),
            }),
            "inbox" => Some(Route::Inbox {
                open: q.get("open").filter(|o| !o.is_empty()).cloned(),
            }),
            "todo" => id(rest).map(|id| Route::Todo { id }),
            "typst" => decode(rest).map(|open| Route::Typst { open }),
            "mail" if rest.is_empty() => Some(Route::Mail {
                query: field("q"),
                account: field("account"),
            }),
            "mail" => match rest.strip_prefix("thread/") {
                Some(t) => id(t).map(|id| Route::Thread { id }),
                None => id(rest).map(|id| Route::Message { id }),
            },
            "secretary" => match rest {
                "" => Some(Route::Secretary {
                    topics: list(q.get("topics")),
                }),
                "memory" => Some(Route::Memory),
                _ => id(rest).map(|id| Route::Conversation {
                    id,
                    focus,
                    at: q
                        .get("at")
                        .filter(|a| !a.is_empty() && a.bytes().all(|b| b.is_ascii_digit()))
                        .and_then(|a| a.parse().ok())
                        // Digits a JavaScript number holds exactly.
                        .filter(|a| *a <= SAFE),
                }),
            },
            "conversations" if rest.is_empty() => Some(Route::Conversations),
            // A talk is about one thing. The address of none was the secretary beside the page in focus.
            "aside" if rest.is_empty() => Some(Route::Secretary { topics: Vec::new() }),
            "aside" => id(rest).map(|about| Route::Talk { about }),
            "about" if rest.is_empty() => Some(Route::About),
            "settings" if rest.is_empty() => Some(Route::Settings {
                at: match q.get("at").map(String::as_str) {
                    Some("device") => Section::Device,
                    Some(_) | None => Section::Top,
                },
            }),
            "calendar" => decode(rest).map(|date| Route::Calendar { date }),
            "briefings" if rest.is_empty() => Some(Route::Briefings),
            "briefings" => id(rest).map(|date| Route::Briefing { date }),
            _ => None,
        };
        parsed.unwrap_or_else(unknown)
    }

    /// The hash, `#` first: `hrefOf`.
    #[must_use]
    pub fn href(&self) -> String {
        match self {
            Route::Todos => "#/".to_owned(),
            Route::Add { text, title } => {
                format!("#/add{}", search(&[("text", text), ("title", title)]))
            }
            Route::Inbox { open: None } => "#/inbox".to_owned(),
            Route::Inbox { open: Some(open) } => format!("#/inbox{}", search(&[("open", open)])),
            Route::Todo { id } => format!("#/todo/{}", component(id)),
            Route::Typst { open } if open.is_empty() => "#/typst".to_owned(),
            Route::Typst { open } => format!("#/typst/{}", component(open)),
            Route::Mail { query, account } => {
                format!("#/mail{}", search(&[("q", query), ("account", account)]))
            }
            Route::Message { id } => format!("#/mail/{}", component(id)),
            Route::Thread { id } => format!("#/mail/thread/{}", component(id)),
            Route::Secretary { topics } => {
                format!("#/secretary{}", search(&[("topics", &topics.join(","))]))
            }
            Route::Memory => "#/secretary/memory".to_owned(),
            Route::Conversations => "#/conversations".to_owned(),
            Route::Conversation { id, focus, at } => format!(
                "#/secretary/{}{}",
                component(id),
                search(&[
                    ("focus", if *focus { "1" } else { "" }),
                    ("at", &at.map(|a| a.to_string()).unwrap_or_default()),
                ])
            ),
            Route::Talk { about } => format!("#/aside/{}", component(about)),
            Route::About => "#/about".to_owned(),
            Route::Settings { at } => format!("#/settings{}", search(&[("at", at.word())])),
            Route::Briefings => "#/briefings".to_owned(),
            Route::Briefing { date } => format!("#/briefings/{}", component(date)),
            Route::Calendar { date } if date.is_empty() => "#/calendar".to_owned(),
            Route::Calendar { date } => format!("#/calendar/{}", component(date)),
            Route::Unknown { hash } => format!("#{hash}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub(crate) enum Fold {
    Shown,
    Unshown,
}

/// A page of the desktop, where each stands once. Where in it a link looks is the link's alone to say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    Todos,
    Typst,
    Todo {
        id: String,
    },
    Inbox,
    Mail,
    Message {
        id: String,
    },
    Thread {
        id: String,
    },
    /// The briefing of the day it is, another one each day.
    Today,
    /// The briefing of one day, the same one whenever it is read.
    Briefing {
        date: String,
    },
    Briefings,
    Calendar,
    Secretary,
    Conversations,
    Conversation {
        id: String,
    },
    /// What was said about one thing, which is a part of a conversation about more.
    Talk {
        about: String,
    },
    Memory,
    Settings,
    About,
    Unknown {
        hash: String,
    },
}

impl Route {
    /// The page this link leads to. What else it says is how that page is read.
    #[must_use]
    pub fn page(&self) -> Page {
        match self {
            Route::Todos | Route::Add { .. } => Page::Todos,
            Route::Typst { .. } => Page::Typst,
            Route::Todo { id } => Page::Todo { id: id.clone() },
            Route::Inbox { .. } => Page::Inbox,
            Route::Mail { .. } => Page::Mail,
            Route::Message { id } => Page::Message { id: id.clone() },
            Route::Thread { id } => Page::Thread { id: id.clone() },
            Route::Briefing { date } if date == TODAY => Page::Today,
            Route::Briefing { date } => Page::Briefing { date: date.clone() },
            Route::Briefings => Page::Briefings,
            Route::Calendar { .. } => Page::Calendar,
            Route::Secretary { .. } => Page::Secretary,
            Route::Conversations => Page::Conversations,
            Route::Conversation { id, .. } => Page::Conversation { id: id.clone() },
            Route::Talk { about } => Page::Talk {
                about: about.clone(),
            },
            Route::Memory => Page::Memory,
            Route::Settings { .. } => Page::Settings,
            Route::About => Page::About,
            Route::Unknown { hash } => Page::Unknown { hash: hash.clone() },
        }
    }
}

/// The link that says no more than its page.
impl From<Page> for Route {
    fn from(page: Page) -> Route {
        match page {
            Page::Todos => Route::Todos,
            Page::Typst => Route::Typst {
                open: String::new(),
            },
            Page::Todo { id } => Route::Todo { id },
            Page::Inbox => Route::Inbox { open: None },
            Page::Mail => Route::Mail {
                query: String::new(),
                account: String::new(),
            },
            Page::Message { id } => Route::Message { id },
            Page::Thread { id } => Route::Thread { id },
            Page::Today => Route::Briefing {
                date: TODAY.to_owned(),
            },
            Page::Briefing { date } => Route::Briefing { date },
            Page::Briefings => Route::Briefings,
            Page::Calendar => Route::Calendar {
                date: String::new(),
            },
            Page::Secretary => Route::Secretary { topics: Vec::new() },
            Page::Conversations => Route::Conversations,
            Page::Conversation { id } => Route::Conversation {
                id,
                focus: false,
                at: None,
            },
            Page::Talk { about } => Route::Talk { about },
            Page::Memory => Route::Memory,
            Page::Settings => Route::Settings { at: Section::Top },
            Page::About => Route::About,
            Page::Unknown { hash } => Route::Unknown { hash },
        }
    }
}

impl Page {
    /// Whether the page reads the fold of the open chain.
    pub(crate) const fn fold(&self) -> Fold {
        match self {
            Page::Todos
            | Page::Typst
            | Page::Todo { .. }
            | Page::Inbox
            | Page::Message { .. }
            | Page::Conversation { .. }
            | Page::Talk { .. } => Fold::Shown,
            Page::Mail
            | Page::Thread { .. }
            | Page::Today
            | Page::Briefing { .. }
            | Page::Briefings
            | Page::Calendar
            | Page::Secretary
            | Page::Conversations
            | Page::Memory
            | Page::Settings
            | Page::About
            | Page::Unknown { .. } => Fold::Unshown,
        }
    }
}

impl tiles::Page for Page {
    type Kind = Kind;

    fn kind(&self) -> Kind {
        match self {
            Page::Todos => Kind::Todos,
            Page::Typst => Kind::Typst,
            Page::Todo { .. } => Kind::Todo,
            Page::Inbox => Kind::Inbox,
            Page::Mail => Kind::Mail,
            Page::Message { .. } | Page::Thread { .. } => Kind::Message,
            Page::Today | Page::Briefing { .. } => Kind::Briefing,
            Page::Briefings => Kind::Briefings,
            Page::Calendar => Kind::Calendar,
            // The list takes the whole conversation's place, so no two composers stand in one way.
            Page::Secretary | Page::Conversations => Kind::Secretary,
            Page::Conversation { .. } => Kind::Conversation,
            Page::Talk { .. } => Kind::Talk,
            Page::Memory => Kind::Memory,
            Page::Settings => Kind::Settings,
            Page::About => Kind::About,
            Page::Unknown { .. } => Kind::Unknown,
        }
    }

    /// A list reads well from a list's width; a page read as a column needs the column's; the
    /// secretary beside a page, the width of a window's panel.
    fn shape(&self) -> Shape {
        let least = match self {
            Page::Talk { .. } => measure::BESIDE,
            Page::Todos
            | Page::Typst
            | Page::Inbox
            | Page::Mail
            | Page::Briefings
            | Page::Calendar
            | Page::Conversations => measure::LIST,
            Page::Todo { .. }
            | Page::Message { .. }
            | Page::Thread { .. }
            | Page::Today
            | Page::Briefing { .. }
            | Page::Secretary
            | Page::Conversation { .. }
            | Page::Memory
            | Page::Settings
            | Page::About
            | Page::Unknown { .. } => measure::COLUMN,
        };
        Shape::Flows { least: Px(least) }
    }

    /// A list takes a third of the room beside a page read as a column. The secretary takes three tenths beside one,
    /// so the list beside that page keeps its place from the least room that holds all three.
    fn share(&self) -> Share {
        let weight = match self.shape() {
            Shape::Flows { least } if least == Px(measure::COLUMN) => 14,
            Shape::Flows { least } if least == Px(measure::BESIDE) => 6,
            Shape::Flows { .. } | Shape::Paged { .. } => 7,
        };
        Share::of(weight).unwrap_or(Share::ONE)
    }
}

impl Home for Page {
    fn home(&self) -> Page {
        match self {
            Page::Briefing { .. } => Page::Briefings,
            Page::Conversation { .. } | Page::Talk { .. } => Page::Conversations,
            Page::Todos
            | Page::Typst
            | Page::Todo { .. }
            | Page::Inbox
            | Page::Mail
            | Page::Message { .. }
            | Page::Thread { .. }
            | Page::Today
            | Page::Briefings
            | Page::Calendar
            | Page::Secretary
            | Page::Conversations
            | Page::Memory
            | Page::Settings
            | Page::About
            | Page::Unknown { .. } => destination::of(self).page,
        }
    }
}

impl Address for Page {
    fn print(&self) -> String {
        let href = Route::from(self.clone()).href();
        href.strip_prefix('#').unwrap_or(&href).to_owned()
    }

    fn parse(s: &str) -> Option<Page> {
        Some(Route::parse(s).page())
    }
}
