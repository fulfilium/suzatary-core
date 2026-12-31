//! The address of one page: the one grammar of the app's links. The host reads a route as data.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tiles::{Address, Home, Page, Px, Shape, Share};
use ts_rs::TS;

use crate::destination;
use crate::measure;
use crate::places::page_of;
use crate::settings::Section;

/// `spelled` with a page's own `~` as `%7E` where it would start the desk's tree (`tiles::parse`).
fn untreed(spelled: String) -> String {
    ["-", "*", "%3E"].iter().fold(spelled, |s, mark| {
        s.replace(&format!("~{mark}"), &format!("%7E{mark}"))
    })
}

fn component(s: &str) -> String {
    untreed(prosopon::component(s))
}

fn search(fields: &[(&str, &str)]) -> String {
    untreed(prosopon::search(fields))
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
    /// The Typst list, with the todo it has open (`""` for none).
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
    /// The secretary about the page the person is on, which the desk says (`desk::Shown`).
    Aside,
    /// The talk about one thing, by its reference's text.
    Talk {
        about: String,
    },
    /// The address as it was written, without `#`.
    Unknown {
        hash: String,
    },
}

/// The largest integer a JavaScript number holds exactly, `Number.MAX_SAFE_INTEGER`.
const SAFE: u64 = (1 << 53) - 1;

/// A link to a page of the focused one's kind takes its place, even an application's first page
/// (`tiles::Act::Link`), so what is opened from a first page is of another kind.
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
    Aside,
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
        let unknown = || Route::Unknown {
            hash: bare.to_owned(),
        };
        let whole = bare.strip_prefix('/').unwrap_or(bare);
        let (path, query) = whole.split_once('?').unwrap_or((whole, ""));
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
            "aside" if rest.is_empty() => Some(Route::Aside),
            "aside" => decode(rest).map(|about| Route::Talk { about }),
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
            Route::Aside => "#/aside".to_owned(),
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

    /// The applications a button opens: the bar's, in its order, then the strip's.
    #[must_use]
    pub fn applications() -> Vec<Route> {
        crate::destination::all()
            .into_iter()
            .map(|d| d.route)
            .chain([Route::Aside])
            .collect()
    }
}

/// Whether a route's page draws the shell's fold of the open chain: its rows, or the titles of
/// the todos it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub(crate) enum Fold {
    Shown,
    Unshown,
}

impl Route {
    /// The page a tile of this route mounts, `#` first. A page stays mounted over its own routes: the list
    /// with the add sheet up, the Typst list with a todo open.
    #[must_use]
    pub fn page(&self) -> String {
        match self {
            Route::Todos | Route::Add { .. } => Route::Todos.href(),
            Route::Typst { .. } => Route::Typst {
                open: String::new(),
            }
            .href(),
            Route::Todo { .. }
            | Route::Inbox { .. }
            | Route::Mail { .. }
            | Route::Message { .. }
            | Route::Thread { .. }
            | Route::About
            | Route::Settings { .. }
            | Route::Briefings
            | Route::Briefing { .. }
            | Route::Calendar { .. }
            | Route::Secretary { .. }
            | Route::Memory
            | Route::Conversations
            | Route::Conversation { .. }
            | Route::Aside
            | Route::Talk { .. }
            | Route::Unknown { .. } => self.href(),
        }
    }

    pub(crate) fn fold(&self) -> Fold {
        match self {
            Route::Todos
            | Route::Add { .. }
            | Route::Inbox { .. }
            | Route::Todo { .. }
            | Route::Typst { .. }
            | Route::Message { .. }
            | Route::Conversation { .. }
            | Route::Aside
            | Route::Talk { .. } => Fold::Shown,
            Route::Mail { .. }
            | Route::Thread { .. }
            | Route::About
            | Route::Settings { .. }
            | Route::Memory
            | Route::Briefings
            | Route::Briefing { .. }
            | Route::Calendar { .. }
            | Route::Secretary { .. }
            | Route::Conversations
            | Route::Unknown { .. } => Fold::Unshown,
        }
    }
}

impl Page for Route {
    type Kind = Kind;

    fn kind(&self) -> Kind {
        match self {
            Route::Todos | Route::Add { .. } => Kind::Todos,
            Route::Typst { .. } => Kind::Typst,
            Route::Todo { .. } => Kind::Todo,
            Route::Inbox { .. } => Kind::Inbox,
            Route::Mail { .. } => Kind::Mail,
            Route::Message { .. } | Route::Thread { .. } => Kind::Message,
            Route::About => Kind::About,
            Route::Settings { .. } => Kind::Settings,
            Route::Briefing { .. } => Kind::Briefing,
            Route::Briefings => Kind::Briefings,
            Route::Calendar { .. } => Kind::Calendar,
            // The list takes the whole conversation's place, so no two composers stand in one way.
            Route::Secretary { .. } | Route::Conversations => Kind::Secretary,
            Route::Conversation { .. } => Kind::Conversation,
            Route::Memory => Kind::Memory,
            Route::Aside => Kind::Aside,
            Route::Talk { .. } => Kind::Talk,
            Route::Unknown { .. } => Kind::Unknown,
        }
    }

    /// A list reads well from a list's width; a page read as a column needs the column's; the
    /// secretary beside a page, the width of a window's panel.
    fn shape(&self) -> Shape {
        let least = match self {
            Route::Aside | Route::Talk { .. } => measure::BESIDE,
            Route::Todos
            | Route::Add { .. }
            | Route::Typst { .. }
            | Route::Inbox { .. }
            | Route::Mail { .. }
            | Route::Briefings
            | Route::Calendar { .. }
            | Route::Conversations => measure::LIST,
            Route::Todo { .. }
            | Route::Message { .. }
            | Route::Thread { .. }
            | Route::About
            | Route::Settings { .. }
            | Route::Briefing { .. }
            | Route::Secretary { .. }
            | Route::Memory
            | Route::Conversation { .. }
            | Route::Unknown { .. } => measure::COLUMN,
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

    fn opens(&self) -> Shape {
        Shape::Flows {
            least: Px(measure::COLUMN),
        }
    }
}

impl Home for Route {
    /// The page this one is opened from; an application's first page answers itself.
    fn home(&self) -> Route {
        match self {
            Route::Briefing { date } if date != destination::TODAY => Route::Briefings,
            Route::Conversation { .. } => Route::Conversations,
            Route::Talk { about } => page_of(about).map_or(Route::Aside, |h| Route::parse(&h)),
            Route::Aside => Route::Aside,
            Route::Todos
            | Route::Add { .. }
            | Route::Todo { .. }
            | Route::Typst { .. }
            | Route::Inbox { .. }
            | Route::Mail { .. }
            | Route::Message { .. }
            | Route::Thread { .. }
            | Route::About
            | Route::Settings { .. }
            | Route::Briefings
            | Route::Briefing { .. }
            | Route::Calendar { .. }
            | Route::Secretary { .. }
            | Route::Conversations
            | Route::Memory
            | Route::Unknown { .. } => destination::of(self).route,
        }
    }
}

impl Address for Route {
    fn print(&self) -> String {
        let href = self.href();
        href.strip_prefix('#').unwrap_or(&href).to_owned()
    }

    fn parse(s: &str) -> Option<Route> {
        Some(Route::read(s))
    }
}
