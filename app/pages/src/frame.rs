//! The chrome every page of reads stands in: the head in every standing, a placeholder while an
//! answer is missing, the box's words and a retry when it will not come, and a line above what
//! the tab last read.

use viewtree::Node;
use viewtree::reads::{Again, Frame, Head, Standing};

use crate::chrome::{self, Chrome, Masthead, Shape, Status, Width};
use crate::zone::{self, Offset};

pub(crate) struct Framed;

impl Frame for Framed {
    /// The person's zone as the other pages are given it: the offsets their instants are said by.
    type Data = Vec<Offset>;

    fn draw(
        offsets: &Vec<Offset>,
        head: Head<Again>,
        standing: Standing<Node<Again>>,
    ) -> Node<Again> {
        let (status, body) = match standing {
            Standing::Shown(body) => (Status::Quiet, vec![body]),
            Standing::Behind { body, since } => (
                Status::Behind {
                    since: zone::when_ms(offsets, since),
                    failed: Some(("the box could not be reached".to_owned(), Again)),
                },
                vec![body],
            ),
            Standing::Loading => (Status::Waiting, Vec::new()),
            Standing::Refused { words } => (
                Status::Failed {
                    e: words,
                    retry: Again,
                },
                Vec::new(),
            ),
        };
        let c = Chrome {
            class: "readspage",
            title: head.title,
            masthead: Masthead::Page,
            width: Width::Column,
            back: None,
            legend: None,
            now: head.text,
            shape: Shape::Lines,
        };
        chrome::page(c, status, body)
    }
}
