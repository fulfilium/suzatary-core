//! The device section offers a new key wherever this device holds a key row, read or not, and
//! nowhere else; and the code from the box only to a key nobody trusts yet. A copy kept from before
//! the last change of form is said there once, quietly, asking nothing of the owner.

use suzatary_pages::runtime::{AppEffect, Context, Gate, Input, Reach};
use suzatary_pages::settings::{Flags, Hold, Model, Msg, Section, Settings};
use viewtree::kit::Reading;
use viewtree::{Answer, Text};
use viewtree::{Attr, Kids, Node, Program};

fn model(signing: &serde_json::Value) -> Model {
    model_with(signing, &[])
}

fn model_with(signing: &serde_json::Value, earlier: &[&str]) -> Model {
    on(signing, earlier, &serde_json::json!({ "type": "Browser" }))
}

fn held(ask: Hold, body: &serde_json::Value) -> Msg {
    Msg::Host(Box::new(Input::Held {
        ask,
        reading: Reading::Val {
            v: Answer::Done {
                body: Text::printed(body),
            },
        },
        behind: None,
    }))
}

fn device_held(signing: &serde_json::Value, earlier: &[&str], portal: &serde_json::Value) -> Msg {
    held(
        Hold::Device,
        &serde_json::json!({
            "persist": { "type": "Granted" },
            "usage": { "bytes": 0.0, "count": 0 },
            "budget": 1.0,
            "signing": signing,
            "portal": portal,
            "earlier": earlier
        }),
    )
}

fn on(signing: &serde_json::Value, earlier: &[&str], portal: &serde_json::Value) -> Model {
    let (mut model, _) = Settings::init(Flags {
        at: Section::Top,
        context: Context {
            gate: Gate::Writes,
            reach: Reach::Writes,
            offsets: Vec::new(),
            keys: suzatary_pages::runtime::Keys::Touch,
            opens: suzatary_pages::runtime::Opens::Over,
            categories: vec!["home".to_owned(), "work".to_owned()],
            clock: None,
        },
    });
    let overview = serde_json::json!({ "groups": [], "ask": "default", "offers": [] });
    Settings::update(&mut model, held(Hold::Overview, &overview));
    Settings::update(&mut model, device_held(signing, earlier, portal));
    model
}

fn words<M>(n: &Node<M>) -> String {
    match n {
        Node::Text((), t) => t.clone(),
        Node::Foreign(..) => String::new(),
        Node::Block((), b) => b.fallback.clone(),
        Node::Lazy(l) => words(&l.draw()),
        Node::Element(e) => kids(&e.kids).map(words).collect(),
    }
}

fn kids<M>(k: &Kids<M>) -> impl Iterator<Item = &Node<M>> {
    k.nodes()
}

fn offered(signing: &serde_json::Value, act: &str) -> Vec<String> {
    classed(&model(signing), act)
}

fn classed(model: &Model, act: &str) -> Vec<String> {
    fn walk<M>(n: &Node<M>, act: &str, out: &mut Vec<String>) {
        match n {
            Node::Element(e) => {
                let classed = e
                    .attrs
                    .iter()
                    .any(|(a, v)| *a == Attr::Class && v.split(' ').any(|c| c == act));
                if classed {
                    out.push(words(n));
                }
                kids(&e.kids).for_each(|k| walk(k, act, out));
            }
            Node::Lazy(l) => walk(&l.draw(), act, out),
            Node::Text(..) | Node::Foreign(..) | Node::Block(..) => {}
        }
    }
    let mut out = Vec::new();
    walk(&Settings::view(model), act, &mut out);
    out
}

#[test]
fn a_copy_from_before_the_update_is_said_once_quietly_and_none_is_said_without_one() {
    let signing = serde_json::json!({ "type": "Reads" });
    let said = classed(
        &model_with(&signing, &["topics", "topic-aliases"]),
        "settingsearlier",
    );
    assert_eq!(said.len(), 1, "one sentence for every copy");
    assert!(
        said[0]
            .starts_with("A copy of the topics and the topic aliases from before the last update")
    );
    assert!(said[0].contains("was not carried over: if one is missing, make it again"));
    assert!(
        !said[0].contains("nothing needs doing"),
        "a write in the copy is never sent"
    );
    assert!(classed(&model_with(&signing, &[]), "settingsearlier").is_empty());
}

#[test]
fn an_unreadable_key_row_is_offered_a_new_key_and_a_device_with_no_key_row_is_not() {
    let renews = |s: serde_json::Value| offered(&s, "act-renewkey");
    let key = "ab".repeat(32);
    assert_eq!(
        renews(
            serde_json::json!({ "type": "Unreadable", "e": "it is not a key this browser made" })
        ),
        ["Use a new key on this device"]
    );
    assert_eq!(
        renews(serde_json::json!({ "type": "Keyed", "key": key, "standing": "untrusted" })),
        ["Use a new key on this device"]
    );
    for s in [
        serde_json::json!({ "type": "Unheard" }),
        serde_json::json!({ "type": "Reads" }),
        serde_json::json!({ "type": "Unsupported", "e": "this browser keeps no keys" }),
    ] {
        assert_eq!(renews(s.clone()), Vec::<String>::new(), "{s}");
    }
}

#[test]
fn an_untrusted_key_is_offered_the_code_from_the_box_and_a_trusted_or_revoked_one_is_not() {
    let key = "ab".repeat(32);
    let keyed = |standing| serde_json::json!({ "type": "Keyed", "key": key, "standing": standing });
    assert_eq!(
        offered(&keyed("untrusted"), "act-pair"),
        ["Enter the code from the box"]
    );
    assert_eq!(offered(&keyed("trusted"), "act-pair"), Vec::<String>::new());
    assert_eq!(offered(&keyed("revoked"), "act-pair"), Vec::<String>::new());
}

#[test]
fn the_screenshot_switch_is_drawn_by_the_shell_and_asks_the_shell_for_the_other_setting() {
    use suzatary_pages::runtime::{Effect, Screenshots};
    let keyless = serde_json::json!({ "type": "Reads" });
    let shell = |screenshots: &str| {
        on(
            &keyless,
            &[],
            &serde_json::json!({ "type": "Shell", "screenshots": screenshots }),
        )
    };
    let browser = model(&keyless);
    assert!(classed(&browser, "settingscapture").is_empty());
    for (held, then) in [
        ("allowed", Screenshots::Blocked),
        ("blocked", Screenshots::Allowed),
    ] {
        let mut m = shell(held);
        let said = classed(&m, "settingscapture");
        assert_eq!(said.len(), 1);
        assert!(said[0].starts_with("Allow screenshots of this app on this device"));
        assert!(said[0].contains("recent apps shows this page"));
        assert_eq!(
            Settings::update(&mut m, Msg::Screenshots(then)),
            vec![Effect::Other(AppEffect::Screenshots { to: then })]
        );
    }
}

/// An ask to trust this device is drawn from the act at once and stands until the chain's reading
/// says the key is trusted, whatever the box answered; an answer that never came offers the same
/// ask again, and a refusal puts the typed code back.
#[test]
fn an_ask_to_trust_is_drawn_from_the_act_and_ends_on_the_chain() {
    use suzatary_pages::runtime::Effect;
    use suzatary_pages::settings::{Act, Ask};
    let key = "ab".repeat(32);
    let untrusted = serde_json::json!({ "type": "Keyed", "key": key, "standing": "untrusted" });
    let trusted = serde_json::json!({ "type": "Keyed", "key": key, "standing": "trusted" });
    let answered = |act: &Act, answer| {
        Msg::Host(Box::new(Input::Answered {
            ask: Ask::Run(act.clone()),
            answer,
        }))
    };
    let lost = || Answer::Refused {
        status: 0,
        words: "no answer".to_owned(),
    };
    let pair = Act::Pair {
        code: "BCDF-GHJK".to_owned(),
    };

    let mut m = model(&untrusted);
    Settings::update(&mut m, Msg::Run(pair.clone()));
    assert_eq!(classed(&m, "settingsasked"), ["Trusting this device…"]);
    assert!(classed(&m, "act-paircode").is_empty());
    Settings::update(
        &mut m,
        answered(
            &pair,
            Answer::Done {
                body: Text::printed(&serde_json::json!({})),
            },
        ),
    );
    assert_eq!(classed(&m, "settingsasked"), ["Trusting this device…"]);
    Settings::update(
        &mut m,
        device_held(&trusted, &[], &serde_json::json!({ "type": "Browser" })),
    );
    assert!(classed(&m, "settingsasked").is_empty());
    assert!(classed(&m, "act-pair").is_empty());

    let mut m = model(&untrusted);
    Settings::update(&mut m, Msg::Run(pair.clone()));
    Settings::update(&mut m, answered(&pair, lost()));
    assert_eq!(classed(&m, "act-askagain"), ["Ask again"]);
    let again = Settings::update(&mut m, Msg::Run(pair.clone()));
    assert!(matches!(&again[..], [Effect::Post { ask: Ask::Run(a), .. }] if *a == pair));
    Settings::update(
        &mut m,
        device_held(&trusted, &[], &serde_json::json!({ "type": "Browser" })),
    );
    assert!(classed(&m, "act-askagain").is_empty());

    let mut m = model(&untrusted);
    Settings::update(&mut m, Msg::Run(pair.clone()));
    let said = Settings::update(
        &mut m,
        answered(
            &pair,
            Answer::Refused {
                status: 403,
                words: "That code is wrong. 4 tries left.".to_owned(),
            },
        ),
    );
    assert_eq!(
        said,
        vec![Effect::Toast {
            words: "That code is wrong. 4 tries left.".to_owned()
        }]
    );
    assert!(classed(&m, "settingsasked").is_empty());
    assert_eq!(classed(&m, "act-paircode").len(), 1);

    let ask = Act::AskTrust { key };
    let mut m = model(&untrusted);
    Settings::update(&mut m, Msg::Run(ask));
    assert_eq!(
        classed(&m, "settingsasked"),
        ["Waiting for a trusted device to tap the card in the Inbox."]
    );
    assert!(classed(&m, "act-asktrust").is_empty());
    assert_eq!(
        classed(&m, "act-pair").len(),
        1,
        "the code stays on offer beside a card's ask"
    );
}
