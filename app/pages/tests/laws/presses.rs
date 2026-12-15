//! The law "every press answers" (`viewtree::silent_presses`) over the model each page's generated
//! run ends in: a control a person can press changes what is drawn or asks for an effect.

use viewtree::Program;

/// The presses that still answer nothing: the pages, the controls' labels and why they are left.
/// A control is named by page and label because its place moves with the world. A press leaves
/// this list when its page is mended, and a press not named here fails the law.
const KNOWN: &[(&[&str], &[&str], &str)] = &[
    (
        &["Conversation", "Secretary"],
        &["Ask, or say what to do"],
        "Escape stops and ↑ edits whether or not the page has a round to stop or a question to edit; the composer needs to be told which",
    ),
    (
        &["Conversations", "Secretary", "Settings", "Todo"],
        &[
            "Search",
            "BCDF-GHJK",
            "Why, or what next",
            "what it is blocked on — empty clears it",
            "why this cycle",
        ],
        "Enter and Escape in `form::field` say the words again; what they should do in a line is a design of its own",
    ),
    (
        &["Todo"],
        &[
            "fulfillment just after a pass",
            "fulfillment the cycle settles at",
        ],
        "the law's sample words are no number, and the host sends a range only a number",
    ),
    (
        &["Todo"],
        &[""],
        "the detail and body editors' input handler on a `div`, which draws what it was handed only in an edit that has begun",
    ),
    (
        &["Todos"],
        &["Retry"],
        "asks again only the reading of a fold the page holds; one whose fold failed has none to ask, so it needs a held reading that can be asked again",
    ),
];

/// The page's name as the table spells it: the last type in `P`'s path.
fn named<P>() -> &'static str {
    let path = std::any::type_name::<P>();
    path.rsplit("::")
        .next()
        .unwrap_or(path)
        .trim_end_matches('>')
}

/// Fails with each press of `model`, the page's model after `msgs`, that answers nothing and is
/// not in `KNOWN`.
pub(crate) fn every_press_answers<P>(model: &P::Model, msgs: &[P::Msg])
where
    P: Program<Model: Clone, Msg: std::fmt::Debug>,
{
    let page = named::<P>();
    let silent: Vec<String> = viewtree::silent_presses::<P>([(page, model.clone())])
        .into_iter()
        .filter(|s| {
            !KNOWN.iter().any(|(pages, labels, _)| {
                pages.contains(&page) && labels.contains(&s.label.as_str())
            })
        })
        .map(|s| s.to_string())
        .collect();
    assert!(
        silent.is_empty(),
        "a press answers nothing: {}\nin the world made by {msgs:?}",
        silent.join("; ")
    );
}
