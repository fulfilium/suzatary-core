//! A push object reads back through its schema, by the reader a sink guest has.

use prodrome_data::event::{canonical, parse_event};
use prodrome_data::literal::{Table, Value, parse_literal};
use prodrome_declared::{Declaration, Declared};
use suzatary_base::capability::Datetime;
use suzatary_cards::notify::{PUSH_SCHEMA, Push};

/// What a guest builds: the one constructor and its fields, from `prodrome_data` alone.
const GUEST: Table = Table(&[(
    "Pushed",
    &["to", "at", "actor", "title", "body", "click", "tag"],
)]);

#[test]
fn a_push_object_reads_back_the_fields_it_was_printed_from() {
    let printed = Push::NoBrief.printed("https://box.example.test");
    let at = Datetime::new(2026, 12, 1, 7, 30, 0, 0).expect("a real instant");
    let bytes = printed.object("topic-ada", at);
    let text = std::str::from_utf8(&bytes).expect("text");

    let schema = Declaration::admit(PUSH_SCHEMA).expect("a lawful schema");
    let event: Declared = parse_event(&schema, text).expect("an event of the schema");
    assert_eq!(canonical(&event), text);

    let read = parse_literal(text, &GUEST).expect("the guest's reader");
    let call = read.as_call().expect("a call");
    let field = |name: &str| call.field(name).and_then(Value::as_str);
    assert_eq!(field("to"), Some("topic-ada"));
    assert_eq!(field("title"), Some(printed.title));
    assert_eq!(field("body"), Some(printed.body.as_str()));
    assert_eq!(field("click"), Some(printed.click.as_str()));
    assert_eq!(field("tag"), Some(printed.tag));
}
