use crate::common::*;
use prosopon::UNREAD;
use suzatary_pages::bar::Bar;
use suzatary_pages::keyed::Offering;
use suzatary_pages::shared::Sharing;
use viewtree::host::{Host, Hosted};

fn deliver<P: Hosted>(host: &mut Host<P>, input: &Value) -> Vec<u8> {
    match delivered(input) {
        Delivered::Whole(v) => host
            .input(&v.to_string())
            .expect("an input it takes")
            .expect("an ask the page still holds"),
        Delivered::Reply(r, text) => host
            .reply(&r.to_string(), text)
            .expect("a reply it takes")
            .expect("an ask the page still holds"),
    }
}

/// Drives `P` through its rehearsal as the rehearsal worker does, and answers each step whose
/// patches say a reading did not read.
fn unread<P: Hosted>() -> Vec<String> {
    let Some(text) = P::rehearsal() else {
        return vec!["no rehearsal".to_owned()];
    };
    let rehearsal: Value = serde_json::from_str(text).expect("a rehearsal is JSON");
    let (mut host, first) = Host::<P>::start(&rehearsal["flags"].to_string()).expect("its flags");
    let mut steps = vec![first];
    for input in rehearsal["inputs"].as_array().expect("its inputs") {
        steps.push(deliver(&mut host, input));
    }
    steps
        .iter()
        .enumerate()
        .filter(|(_, patches)| String::from_utf8_lossy(patches).contains(UNREAD))
        .map(|(n, _)| format!("step {n}"))
        .collect()
}

/// Each page's rehearsal (`app/pages/tests/rehearsal/`) is flags and inputs its page takes and
/// readings it reads, so the worker that runs it reaches the code a real reading runs, and a wire
/// change that would refuse one fails here. The page replayed is the one that ships, wrapper and all: the
/// files name asks by handle, and the wrapper's own watch takes one.
#[test]
fn every_rehearsal_is_read_as_its_page_would() {
    assert_eq!(
        unread::<Offering<secretary::Secretary>>(),
        Vec::<String>::new(),
        "the stream's"
    );
    assert_eq!(
        unread::<Offering<todos::Todos>>(),
        Vec::<String>::new(),
        "the todo list's"
    );
    assert_eq!(
        unread::<Offering<Sharing<conversation::Conversation>>>(),
        Vec::<String>::new(),
        "a conversation's"
    );
    assert_eq!(
        unread::<Offering<Sharing<inbox::Inbox>>>(),
        Vec::<String>::new(),
        "the Inbox's"
    );
    assert_eq!(
        unread::<strip::Strip>(),
        Vec::<String>::new(),
        "the strip's"
    );
    assert_eq!(unread::<Bar>(), Vec::<String>::new(), "the bar's");
    assert_eq!(
        unread::<Offering<Sharing<settings::Settings>>>(),
        Vec::<String>::new(),
        "Settings'"
    );
}

/// The host reads an input and a reply by hand-written readers, which the derive cannot write for
/// a generic type; no rehearsal holds every arm of them. A reader that refused an arm that the
/// painter prints would stop the page's input, silently.
#[test]
fn every_arm_of_an_input_and_a_reply_is_read() {
    use prosopon::Reply;
    use suzatary_pages::runtime::{Input, Wire};
    type Replied = Reply<viewtree::Handle, viewtree::Handle>;
    use viewtree::kit::Reading;
    use viewtree::{Answer, Handle};

    let refused = json!({"type": "Refused", "status": 404, "words": "no"});
    let context = json!({"type": "Context", "gate": "views", "reach": {"type": "Waits"},
        "offsets": [], "keys": "Physical", "clock": -3, "actor": null});
    let inputs = [
        context,
        json!({"type": "Held", "ask": 1, "whose": "Outside", "behind": {"why": null, "since": 5}, "at": null, "reading": {"type": "Loading"}}),
        json!({"type": "Held", "ask": 1, "whose": "Outside", "behind": null, "at": null, "reading": {"type": "Error", "e": "no"}}),
        json!({"type": "Held", "ask": 1, "whose": "Outside", "behind": null, "at": null, "reading": {"type": "Val", "v": refused}}),
        json!({"type": "Answered", "ask": 2, "answer": refused}),
        json!({"type": "Heard", "ask": 3, "whose": "Outside", "id": "", "frame": "{}", "at": null}),
        json!({"type": "Opened", "ask": 3}),
        json!({"type": "Lost", "ask": 3}),
    ];
    let read: Vec<Wire> = inputs
        .iter()
        .map(|i| prodrome_json::from_str(&i.to_string()).unwrap_or_else(|e| panic!("{i}: {e}")))
        .collect();
    assert!(matches!(read[0], Input::Context(_)));
    assert!(matches!(
        &read[3],
        Input::Held {
            whose: viewtree::Whose::Outside,
            at: None,
            ask: Handle(1),
            reading: Reading::Val {
                v: Answer::Refused { status: 404, .. }
            },
            behind: None
        }
    ));
    assert!(matches!(read[7], Input::Lost { ask: Handle(3) }));

    for (reply, held) in [
        (
            json!({"type": "Held", "ask": 1, "whose": "Outside", "behind": null, "at": null}),
            true,
        ),
        (json!({"type": "Answered", "ask": 2}), false),
    ] {
        let read: Replied =
            prodrome_json::from_str(&reply.to_string()).unwrap_or_else(|e| panic!("{reply}: {e}"));
        assert_eq!(matches!(read, Reply::Held { .. }), held);
    }
    for bad in [
        json!({"type": "Held", "ask": 1}),
        json!({"type": "Nothing"}),
    ] {
        assert!(prodrome_json::from_str::<Replied>(&bad.to_string()).is_err());
    }
}
