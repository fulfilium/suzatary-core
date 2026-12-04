//! What the header says each time the tab moves: the bar, and the live line.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::destination::Tab;
use crate::link::{Line, Link};
use crate::nav::{Nav, Standing};

/// The desk's bar and what the tab holds beside it.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(rename = "HeaderAsk")]
pub(crate) struct Asked {
    bar: Vec<Tab>,
    standing: Standing,
    link: Link,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(rename = "ShellHeader")]
pub(crate) struct Header {
    nav: Nav,
    live: Line,
}

pub(crate) fn of(asked: Asked) -> Header {
    Header {
        nav: Nav::of(&asked.bar, asked.standing),
        live: asked.link.line(),
    }
}
