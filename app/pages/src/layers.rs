// The app's sheets, as the framework's one stack of layers (`components::stack`) names them.

use components::layers::{LayerId, Opener};
use components::sheet::Sheet as Panel;
use components::stack::{Named, Stack};
use components::{Edge, Fold, Inset};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use viewtree::Attr::{Class, Id};
use viewtree::node::slot;
use viewtree::{Node, view};

/// The sheets of the app. A layer that is not one of these cannot be pushed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Sheeted {
    /// The add sheet of the Todos page.
    Add,
    /// The Edit sheet of a todo, on the Todos page and on the todo's own.
    Edit,
    /// The palette.
    Find,
    /// The help on the keys, which `components::Keyboard` draws.
    Keys,
    /// The secretary's topic sheet.
    Topic,
    /// The tab bar's More sheet.
    More,
    /// The strip's panel.
    Strip,
    /// The strip's sheet of the applications that fit beside the page.
    Beside,
}

impl Named for Sheeted {
    const ALL: &'static [Sheeted] = &[
        Sheeted::Add,
        Sheeted::Edit,
        Sheeted::Find,
        Sheeted::Keys,
        Sheeted::Topic,
        Sheeted::More,
        Sheeted::Strip,
        Sheeted::Beside,
    ];

    fn id(self) -> LayerId {
        LayerId(match self {
            Sheeted::Add => "add",
            Sheeted::Edit => "edit",
            Sheeted::Find => "find",
            Sheeted::Keys => "keys",
            Sheeted::Topic => "topic",
            Sheeted::More => "more",
            Sheeted::Strip => "strip",
            Sheeted::Beside => "beside",
        })
    }
}

pub(crate) type Sheets = Stack<Sheeted, 8>;

/// A sheet that holds a form, in the window's layer, which stands above the strip and the tab bar.
pub(crate) fn raised<M: Clone + 'static>(
    sheet: Sheeted,
    title: &str,
    fold: Fold,
    inset: Inset,
    opener: Opener,
    flip: M,
    body: impl FnOnce() -> Node<M>,
) -> Node<M> {
    let open = fold == Fold::Open;
    let name = format!("{}sheet", sheet.id().0);
    let panel = Panel::new(
        sheet.id(),
        title,
        fold,
        format!("{name}body"),
        Edge::Foot(inset),
        opener,
    );
    view! { Div {Class => if open { "raised open" } else { "raised" }, Id => name} [
        slot(panel.drawn(flip, body)),
    ] }
}
