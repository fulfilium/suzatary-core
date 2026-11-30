//! The keyboard's map (`action`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::destination;
use crate::route::Route;
use crate::runtime::ActName;

/// A key pressed, as the host read it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub(crate) struct Press {
    /// `KeyboardEvent.key`.
    pub(crate) key: String,
    /// An input, a textarea, a select or a contenteditable has the keyboard.
    pub(crate) typing: bool,
    /// `g` was pressed just before.
    pub(crate) armed: bool,
    /// Ctrl, Cmd or Alt is held.
    pub(crate) modified: bool,
    /// The page the desk read the address as: on a conversation, `a` would focus the compose box
    /// already on screen.
    pub(crate) here: Option<Route>,
}

/// What a key means. The first eight are the page's; the rest are the shell's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "KeyAction")]
pub(crate) enum Action {
    Move {
        by: i8,
    },
    Open,
    /// Close it again: the in-place todo, the fold, then up to the parent.
    Close,
    Act {
        name: ActName,
    },
    /// Undo and redo apply in any state, and only the box refuses them.
    Undo,
    Redo,
    Search,
    Add,
    /// Close the top thing that is open, or clear the cursor if nothing is.
    Escape,
    Help,
    Palette,
    /// The `g` prefix: the next key is a destination.
    Arm,
    Go {
        /// `#` first.
        href: String,
    },
}

/// What the key means where it lands, if anything. A focused field keeps every key but Escape,
/// and a modified key is the browser's except ⌘K. `g` then a destination's key goes there
/// (`destination::all`). The host dispatches what this answers; a page hears its own keys through
/// its `Keys` subscription.
#[must_use]
pub(crate) fn action(p: &Press) -> Option<Action> {
    // The palette works while typing, so a person can leave a field without deciding where first.
    if p.modified {
        return matches!(p.key.as_str(), "k" | "K").then_some(Action::Palette);
    }
    if p.typing {
        return (p.key == "Escape").then_some(Action::Escape);
    }
    if p.armed {
        let key = p.key.to_lowercase();
        return destination::all()
            .into_iter()
            .find(|d| d.key.is_some_and(|k| key == k.to_string()))
            .map(|d| Action::Go {
                href: d.route.href(),
            });
    }
    Some(match p.key.as_str() {
        "j" => Action::Move { by: 1 },
        "k" => Action::Move { by: -1 },
        "Enter" | "l" => Action::Open,
        "h" => Action::Close,
        "c" => Action::Act {
            name: ActName::Done,
        },
        "x" => Action::Act {
            name: ActName::Cancel,
        },
        // Nothing on the conversation page itself: the compose box is already on screen.
        "a" if matches!(p.here, Some(Route::Conversation { .. })) => return None,
        "a" => Action::Go { href: ask().href() },
        "u" => Action::Undo,
        // Shift alone is no modifier, so the key is already uppercase.
        "U" => Action::Redo,
        "/" => Action::Search,
        "n" => Action::Add,
        "Escape" => Action::Escape,
        "?" => Action::Help,
        "g" => Action::Arm,
        _ => return None,
    })
}

/// "Ask the secretary" from anywhere: the compose box of the default conversation.
pub(crate) fn ask() -> Route {
    Route::Secretary {
        refs: Vec::new(),
        topics: Vec::new(),
        focus: true,
    }
    .forwarded()
}

/// A row of the shortcuts sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub(crate) struct Shortcut {
    pub(crate) keys: String,
    pub(crate) what: String,
}

/// What the shortcuts sheet lists, the `g` rows from the destinations themselves.
#[must_use]
pub(crate) fn shortcuts() -> Vec<Shortcut> {
    let row = |keys: &str, what: &str| Shortcut {
        keys: keys.to_owned(),
        what: what.to_owned(),
    };
    let gone: Vec<(char, &str)> = destination::all()
        .iter()
        .filter_map(|d| d.key.map(|k| (k, d.label)))
        .collect();
    let keys = gone
        .iter()
        .map(|(k, _)| format!("g {k}"))
        .collect::<Vec<_>>()
        .join(" / ");
    let places = gone
        .iter()
        .map(|(_, label)| label.to_lowercase())
        .collect::<Vec<_>>()
        .join(" / ");
    vec![
        row("j / k", "move down / up the list"),
        row(
            "l / Enter",
            "open what is under the cursor: a fold, then the todo in place",
        ),
        row("h", "close it again, then climb to the group"),
        row("a", "ask the secretary, from anywhere"),
        row("c", "mark it done"),
        row("x", "cancel it"),
        row("u", "undo its last event"),
        row("U", "redo the event an undo just undid"),
        row("/", "search"),
        row("n", "add a todo"),
        row("⌘K / Ctrl-K", "the command palette"),
        row(&keys, &places),
        row("Escape", "close a sheet, or clear the cursor"),
        row("?", "this list"),
    ]
}

#[cfg(test)]
mod tests {
    // The keyboard's map. The failure it prevents is a letter eaten: someone typing a todo's body
    // that holds "c" and watching another todo get completed.

    use proptest::prelude::*;

    use super::{Action, Press, action, shortcuts};
    use crate::destination::{self, Part};
    use crate::route::Route;

    fn press(key: &str) -> Press {
        Press {
            key: key.to_owned(),
            typing: false,
            armed: false,
            modified: false,
            here: None,
        }
    }

    fn armed(key: &str) -> Press {
        Press {
            armed: true,
            ..press(key)
        }
    }

    /// Any key a person can press: letters, the named keys, and text of its own.
    fn key() -> impl Strategy<Value = String> {
        prop_oneof![
            "[a-zA-Z0-9/?;' ]",
            prop::sample::select(vec![
                "Enter",
                "Escape",
                "Tab",
                "ArrowDown",
                "F5",
                "Backspace",
                "é",
                "ك"
            ])
            .prop_map(str::to_owned),
            ".{0,3}",
        ]
    }

    proptest! {
        /// A focused field keeps every key but Escape, whatever was pressed before; a modified key
        /// is the browser's but the palette's chord, in a field or not.
        #[test]
        fn a_field_keeps_its_keys(k in key(), was in any::<bool>(), modified in any::<bool>(), on in any::<bool>()) {
            let here = on.then(|| Route::parse("#/secretary/default"));
            let p = Press { key: k.clone(), typing: true, armed: was, modified, here };
            let want = match (modified, k.as_str()) {
                (true, "k" | "K") => Some(Action::Palette),
                (false, "Escape") => Some(Action::Escape),
                (true | false, _) => None,
            };
            prop_assert_eq!(action(&p), want);
        }

        /// An armed prefix takes the key: a destination's, or nothing, never the unprefixed key's.
        #[test]
        fn an_armed_prefix_swallows_the_key(k in key()) {
            let taken = matches!(action(&armed(&k)), None | Some(Action::Go { .. }));
            prop_assert!(taken, "{} after g", k);
        }
    }

    /// `g` then a key reaches exactly the destinations that have one, in the list's order, and every
    /// place of the bar is among them.
    #[test]
    fn the_g_table_and_the_bar_name_the_same_places_in_the_same_order() {
        let keyed: Vec<String> = destination::all()
            .into_iter()
            .filter(|d| d.key.is_some())
            .map(|d| d.route.href())
            .collect();
        let reached: Vec<String> = ('a'..='z')
            .filter_map(|k| match action(&armed(&k.to_string())) {
                Some(Action::Go { href }) => Some((k, href)),
                Some(_) | None => None,
            })
            .map(|(k, href)| {
                let d = destination::all()
                    .into_iter()
                    .find(|d| d.key == Some(k))
                    .expect("a key goes to its own destination");
                assert_eq!(d.route.href(), href);
                href
            })
            .collect();
        let mut ordered = reached.clone();
        ordered.sort_by_key(|h| keyed.iter().position(|k| k == h));
        assert_eq!(ordered, keyed);
        for d in destination::all().iter().filter(|d| d.part == Part::Bar) {
            assert!(
                keyed.contains(&d.route.href()),
                "{} has no `g` key",
                d.label
            );
        }
        let upper = action(&armed("B"));
        assert_eq!(
            upper,
            action(&armed("b")),
            "a prefixed key is read in either case"
        );
    }

    #[test]
    fn each_key_means_its_one_action() {
        let ask = Some(Action::Go {
            href: "#/secretary/default?focus=1".to_owned(),
        });
        assert_eq!(action(&press("a")), ask);
        let on = Press {
            here: Some(Route::parse("#/secretary/default")),
            ..press("a")
        };
        assert_eq!(
            action(&on),
            None,
            "the compose box `a` would focus is on screen"
        );
        assert_eq!(action(&press("j")), Some(Action::Move { by: 1 }));
        assert_eq!(action(&press("k")), Some(Action::Move { by: -1 }));
        assert_eq!(action(&press("l")), action(&press("Enter")));
        assert_eq!(action(&press("U")), Some(Action::Redo));
        assert_eq!(action(&press("g")), Some(Action::Arm));
        for unbound in ["q", "F5", "Tab", "ArrowDown", " "] {
            assert_eq!(action(&press(unbound)), None, "{unbound}");
        }
        assert_eq!(
            action(&armed("b")),
            Some(Action::Go {
                href: "#/briefings/today".to_owned()
            })
        );
    }

    /// The sheet is prose beside a table: every key it advertises does something.
    #[test]
    fn every_key_the_sheet_advertises_does_something() {
        for row in shortcuts() {
            for keys in row.keys.split(" / ") {
                let did = if let Some(k) = keys.strip_prefix("g ") {
                    action(&armed(k))
                } else if keys.contains('⌘') || keys.contains("Ctrl") {
                    let k = keys
                        .chars()
                        .last()
                        .expect("a chord")
                        .to_lowercase()
                        .to_string();
                    action(&Press {
                        modified: true,
                        ..press(&k)
                    })
                } else {
                    action(&press(keys))
                };
                assert!(did.is_some(), "{keys} is advertised and does nothing");
            }
        }
    }
}
