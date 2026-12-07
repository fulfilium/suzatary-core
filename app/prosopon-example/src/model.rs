use prodrome_json::FromJson;
use prosopon::answered;
use viewtree::kit::{button, para};
use viewtree::node::block;
use viewtree::{Answer, Node, Text, view};

use crate::Effect;
use crate::ask::Ask;
use crate::msg::Msg;
use crate::row::{Row, RowId, Said};

#[derive(Debug, Default)]
pub struct Model {
    count: i64,
    rows: Vec<Row>,
    next: u32,
}

/// What the host answers an [`Ask::Typeset`] with.
#[derive(Debug, FromJson)]
struct Typeset {
    html: String,
}

impl Model {
    /// The first count is typeset too.
    #[must_use]
    pub fn start() -> (Self, Vec<Effect>) {
        let model = Self::default();
        let asked = model.typeset();
        (model, vec![asked])
    }

    #[must_use]
    pub fn count(&self) -> i64 {
        self.count
    }

    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Increment => self.count_to(self.count.saturating_add(1)),
            Msg::Decrement => self.count_to(self.count.saturating_sub(1)),
            Msg::AddRow => {
                let id = RowId(self.next);
                self.next += 1;
                self.rows.push(Row {
                    id,
                    words: String::new(),
                });
                vec![Effect::Focus { field: id.key() }]
            }
            Msg::Row(id, said) => {
                self.said(id, said);
                Vec::new()
            }
            Msg::Answered(Ask::Typeset { count }, answer) => typeset(count, answer),
        }
    }

    fn count_to(&mut self, count: i64) -> Vec<Effect> {
        self.count = count;
        vec![self.typeset()]
    }

    fn typeset(&self) -> Effect {
        Effect::Get {
            ask: Ask::Typeset { count: self.count },
            path: format!("/typeset/{}", self.count),
        }
    }

    /// A row that is gone, or already at the end it is moved toward, changes nothing.
    fn said(&mut self, id: RowId, said: Said) {
        let Some(at) = self.rows.iter().position(|r| r.id == id) else {
            return;
        };
        match said {
            Said::Typed(words) => self.rows[at].words = words,
            Said::Up => {
                if let Some(above) = at.checked_sub(1) {
                    self.rows.swap(above, at);
                }
            }
            Said::Down => {
                if at + 1 < self.rows.len() {
                    self.rows.swap(at, at + 1);
                }
            }
        }
    }

    #[must_use]
    pub fn view(&self) -> Node<Msg> {
        let last = self.rows.len().saturating_sub(1);
        let rows = self.rows.iter().enumerate().map(|(i, row)| {
            let id = row.id;
            (
                id.key(),
                row.view(i == 0, i == last)
                    .map(move |said| Msg::Row(id, said)),
            )
        });
        view! { Div "example" [
            view! { Section "counter" [
                para("count", format!("Count: {}", self.count)),
                button("decrement", "-", Msg::Decrement, false),
                button("increment", "+", Msg::Increment, false),
            ] },
            view! { Section "typeset" [block(Ask::key(self.count), self.count.to_string())] },
            view! { Section "rows" [
                button("add", "Add a row", Msg::AddRow, false),
                view! { Ul "rowlist" => rows },
            ] },
        ] }
    }
}

fn typeset(count: i64, answer: Answer<Text>) -> Vec<Effect> {
    match answered::<Typeset>(answer) {
        Ok(Typeset { html }) => vec![Effect::Rendered {
            pairs: vec![(Ask::key(count), html)],
        }],
        Err(words) => vec![Effect::Toast { words }],
    }
}
