//! The law "every press answers" (`viewtree::silent_presses`) over the model each page's generated
//! run ends in: a control a person can press changes what is drawn or asks for an effect.

use viewtree::Program;

/// The presses that still answer nothing: the pages, the controls' labels and why they are left.
/// A control is named by page and label because its place moves with the world. A press leaves
/// this list when its page is mended, and a press not named here fails the law.
const KNOWN: &[(&[&str], &[&str], &str)] = &[
    (
        &["Conversations", "Secretary", "Settings", "Todo", "Todos"],
        &["Search", "Search todos", "Find a goal"],
        "a search has no act to send: Enter and Escape say the words again",
    ),
    (
        &["Todo"],
        &["Why, or what next"],
        "the row beside it holds several acts, so Enter has no one action to take",
    ),
    (
        &["Todo", "Todos"],
        &["Edit"],
        "the open sheet stands over the button that raised it, so nobody can press it",
    ),
    (
        &["Todo", "Todos"],
        &["Todo", "Details"],
        "after the first change, the host's editor (a part) draws each keystroke; the page's tree has nothing more to show",
    ),
    (
        &["Settings"],
        &["BCDF-GHJK"],
        "a blank code pairs nothing, as the disabled button beside it says",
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
