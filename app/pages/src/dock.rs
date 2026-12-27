//! The rule for the secretary beside a page (`of`).

use std::collections::BTreeMap;

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::desk::Dock;
use crate::destination;
use crate::places::page_of;
use crate::route::Route;

/// A person's press of the header's door or of the secretary's Hide, by the page it was made on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "DockPress")]
pub enum Press {
    Open,
    Closed,
}

/// The presses of this tab, by the page's reference or its destination's name.
pub(crate) type Presses = BTreeMap<String, Press>;

/// The window's chrome: a phone's header has no door for a page of many things, whose own door is
/// the bar's Secretary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, FromJson, TS)]
pub(crate) enum Chrome {
    Wide,
    Phone,
}

/// Whether the default conversation holds talk about a reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
pub(crate) enum Talk {
    Quiet,
    Talking,
}

/// What the shell hears beside the address: the chrome, the open chain, the presses, the talk
/// heard about `about` since the page was arrived at, and the reference the page in view names
/// itself by, for its address `at`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(rename = "DeskSay")]
pub(crate) struct Say {
    pub(crate) chrome: Chrome,
    pub(crate) chain: String,
    #[ts(type = "Record<string, DockPress>")]
    pub(crate) presses: Presses,
    pub(crate) talk: Option<Heard>,
    pub(crate) named: Option<Named>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub(crate) struct Heard {
    pub(crate) about: String,
    pub(crate) talk: Talk,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(rename = "DockNamed")]
pub(crate) struct Named {
    /// The address of the page, `#` first.
    pub(crate) at: String,
    pub(crate) about: String,
}

impl Default for Say {
    /// Before the shell has said anything.
    fn default() -> Say {
        Say {
            chrome: Chrome::Phone,
            chain: String::new(),
            presses: Presses::new(),
            talk: None,
            named: None,
        }
    }
}

impl Say {
    fn talk(&self, about: &str) -> Option<Talk> {
        self.talk
            .as_ref()
            .filter(|h| h.about == about)
            .map(|h| h.talk)
    }
}

/// The one door that shows the secretary, the header's, and the presses its show makes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Door {
    None,
    Header {
        #[ts(type = "Record<string, DockPress>")]
        shows: Presses,
    },
}

/// The rule's answer on the page in view: where the secretary stands, its door, and the
/// reference whose talk the rule read (none where a press or the page decides).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "DockSaid")]
pub(crate) struct Said {
    pub(crate) dock: Dock,
    pub(crate) door: Door,
    pub(crate) asks: Option<String>,
}

/// Where a person stands, as the rule reads it.
enum Standing {
    /// On the secretary's own pages.
    Own,
    /// On the secretary itself.
    Itself(String),
    /// On a page of many things, keyed by its destination, so a calendar's next week is still the
    /// same page.
    Many(&'static str),
    /// On a page about one thing, keyed by its reference.
    One(String),
}

/// The reference a page is about, from its route alone: a todo carries no chain of its own.
fn about(route: &Route, chain: &str) -> Option<String> {
    match route {
        Route::Todo { id } => Some(format!("todo:{chain}/{id}")),
        Route::Message { id } => Some(format!("mail:{id}")),
        Route::Thread { id } => Some(format!("thread:{id}")),
        Route::Briefing { date } => Some(format!("briefing:{date}")),
        Route::Todos
        | Route::Add { .. }
        | Route::Typst { .. }
        | Route::Inbox { .. }
        | Route::Mail { .. }
        | Route::About
        | Route::Settings { .. }
        | Route::Briefings
        | Route::Calendar { .. }
        | Route::Secretary { .. }
        | Route::Memory
        | Route::Conversations
        | Route::Conversation { .. }
        | Route::Aside { .. }
        | Route::Unknown { .. } => None,
    }
}

/// `named` is the reference the page names itself by where it does: a message's is its row's
/// hash, whatever id its address used, so the talk is asked about the text the rounds carry.
fn standing(route: &Route, say: &Say) -> Standing {
    if let Route::Aside { about } = route {
        return Standing::Itself(about.clone());
    }
    let home = destination::of(route);
    if home.name == "secretary" {
        return Standing::Own;
    }
    match about(route, &say.chain) {
        Some(r) => {
            let named = say.named.as_ref().filter(|n| n.at == route.href());
            Standing::One(named.map_or(r, |n| n.about.clone()))
        }
        None => Standing::Many(home.name),
    }
}

/// The page a press of `key` is made on: a card's is its page of many things, the Inbox, and a
/// thing with a page of its own is that page's key.
fn page(key: &str) -> String {
    page_of(key)
        .map(|href| Route::parse(&href))
        .filter(|route| about(route, "").is_none())
        .map_or_else(
            || key.to_owned(),
            |route| destination::of(&route).name.to_owned(),
        )
}

/// A page has one press, its last.
fn with(presses: &Presses, key: &str, press: Press) -> Presses {
    let mut p = presses.clone();
    p.retain(|k, _| page(k) != page(key));
    p.insert(key.to_owned(), press);
    p
}

/// The secretary beside a page, the header's door that shows it, and the talk the rule asks
/// about. It stands by itself only on a page about one thing when the default conversation holds
/// talk about it; a press, show or hide, holds for that page alone, in this tab. The width is read
/// only as the chrome the window has.
///
/// The one rule: held where a press opened it, or, on a page about one thing that no press
/// closed, where its talk shows it; absent elsewhere, on the secretary's own pages, and on a page
/// of many things under a phone's chrome; the secretary itself as it stands.
#[must_use]
pub(crate) fn of(route: &Route, say: &Say) -> Said {
    let none = || Said {
        dock: Dock::Absent,
        door: Door::None,
        asks: None,
    };
    match standing(route, say) {
        Standing::Own => none(),
        Standing::Itself(about) => Said {
            dock: Dock::Held { about },
            door: Door::None,
            asks: None,
        },
        Standing::Many(key) => match say.chrome {
            Chrome::Phone => none(),
            Chrome::Wide => Said {
                dock: match say.presses.iter().find(|(k, _)| page(k) == key) {
                    Some((k, Press::Open)) => Dock::Held {
                        about: if k == key { String::new() } else { k.clone() },
                    },
                    Some((_, Press::Closed)) | None => Dock::Absent,
                },
                door: Door::Header {
                    shows: with(&say.presses, key, Press::Open),
                },
                asks: None,
            },
        },
        Standing::One(key) => {
            let press = say.presses.get(&key).copied();
            let held = match press {
                Some(p) => p == Press::Open,
                None => say.talk(&key) == Some(Talk::Talking),
            };
            Said {
                dock: if held {
                    Dock::Held { about: key.clone() }
                } else {
                    Dock::Absent
                },
                door: Door::Header {
                    shows: with(&say.presses, &key, Press::Open),
                },
                asks: press.is_none().then_some(key),
            }
        }
    }
}

/// The secretary about `about` hidden from the page `under` it: the press is its reference's,
/// or, for the whole conversation, the page's of many things it stood beside.
#[must_use]
pub(crate) fn hidden(about: &str, under: &Route, say: &Say) -> Presses {
    if !about.is_empty() {
        return with(&say.presses, about, Press::Closed);
    }
    match standing(under, say) {
        Standing::Many(key) => with(&say.presses, key, Press::Closed),
        Standing::Own | Standing::Itself(_) | Standing::One(_) => say.presses.clone(),
    }
}

/// The secretary about `about` arrived at by a new entry of the history: the person asked for it
/// beside the page it is about.
#[must_use]
pub(crate) fn went(about: &str, presses: &Presses) -> Presses {
    if about.is_empty() || presses.get(about) == Some(&Press::Open) {
        presses.clone()
    } else {
        with(presses, about, Press::Open)
    }
}

#[cfg(test)]
mod tests {
    // The owner's rule for the secretary beside a page (`dock::of`): it stands by itself only on a
    // page about one thing when the conversation holds talk about it, and the talk is asked only
    // there; a press holds for that page alone, and a page of many things is its destination. None
    // beside the secretary's own pages, nor beside a page of many things under a phone's chrome; the
    // secretary itself is held as it stands. The rule reads the width only as the chrome.

    use proptest::prelude::*;

    use super::{Chrome, Door, Heard, Press, Presses, Said, Say, Talk};
    use crate::desk::Dock;
    use crate::dock;
    use crate::route::Route;

    const MANY: [&str; 5] = ["#/", "#/inbox", "#/settings", "#/mail", "#/calendar"];

    fn say(chrome: Chrome, presses: &Presses, talk: Option<(&str, Talk)>) -> Say {
        Say {
            chrome,
            chain: "life".to_owned(),
            presses: presses.clone(),
            talk: talk.map(|(about, talk)| Heard {
                about: about.to_owned(),
                talk,
            }),
            named: None,
        }
    }

    fn of(hash: &str, s: &Say) -> Said {
        dock::of(&Route::parse(hash), s)
    }

    fn held(about: &str) -> Dock {
        Dock::Held {
            about: about.to_owned(),
        }
    }

    fn shows(hash: &str, presses: &Presses) -> Option<Presses> {
        match of(hash, &say(Chrome::Wide, presses, None)).door {
            Door::Header { shows } => Some(shows),
            Door::None => None,
        }
    }

    #[test]
    fn it_stands_by_itself_on_a_page_about_one_thing_with_talk() {
        let none = Presses::new();
        let permit = "todo:life/file-permit";
        for chrome in [Chrome::Wide, Chrome::Phone] {
            let talking = say(chrome, &none, Some((permit, Talk::Talking)));
            assert_eq!(
                of("#/todo/file-permit", &talking),
                Said {
                    dock: held(permit),
                    door: Door::Header {
                        shows: Presses::from([(permit.to_owned(), Press::Open)])
                    },
                    asks: Some(permit.to_owned()),
                }
            );
            let quiet = say(chrome, &none, Some(("todo:life/book-flight", Talk::Quiet)));
            assert_eq!(of("#/todo/book-flight", &quiet).dock, Dock::Absent);
            assert_eq!(
                of("#/todo/unread", &talking).dock,
                Dock::Absent,
                "talk not yet read shows nothing"
            );
            for hash in ["#/secretary", "#/secretary/default", "#/conversations"] {
                let s = say(chrome, &none, Some(("", Talk::Talking)));
                assert_eq!(
                    of(hash, &s),
                    Said {
                        dock: Dock::Absent,
                        door: Door::None,
                        asks: None
                    },
                    "{hash}"
                );
            }
            assert_eq!(
                of("#/aside/todo%3Alife%2Fx", &talking),
                Said {
                    dock: held("todo:life/x"),
                    door: Door::None,
                    asks: None
                }
            );
        }
        for hash in MANY {
            let s = of(hash, &say(Chrome::Wide, &none, None));
            assert!(matches!(s.door, Door::Header { .. }), "{hash}");
            assert_eq!(s.dock, Dock::Absent, "{hash}");
        }
    }

    #[test]
    fn a_hide_is_the_press_of_the_page_the_secretary_is_about() {
        let open = shows("#/", &Presses::new()).expect("the list's door");
        let s = say(Chrome::Wide, &open, None);
        assert_eq!(
            dock::hidden("", &Route::Todos, &s),
            Presses::from([("todos".to_owned(), Press::Closed)])
        );
        assert_eq!(
            dock::hidden("todo:life/x", &Route::Todos, &s),
            Presses::from([
                ("todos".to_owned(), Press::Open),
                ("todo:life/x".to_owned(), Press::Closed)
            ]),
            "the list's own press stays as it was"
        );
        assert_eq!(
            dock::went("todo:life/x", &Presses::new()),
            Presses::from([("todo:life/x".to_owned(), Press::Open)])
        );
        assert_eq!(dock::went("", &Presses::new()), Presses::new());
    }

    /// The secretary about a card stands beside the Inbox while the person reads the Inbox, the last
    /// card asked about; its Hide leaves the Inbox alone there.
    #[test]
    fn the_inbox_keeps_the_card_asked_about_beside_it() {
        let inbox = |presses: &Presses| of("#/inbox", &say(Chrome::Wide, presses, None)).dock;
        let open = shows("#/inbox", &Presses::new()).expect("the Inbox's door");
        assert_eq!(inbox(&open), held(""));
        let first = dock::went("proposal:default/1", &open);
        assert_eq!(inbox(&first), held("proposal:default/1"));
        let second = dock::went("proposal:default/2", &first);
        assert_eq!(inbox(&second), held("proposal:default/2"));
        let s = say(Chrome::Wide, &second, None);
        let hidden = dock::hidden("proposal:default/2", &Route::parse("#/inbox"), &s);
        assert_eq!(inbox(&hidden), Dock::Absent);
        assert_eq!(of("#/", &s).dock, Dock::Absent, "no other page keeps it");
    }

    const PAGES: [&str; 6] = [
        "#/",
        "#/inbox",
        "#/calendar",
        "#/todo/file-permit",
        "#/todo/book-flight",
        "#/mail/m1%40example.com",
    ];

    /// A press on a page, as the door or the Hide makes it.
    fn press(hash: &str, presses: &Presses, open: bool) -> Presses {
        if open {
            return shows(hash, presses).unwrap_or_else(|| presses.clone());
        }
        let about = of(hash, &say(Chrome::Wide, &Presses::new(), None))
            .asks
            .unwrap_or_default();
        dock::hidden(
            &about,
            &Route::parse(hash),
            &say(Chrome::Wide, presses, None),
        )
    }

    proptest! {
        /// A press holds on its page and nowhere else, after any presses before it.
        #[test]
        fn a_press_holds_on_its_page_and_nowhere_else(
            before in prop::collection::vec((0..PAGES.len(), any::<bool>()), 0..6),
            at in 0..PAGES.len(),
            open in any::<bool>(),
            talking in any::<bool>(),
        ) {
            let talk = Some(("todo:life/file-permit", if talking { Talk::Talking } else { Talk::Quiet }));
            let presses = before.iter().fold(Presses::new(), |p, (i, o)| press(PAGES[*i], &p, *o));
            let p = PAGES[at];
            let after = press(p, &presses, open);
            let read = |q: &str, ps: &Presses| {
                let s = of(q, &say(Chrome::Wide, ps, talk));
                (s.dock, s.asks)
            };
            prop_assert_eq!(matches!(read(p, &after).0, Dock::Held { .. }), open);
            let key = |q: &str| shows(q, &Presses::new());
            for q in PAGES.iter().filter(|q| key(q) != key(p)) {
                prop_assert_eq!(read(q, &after), read(q, &presses), "{}", q);
            }
        }

        /// The width reaches the rule only as the chrome: on a page about one thing the chrome changes
        /// nothing, and on a page of many things a phone's shows nothing, whatever was pressed.
        #[test]
        fn the_rule_reads_the_width_only_as_the_chrome(at in 0..PAGES.len(), open in any::<bool>()) {
            let p = PAGES[at];
            let presses = press(p, &Presses::new(), open);
            let wide = of(p, &say(Chrome::Wide, &presses, None));
            let phone = of(p, &say(Chrome::Phone, &presses, None));
            if p.starts_with("#/todo/") || p.starts_with("#/mail/") {
                prop_assert_eq!(wide, phone);
            } else {
                prop_assert_eq!(phone, Said { dock: Dock::Absent, door: Door::None, asks: None });
            }
        }
    }
}
