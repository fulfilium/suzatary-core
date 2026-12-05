//! Finding a turn across every conversation, for the search route and `recall`: what the owner
//! said and the secretary answered, never a verb's answer, which quotes mail.

use std::borrow::Borrow;

use crate::secretary::model::Turn;
use crate::secretary::store::{Kind, Stored};
use suzatary_base::conversation_id::ConversationId;

/// Trimmed, never empty, at most [`Needle::MAX`] characters, kept case-folded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Needle(Vec<char>);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotANeedle {
    #[error("say what to search for")]
    Empty,
    #[error("a search is at most {} characters", Needle::MAX)]
    Long,
}

impl Needle {
    pub const MAX: usize = 200;

    pub fn new(text: &str) -> Result<Self, NotANeedle> {
        let text = text.trim();
        if text.is_empty() {
            Err(NotANeedle::Empty)
        } else if text.chars().count() > Self::MAX {
            Err(NotANeedle::Long)
        } else {
            Ok(Self(text.chars().map(fold).collect()))
        }
    }

    #[must_use]
    pub fn found_in(&self, text: &str) -> bool {
        excerpt(text, self, 0).is_some()
    }

    /// With `context` characters either side, on one line.
    #[must_use]
    pub fn excerpt(&self, text: &str, context: usize) -> Option<String> {
        excerpt(text, self, context)
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, prodrome_json::FromJson, ts_rs::TS,
)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "SearchSide")]
pub enum Side {
    Person,
    Answer,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, prodrome_json::FromJson, ts_rs::TS)]
#[ts(rename = "SearchHit")]
pub struct Hit {
    #[ts(type = "string")]
    pub conversation: ConversationId,
    pub title: String,
    pub kind: Kind,
    /// Absolute index, which a window opens at.
    pub turn: usize,
    pub at: String,
    pub side: Side,
    /// With `context` characters either side, on one line.
    pub excerpt: String,
}

/// Characters a list's hit keeps either side of the match.
pub const LIST_CONTEXT: usize = 48;

/// Enough to read what was decided, never a whole transcript through a side door.
pub const RECALL_CONTEXT: usize = 280;

/// Ten when asked for no number; between one and fifty.
#[must_use]
pub fn recall_limit(asked: Option<usize>) -> usize {
    asked.unwrap_or(10).clamp(1, 50)
}

#[must_use]
pub fn recalled(query: &str, hits: &[Hit]) -> serde_json::Value {
    serde_json::json!({
        "query": query,
        "hits": hits.iter().map(|hit| serde_json::json!({
            "conversation": hit.conversation.as_str(),
            "title": hit.title,
            "turn": hit.turn,
            "who": match hit.side {
                Side::Person => "person",
                Side::Answer => "model",
            },
            "at": hit.at,
            "text": hit.excerpt,
        })).collect::<Vec<_>>(),
    })
}

/// The words a turn says to a reader, and whose: a person's, or a finished answer's (a model
/// turn with no calls), where they are not blank. A trace, a tool, an act, erased words and a
/// text of whitespace say none: the one rule the search, the list's last line and a row's walk
/// read a turn by.
#[must_use]
pub fn words(turn: &Turn) -> Option<(Side, &str)> {
    let said = match turn {
        Turn::Person { text, .. } => (Side::Person, text),
        Turn::Model { text, calls } if calls.is_empty() => (Side::Answer, text),
        Turn::Model { .. } | Turn::Tool { .. } | Turn::Act { .. } | Turn::Erased { .. } => {
            return None;
        }
    };
    (!said.1.trim().is_empty()).then_some((said.0, said.1.as_str()))
}

/// Newest first, at most `limit`; ties on `at` break by conversation and index. An answer is a
/// finished one (a model turn with no calls); text on the way to a verb is part of the trace.
#[must_use]
pub fn search<S: Borrow<Stored>>(
    conversations: &[S],
    needle: &Needle,
    context: usize,
    limit: usize,
) -> Vec<Hit> {
    let mut hits: Vec<Hit> = conversations
        .iter()
        .map(Borrow::borrow)
        .flat_map(|stored: &Stored| {
            stored
                .turns
                .iter()
                .enumerate()
                // Set-aside turns are never delivered, and `recall` is a delivery.
                .filter(|(index, _)| stored.is_live(*index))
                .filter_map(move |(index, said)| {
                    let (side, text) = words(&said.turn)?;
                    excerpt(text, needle, context).map(|excerpt| Hit {
                        conversation: stored.id.clone(),
                        title: stored.heading().into_owned(),
                        kind: stored.kind,
                        turn: index,
                        at: suzatary_inbox::secretary::stamp::stamp(said.at),
                        side,
                        excerpt,
                    })
                })
        })
        .collect();
    hits.sort_by(|a, b| {
        b.at.cmp(&a.at)
            .then_with(|| a.conversation.cmp(&b.conversation))
            .then_with(|| b.turn.cmp(&a.turn))
    });
    hits.truncate(limit);
    hits
}

/// One character to one, so a match's position in the folded text is its position in the
/// original (`str::to_lowercase` can lengthen a string).
#[must_use]
pub fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// Every run of whitespace one space; `None` when there is no match.
fn excerpt(text: &str, needle: &Needle, context: usize) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let width = needle.0.len();
    let at = (0..=chars.len().checked_sub(width)?).find(|&start| {
        chars[start..start + width]
            .iter()
            .zip(&needle.0)
            .all(|(&c, &n)| fold(c) == n)
    })?;
    Some(around(&chars, at, width, context))
}

/// Every run of whitespace one space, and an ellipsis where the text was cut.
#[must_use]
pub fn around(chars: &[char], at: usize, width: usize, context: usize) -> String {
    let from = at.saturating_sub(context);
    let to = (at + width + context).min(chars.len());
    let body = chars[from..to]
        .iter()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "{}{body}{}",
        if from > 0 { "…" } else { "" },
        if to < chars.len() { "…" } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secretary::store::Entry;

    fn conversation(slug: &str, title: &str, turns: &[(&str, Turn)]) -> Stored {
        let mut entries = vec![Entry::Opened {
            at: suzatary_base::capability::Datetime::new(2026, 9, 25, 9, 0, 0, 0)
                .expect("an instant"),
            title: suzatary_memory::secretary::words::Words::kept(title.to_owned()),
            model: "m".to_owned(),
            kind: if slug == "default" {
                crate::secretary::store::Kind::Default
            } else {
                crate::secretary::store::Kind::Topic
            },
        }];
        entries.extend(turns.iter().map(|(at, turn)| Entry::Said {
            at: crate::secretary::store::instant(at),
            turn: turn.clone(),
            by: None,
        }));
        Stored::of(&ConversationId::new(slug).expect("a slug"), &entries).expect("a conversation")
    }

    fn person(text: &str) -> Turn {
        Turn::Person {
            text: text.to_owned(),
            references: Vec::new(),
            attachments: Vec::new(),
        }
    }

    fn answer(text: &str) -> Turn {
        Turn::Model {
            text: text.to_owned(),
            calls: Vec::new(),
        }
    }

    fn calling(text: &str) -> Turn {
        Turn::Model {
            text: text.to_owned(),
            calls: vec![crate::secretary::model::ToolCall {
                verb: "show".into(),
                args: std::collections::BTreeMap::new(),
            }],
        }
    }

    fn tool(text: &str) -> Turn {
        Turn::Tool {
            verb: "show".into(),
            answer: text.to_owned(),
            outcome: crate::secretary::outcome::Outcome::Answered,
            files: Vec::new(),
        }
    }

    fn needle(text: &str) -> Needle {
        Needle::new(text).expect("a needle")
    }

    /// A verb's answer never matches, because it quotes mail, nor the text on the way to a verb.
    #[test]
    fn it_reads_what_was_said_and_answered_and_never_a_verb() {
        let all = [
            conversation(
                "default",
                "Secretary",
                &[
                    ("2026-09-25T09:01:00", person("When is the PERMIT due?")),
                    ("2026-09-25T09:01:30", calling("Checking the permit mail")),
                    ("2026-09-25T09:02:00", tool("Subject: permit notice")),
                    (
                        "2026-09-25T09:03:00",
                        answer("The permit is due on the 3rd."),
                    ),
                ],
            ),
            conversation(
                "2026-09-24-1",
                "",
                &[("2026-09-24T10:00:00", person("Nothing here"))],
            ),
        ];
        let hits = search(&all, &needle("permit"), LIST_CONTEXT, 10);
        assert_eq!(
            hits.iter()
                .map(|hit| (hit.turn, hit.side))
                .collect::<Vec<_>>(),
            vec![(3, Side::Answer), (0, Side::Person)],
            "newest first, the verb's answer and the calling turn skipped"
        );
        assert_eq!(hits[0].title, "Secretary");
        assert_eq!(hits[0].kind, Kind::Default);
        assert!(search(&all, &needle("notice"), LIST_CONTEXT, 10).is_empty());
        assert_eq!(
            search(&all, &needle("nothing"), LIST_CONTEXT, 10)[0].title,
            "New topic"
        );
        assert_eq!(
            search(&all, &needle("e"), LIST_CONTEXT, 1).len(),
            1,
            "the limit holds"
        );
    }
}
