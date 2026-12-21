// The app's sheets, as the framework's one stack of layers (`components::stack`) names them.

use components::layers::LayerId;
use components::stack::{Named, Stack};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The sheets of the app. A layer that is not one of these cannot be pushed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Sheeted {
    /// The add sheet of the Todos page.
    Add,
    /// The palette and the shortcuts.
    Find,
    /// The secretary's topic sheet.
    Topic,
    /// The tab bar's More sheet.
    More,
}

impl Named for Sheeted {
    const ALL: &'static [Sheeted] = &[Sheeted::Add, Sheeted::Find, Sheeted::Topic, Sheeted::More];

    fn id(self) -> LayerId {
        LayerId(match self {
            Sheeted::Add => "add",
            Sheeted::Find => "find",
            Sheeted::Topic => "topic",
            Sheeted::More => "more",
        })
    }
}

pub(crate) type Sheets = Stack<Sheeted, 4>;
