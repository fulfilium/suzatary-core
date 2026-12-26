//! One mail thread, oldest first, with only the newest open. Bodies are text.

use prodrome_json::FromJson;
use suzatary_api::wire::{MailPage, ThreadPayload};
use suzatary_base::reference::{Reference, ThreadId};
use ts_rs::TS;
use viewtree::Attr::Href;
use viewtree::{Node, view};

use crate::chrome::told;
use crate::mailrow::{account, arrived, body, decided, remembered, sender, subject, todo};
use crate::named::Names;
use crate::places::{Place, Question};
use crate::reading::{FOLDS, Folded, Msg, View};
use crate::zone::Offset;
use components::{Disclosure, Fold, Folds};
use prosopon::answered;
use viewtree::Answer;

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "ThreadAt")]
pub struct At {
    pub id: String,
}

#[derive(Debug, Clone)]
pub enum Thread {}

impl View for Thread {
    type At = At;
    type Of = ThreadPayload;
    const CLASS: &'static str = "mailthread";

    fn path(a: &At) -> String {
        Question::Thread(&a.id).path()
    }

    fn back(_: &At) -> Option<(&'static str, Place<'_>)> {
        Some((
            "Mail",
            Place::Mail {
                query: "",
                account: "",
            },
        ))
    }

    fn read(a: Answer) -> Result<ThreadPayload, String> {
        answered(a)
    }

    fn title(_: &At, v: Option<&ThreadPayload>) -> String {
        v.and_then(|t| t.messages.first())
            .map_or("Conversation", |p| subject(&p.message.row))
            .to_owned()
    }

    fn legend(_: &At, _: &[Offset], v: Option<&ThreadPayload>) -> Option<String> {
        Some(v.map_or_else(String::new, |t| {
            let n = t.messages.len();
            format!(
                "{n} message{}, oldest first · notmuch thread {}",
                suzatary_base::spelling::plural(n, "", "s"),
                t.thread
            )
        }))
    }

    fn body(
        _: &At,
        offsets: &[Offset],
        _: Names<'_>,
        v: &ThreadPayload,
        folds: &Folds<Folded, FOLDS>,
    ) -> Vec<Node<Msg>> {
        let n = v.messages.len();
        v.messages
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let unset = Fold::of_open(i + 1 == n);
                block(
                    offsets,
                    p,
                    folds.of(&Folded::Message(p.message.row.id.clone()), unset),
                )
            })
            .collect()
    }

    fn subjects(v: &ThreadPayload) -> Vec<(Reference, String)> {
        let whole = v
            .messages
            .first()
            .and_then(|p| remembered(&p.message.row))
            .and_then(|(_, words)| {
                ThreadId::new(v.thread.as_str())
                    .ok()
                    .map(|id| (Reference::Thread { id }, words))
            });
        v.messages
            .iter()
            .filter_map(|p| remembered(&p.message.row))
            .chain(whole)
            .collect()
    }
}

fn block(offsets: &[Offset], p: &MailPage, open: Fold) -> Node<Msg> {
    let row = &p.message.row;
    let cut = p.message.truncated.then(|| told("", "Cut at 200 KB."));
    let who = [Some(sender(row).to_owned()), arrived(offsets, row)];
    let who = who.into_iter().flatten().collect::<Vec<_>>().join(" · ");
    view! { Div "why threadmsg" [
        Disclosure::new(who, open, format!("thread-{}", row.id)).drawn("", Msg::Fold(Folded::Message(row.id.clone()), open.flip()), || vec![view! { Div "threadbody" [
            view! { Div "mailchips" [
                account(row),
                decided(row),
                todo(row),
                view! { A "hashlink" {Href => Place::Message(&row.id).href()} ["open"] },
            ] },
            body(&p.message.body),
            cut,
        ] }]),
    ] }
}
