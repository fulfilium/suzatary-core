//! `Said::parse` over generated replies: an envelope reads whole whatever prose and fences stand
//! around it, prose with no envelope is a plain answer, and a call with no verb, wherever it
//! stands, is no answer at all.

use proptest::prelude::*;
use serde_json::{Value, json};
use suzatary_conversations::secretary::model::ToolCall;
use suzatary_conversations::secretary::model::said::{Envelope, Said};

/// Prose a model writes around its envelope: braces and quotes, but no `:`, so no object with a
/// key can form in it.
fn prose() -> impl Strategy<Value = String> {
    "[A-Za-z0-9 .,{}\"`\n]{0,60}"
}

fn envelope() -> impl Strategy<Value = Envelope> {
    let call = (
        "[a-z_]{1,12}",
        prop::collection::btree_map("[a-z]{1,6}", "[A-Za-z0-9 ]{0,10}", 0..3),
    )
        .prop_map(|(verb, args)| ToolCall {
            verb: verb.into(),
            args: args
                .into_iter()
                .map(|(name, value)| (name, Value::from(value)))
                .collect(),
        });
    ("[A-Za-z0-9 .{}\"]{0,30}", prop::collection::vec(call, 0..3))
        .prop_map(|(say, calls)| Envelope { say, calls })
}

fn printed(envelope: &Envelope) -> String {
    json!({
        "say": envelope.say,
        "calls": envelope.calls.iter().map(|call| json!({"verb": call.verb.as_str(), "args": call.args})).collect::<Vec<_>>(),
    })
    .to_string()
}

/// How an envelope stands in its reply: bare, fenced, or fenced with a language tag.
fn fenced(body: &str, fence: u8) -> String {
    match fence {
        0 => body.to_owned(),
        1 => format!("```\n{body}\n```"),
        _ => format!("```json\n{body}\n```"),
    }
}

proptest! {
    #[test]
    fn an_envelope_reads_whole_among_prose(
        before in prose(),
        after in prose(),
        read in envelope(),
        fence in 0u8..3,
    ) {
        let reply = format!("{before}\n{}\n{after}", fenced(&printed(&read), fence));
        prop_assert_eq!(Said::parse(&reply), Said::Envelope(read));
    }

    #[test]
    fn of_two_envelopes_the_last_is_read(
        first in envelope(),
        last in envelope(),
        between in prose(),
    ) {
        let reply = format!("{}\n{between}\n{}", fenced(&printed(&first), 1), fenced(&printed(&last), 2));
        prop_assert_eq!(Said::parse(&reply), Said::Envelope(last));
    }

    #[test]
    fn prose_alone_is_a_plain_answer(text in prose()) {
        prop_assert_eq!(Said::parse(&text), Said::Plain(text.trim().to_owned()));
    }

    #[test]
    fn a_call_with_no_verb_is_malformed_among_prose(
        before in prose(),
        after in prose(),
        say in "[A-Za-z0-9 .]{0,20}",
    ) {
        let reply = format!("{before}\n{}\n{after}", json!({"say": say, "calls": [{"args": {}}]}));
        prop_assert!(matches!(Said::parse(&reply), Said::Malformed(_)));
    }
}
