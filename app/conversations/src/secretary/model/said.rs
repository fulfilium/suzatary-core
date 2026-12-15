use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::secretary::model::ToolCall;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Envelope(Envelope),
    /// The reply trimmed, when nothing in it is shaped like the envelope or written as a call.
    Plain(String),
    /// Shaped like the envelope and not one, or a call in markup: no answer to show the owner.
    Malformed(Malformed),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub say: String,
    pub calls: Vec<ToolCall>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Malformed {
    pub text: String,
    /// serde's words, which can quote the reply, or the call tag it wrote.
    pub error: String,
}

/// The envelope as it arrives; a key it does not name is ignored, in a call too.
#[derive(Deserialize)]
struct Wire {
    #[serde(default)]
    say: String,
    #[serde(default)]
    calls: Vec<WireCall>,
}

#[derive(Deserialize)]
struct WireCall {
    verb: String,
    #[serde(default)]
    args: BTreeMap<String, Value>,
}

/// The key that makes text shaped like the envelope even where no object around it reads.
const CALLS: &str = "\"calls\"";

/// The tag names of a model's own call syntax. The secretary has no tools, so a call written
/// in it runs nothing.
const CALL_TAGS: [&str; 3] = ["function_calls", "invoke", "parameter"];

impl Said {
    /// The OBJECTS of `text` are the JSON objects at its top level, fences and prose between
    /// them; one is SHAPED when it has a `say` or `calls` key. The last shaped object that reads
    /// is the envelope, and the text outside it is dropped. Else a shaped object, a `"calls"` in
    /// no object, or a call tag makes it malformed; else it is plain.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        // The prose around an envelope is the model's note to itself ("Search mail for …"); the
        // owner reads `say`, and joining the two would show a step or the answer twice.
        let shaped: Vec<Map<String, Value>> = objects(text)
            .into_iter()
            .filter(|object| object.contains_key("say") || object.contains_key("calls"))
            .collect();
        let mut last_error = None;
        for object in shaped.into_iter().rev() {
            match serde_json::from_value::<Wire>(Value::Object(object)) {
                Ok(wire) => return Said::Envelope(wire.into()),
                Err(error) => last_error = last_error.or_else(|| Some(error.to_string())),
            }
        }
        // A `"calls"` in no object is an envelope cut off or broken: the error is the syntax
        // error at the `{` that opens it.
        match last_error.or_else(|| broken(text)).or_else(|| markup(text)) {
            Some(error) => Said::Malformed(Malformed {
                text: text.to_owned(),
                error,
            }),
            None => Said::Plain(text.trim().to_owned()),
        }
    }

    /// A plain answer is words with no call.
    ///
    /// # Errors
    /// The malformed reply.
    pub fn answer(self) -> Result<Envelope, Malformed> {
        match self {
            Said::Envelope(envelope) => Ok(envelope),
            Said::Plain(say) => Ok(Envelope {
                say,
                calls: Vec::new(),
            }),
            Said::Malformed(malformed) => Err(malformed),
        }
    }
}

impl From<Wire> for Envelope {
    fn from(wire: Wire) -> Self {
        Self {
            say: wire.say,
            calls: wire
                .calls
                .into_iter()
                .map(|call| ToolCall {
                    verb: call.verb.into(),
                    args: call.args,
                })
                .collect(),
        }
    }
}

/// The objects at the top level of `text`, in order.
fn objects(text: &str) -> Vec<Map<String, Value>> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(open) = text[at..].find('{').map(|offset| at + offset) {
        let mut stream = serde_json::Deserializer::from_str(&text[open..]).into_iter::<Value>();
        match stream.next() {
            Some(Ok(Value::Object(object))) => {
                found.push(object);
                at = open + stream.byte_offset();
            }
            Some(Ok(_) | Err(_)) | None => at = open + 1,
        }
    }
    found
}

/// The syntax error of the object that opens the first `"calls"` in `text`, or what says there
/// is none; nothing when `text` holds no `"calls"`.
fn broken(text: &str) -> Option<String> {
    let calls = text.find(CALLS)?;
    Some(text[..calls].rfind('{').map_or_else(
        || "`\"calls\"` stands outside any object".to_owned(),
        |open| match serde_json::from_str::<Value>(&text[open..]) {
            Err(error) => error.to_string(),
            Ok(_) => "the object holding `\"calls\"` is not one object".to_owned(),
        },
    ))
}

/// The error naming the first call tag in `text`, if any: `<`, an optional `/` and `prefix:`,
/// then a name of [`CALL_TAGS`] followed by a space, `>` or a line end. A closing tag is
/// enough, so a reply whose opening tags were cut off is still found.
fn markup(text: &str) -> Option<String> {
    text.match_indices('<').find_map(|(at, _)| {
        let after = &text[at + 1..];
        let named = after.strip_prefix('/').unwrap_or(after);
        let named = named
            .split_once(':')
            .filter(|(prefix, _)| {
                !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_alphanumeric())
            })
            .map_or(named, |(_, name)| name);
        CALL_TAGS
            .into_iter()
            .find(|tag| {
                named
                    .strip_prefix(tag)
                    .is_some_and(|rest| rest.starts_with([' ', '>', '\n', '\r']))
            })
            .map(|tag| {
                format!("it writes a call as `<{tag}>` markup, which runs nothing; a verb runs only as an item of `calls`")
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope(said: Said) -> Envelope {
        match said {
            Said::Envelope(envelope) => envelope,
            other => panic!("not an envelope: {other:?}"),
        }
    }

    /// The reply of 2026-12-02: a sentence, a blank line, then the envelope, whose first call
    /// has a key no call names (`query_note`), which is ignored.
    #[test]
    fn a_sentence_before_the_envelope_is_dropped_and_every_call_runs() {
        let reply = concat!(
            "Search mail for building/package notices.\n\n",
            r#"{"say": "Searching your mail for building notices about packages and the package room.", "calls": [{"verb": "search", "query_note": "", "args": {"query": "package room", "limit": 15}}, {"verb": "search", "args": {"query": "(packages OR parcel OR mailroom OR \"package room\") AND (building OR residents OR management OR concierge)", "limit": 15}}, {"verb": "recall", "args": {"query": "package room"}}]}"#,
        );
        let read = envelope(Said::parse(reply));
        assert_eq!(
            read.say,
            "Searching your mail for building notices about packages and the package room."
        );
        let verbs: Vec<&str> = read.calls.iter().map(|call| call.verb.as_str()).collect();
        assert_eq!(verbs, ["search", "search", "recall"]);
        assert_eq!(read.calls[0].args.get("limit"), Some(&Value::from(15)));
    }

    /// Prose after the envelope is dropped, the last of two fenced envelopes is read, and a fence
    /// may carry a language tag.
    #[test]
    fn the_envelope_is_found_among_prose_and_fences() {
        for (reply, say, verbs) in [
            (
                "{\"say\": \"Done.\", \"calls\": []}\n\nLet me know if you need more.",
                "Done.",
                vec![],
            ),
            (
                "First:\n```\n{\"say\": \"one\"}\n```\nThen:\n```\n{\"say\": \"two\"}\n```\n",
                "two",
                vec![],
            ),
            (
                "```json\n{\"say\": \"x\", \"calls\": [{\"verb\": \"weather\"}]}\n```",
                "x",
                vec!["weather"],
            ),
        ] {
            let read = envelope(Said::parse(reply));
            assert_eq!(read.say, say, "{reply}");
            let called: Vec<&str> = read.calls.iter().map(|call| call.verb.as_str()).collect();
            assert_eq!(called, verbs, "{reply}");
        }
    }

    /// A call with no `verb` fails the whole envelope: no call of it is half read.
    #[test]
    fn a_call_without_a_verb_is_malformed() {
        let text = r#"{"say": "x", "calls": [{"args": {}}]}"#;
        match Said::parse(text) {
            Said::Malformed(malformed) => {
                assert_eq!(malformed.text, text);
                assert!(malformed.error.contains("verb"), "{}", malformed.error);
            }
            other => panic!("not malformed: {other:?}"),
        }
    }

    #[test]
    fn an_envelope_cut_off_is_malformed() {
        let said = Said::parse("Here:\n{\"say\": \"x\", \"calls\": [{\"verb\": \"search\"}");
        assert!(matches!(said, Said::Malformed(_)), "{said:?}");
    }

    /// An object that is not shaped like the envelope is prose, whatever its keys.
    #[test]
    fn prose_with_an_unshaped_object_is_a_plain_answer() {
        let text = "  The form takes {\"name\": \"Ada\"} as its body.  ";
        assert_eq!(Said::parse(text), Said::Plain(text.trim().to_owned()));
    }
}
