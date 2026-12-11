//! The laws of `components::laws`, run over `Choice`, `Toggle` and their placed forms.

use components::laws::{draw_is_idempotent, events_are_taken, required_is_lit_once, thumb_size};
use components::{
    Became, Choice, Chosen, Component, Out, PlacedChoice, PlacedToggle, Press, Switch, Toggle,
};
use proptest::prelude::*;

/// Distinct words, so that no two options are one value.
fn words() -> impl Strategy<Value = Vec<String>> {
    proptest::collection::btree_set("[a-z]{1,6}", 1..6).prop_map(|s| s.into_iter().collect())
}

fn switch() -> impl Strategy<Value = Switch> {
    prop_oneof![Just(Switch::Off), Just(Switch::On)]
}

/// A choice over `words`, and which of them is chosen: none, when it is optional and `at` is past the end.
fn choice(words: &[String], at: usize, required: bool) -> (Choice<String>, Option<String>) {
    let chosen = words
        .get(at % (words.len() + usize::from(!required)))
        .cloned();
    let state = match (&chosen, required) {
        (Some(c), true) => Chosen::Required(c.clone()),
        (c, _) => Chosen::Optional(c.clone()),
    };
    let options = words.iter().map(|w| (w.clone(), w.as_str().into()));
    (Choice::new("which", state, options), chosen)
}

proptest! {
    #[test]
    fn a_choice_obeys_the_laws(words in words(), at in 0usize..8, required in any::<bool>()) {
        let (c, chosen) = choice(&words, at, required);
        draw_is_idempotent::<Choice<String>>(&(), &c);
        thumb_size(&Choice::view(&(), &c));
        let taken = events_are_taken::<Choice<String>>(&(), &c);
        // A handler for each option but the chosen one of a required choice, and each says what it chose.
        let handlers = words.len() - usize::from(required);
        prop_assert_eq!(taken.len(), handlers);
        for outs in &taken {
            prop_assert_eq!(outs.len(), 1);
        }
        if required {
            required_is_lit_once(&c, chosen.as_ref().expect("a required choice has a value"));
        } else if let Some(ch) = chosen {
            // Picking the lit one of an optional choice clears it.
            prop_assert_eq!(
                Choice::step(&mut (), &c, components::Pick(ch)),
                vec![Out::Cleared]
            );
        }
    }

    #[test]
    fn a_toggle_obeys_the_laws(state in switch()) {
        let t = Toggle::new("Waiting", state);
        draw_is_idempotent::<Toggle>(&(), &t);
        thumb_size(&Toggle::view(&(), &t));
        let taken = events_are_taken::<Toggle>(&(), &t);
        prop_assert_eq!(taken, vec![vec![Became(state.flip())]]);
        prop_assert_eq!(Toggle::step(&mut (), &t, Press), vec![Became(state.flip())]);
    }

    #[test]
    fn the_placed_forms_take_the_thumb_size(words in words(), at in 0usize..6, state in switch()) {
        let chosen = Chosen::Required(words[at % words.len()].clone());
        let options = words.iter().map(|w| (w.clone(), w.as_str().into(), format!("#/{w}")));
        let choice = PlacedChoice::new("which", chosen, options);
        thumb_size(&choice.view::<()>());
        thumb_size(&PlacedToggle::new("Waiting", state, "#/elsewhere").view::<()>());
    }
}
