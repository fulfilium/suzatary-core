//! The editor over runs of keystrokes and of the worker's answers, which come in any order and
//! after the text has moved on.

use proptest::prelude::*;

use super::frozen::Old;
use super::{
    Answer, Ask, Checked, Diagnostic, Editing, Effect, Event, Item, Key, Offer, Reading, Span, runs,
};

/// Texts a script types and the worker answers about: a few, so answers meet the text they were
/// asked of and texts they were not. One holds a character of two UTF-16 units.
const TEXTS: [&str; 6] = ["", "a", "ab", "a\u{1f600}b", "= Title\n*x*", "#al c"];

/// What a person or the worker does, as the textarea lets it happen.
#[derive(Debug, Clone)]
enum Act {
    Open(usize),
    Type(usize, u32),
    Key(Key, u32),
    Click(u32),
    Arrow(u32),
    Blur,
    Pick(usize, u32),
    Frame,
    /// The worker answers one of the asks in flight; the flag picks a compile's or an offer's kind.
    Answer(usize, bool),
}

fn act() -> impl Strategy<Value = Act> {
    let text = || 0..TEXTS.len();
    let caret = || 0u32..8;
    let key = prop_oneof![
        Just(Key::Down),
        Just(Key::Up),
        Just(Key::Enter),
        Just(Key::Tab),
        Just(Key::Escape),
        Just(Key::Complete),
    ];
    prop_oneof![
        1 => text().prop_map(Act::Open),
        4 => (text(), caret()).prop_map(|(t, c)| Act::Type(t, c)),
        3 => (key, caret()).prop_map(|(k, c)| Act::Key(k, c)),
        1 => caret().prop_map(Act::Click),
        1 => caret().prop_map(Act::Arrow),
        1 => Just(Act::Blur),
        1 => (0usize..4, caret()).prop_map(|(i, c)| Act::Pick(i, c)),
        2 => Just(Act::Frame),
        5 => (0usize..4, any::<bool>()).prop_map(|(i, ok)| Act::Answer(i, ok)),
    ]
}

fn diagnostic(from: Option<u32>) -> Diagnostic {
    Diagnostic {
        message: "no".to_owned(),
        hints: vec!["try".to_owned()],
        from,
        to: from.map(|f| f + 1),
    }
}

fn items(names: &[&str]) -> Vec<Item> {
    names
        .iter()
        .map(|i| Item {
            label: (*i).to_owned(),
            insert: (*i).to_owned(),
            cursor: 1,
            detail: None,
        })
        .collect()
}

/// The worker's answer to `ask`.
fn answer(ask: &Ask, ok: bool) -> Answer {
    match ask {
        Ask::Compile { source } => Answer::Compiled {
            source: source.clone(),
            spans: vec![Span {
                from: 0,
                to: 1,
                tag: "strong".to_owned(),
            }],
            checked: if ok {
                Checked::Html {
                    html: format!("<p>{source}</p>"),
                    warnings: vec![diagnostic(None)],
                }
            } else {
                Checked::Failed {
                    diagnostics: vec![diagnostic(Some(1))],
                }
            },
        },
        Ask::Complete { source, .. } => Answer::Offered {
            source: source.clone(),
            offer: ok.then(|| Offer {
                from: 1,
                items: items(&["x", "yz", "align"]),
            }),
        },
        Ask::Hover { source, cursor } => Answer::Hovered {
            source: source.clone(),
            text: format!("at {cursor}"),
        },
    }
}

/// The textarea, the frame and the worker's queue the two editors share.
struct World {
    value: String,
    frame: bool,
    asked: Vec<Ask>,
}

impl World {
    fn caret(&self, c: u32) -> u32 {
        c.min(u32::try_from(self.value.encode_utf16().count()).expect("a short text"))
    }

    fn take(&mut self, effects: &[Effect]) {
        for e in effects {
            match e {
                Effect::Frame => self.frame = true,
                Effect::Ask { ask } => self.asked.push(ask.clone()),
                Effect::Place { source, .. } => self.value.clone_from(source),
                Effect::Preview { .. } => {}
            }
        }
    }
}

/// Plays `act` on both editors; `None` where the textarea would not let it happen.
fn play(act: &Act, world: &mut World, old: &mut Old) -> Option<(Event, bool)> {
    let event = match act {
        Act::Open(t) => {
            world.value = TEXTS[*t].to_owned();
            old.paint(TEXTS[*t]);
            Event::Opened {
                source: TEXTS[*t].to_owned(),
            }
        }
        Act::Type(t, c) => {
            world.value = TEXTS[*t].to_owned();
            let caret = world.caret(*c);
            old.input(TEXTS[*t], caret);
            Event::Input {
                source: TEXTS[*t].to_owned(),
                caret,
            }
        }
        Act::Key(key, c) => {
            let caret = world.caret(*c);
            let taken = old.keydown(*key, caret);
            return Some((Event::Key { key: *key, caret }, taken));
        }
        Act::Click(c) => {
            let caret = world.caret(*c);
            old.click(caret);
            Event::Clicked { caret }
        }
        Act::Arrow(c) => {
            let caret = world.caret(*c);
            old.arrowed(caret);
            Event::Arrowed { caret }
        }
        Act::Blur => {
            old.blur();
            Event::Blurred
        }
        Act::Pick(i, c) => {
            let shown = old.screen().menu.as_ref()?.items.len();
            let item = u32::try_from(i % shown).expect("a short menu");
            let caret = world.caret(*c);
            old.pick(item, caret);
            Event::Picked { item, caret }
        }
        Act::Frame => {
            if !std::mem::take(&mut world.frame) {
                return None;
            }
            old.framed();
            Event::Framed
        }
        Act::Answer(i, ok) => {
            if world.asked.is_empty() {
                return None;
            }
            let ask = world.asked.remove(i % world.asked.len());
            let a = answer(&ask, *ok);
            match a.clone() {
                Answer::Compiled {
                    source,
                    spans,
                    checked,
                } => old.compiled(&source, spans, checked),
                Answer::Offered { source, offer } => old.offered(&source, offer),
                Answer::Hovered { source, text } => old.hovered(&source, text),
            }
            Event::Answered { answer: a }
        }
    };
    Some((event, false))
}

proptest! {
    /// The runs partition the source whatever the spans and marks, which may reach past its end
    /// or into a character of two units.
    #[test]
    fn the_runs_partition_the_source(
        source in "[ab\n\u{e9}\u{1f600}]{0,6}",
        spans in proptest::collection::vec((0u32..8, 0u32..8), 0..4),
        marks in proptest::collection::vec((0u32..9, 0u32..4), 0..3),
    ) {
        let spans: Vec<Span> = spans.into_iter().map(|(from, len)| Span { from, to: from + len, tag: "t".to_owned() }).collect();
        let marks: Vec<Diagnostic> = marks.into_iter().map(|(from, len)| Diagnostic {
            message: "x".to_owned(),
            hints: Vec::new(),
            from: Some(from),
            to: Some(from + len),
        }).collect();
        let got = runs(&source, &spans, &marks);
        prop_assert_eq!(got.iter().map(|r| r.text.as_str()).collect::<String>(), source);
        prop_assert!(got.iter().all(|r| !r.text.is_empty()));
    }

    /// The step agrees with the old machine and its old host, whatever order the person and the
    /// worker act in: the same effects in the same order, the same screen, the same keys taken.
    /// The field holds what the textarea holds, so no typed text is lost.
    #[test]
    fn the_step_agrees_with_the_old_host(acts in proptest::collection::vec(act(), 0..40)) {
        let mut new = Editing::default();
        let mut old = Old::new();
        let mut world = World { value: String::new(), frame: false, asked: Vec::new() };
        let mut screen: Reading = new.reading();
        prop_assert_eq!(&screen, old.screen());
        for act in &acts {
            let Some((event, old_took)) = play(act, &mut world, &mut old) else { continue };
            let step = new.step(event.clone());
            let said = old.said();
            prop_assert_eq!(&step.effects, &said, "{:?}", event);
            if let Event::Key { .. } = event {
                prop_assert_eq!(step.reading.is_some() || !step.effects.is_empty(), old_took, "{:?}", event);
            }
            if let Some(r) = step.reading {
                screen = r;
            }
            prop_assert_eq!(&screen, old.screen(), "{:?}", event);
            world.take(&step.effects);
            prop_assert_eq!(&new.source, &world.value);
        }
    }
}

fn compiled(source: &str, checked: Checked) -> Event {
    Event::Answered {
        answer: Answer::Compiled {
            source: source.to_owned(),
            spans: Vec::new(),
            checked,
        },
    }
}

/// A failed compile keeps the last page that compiled, marked stale, and says what is wrong
/// where the text is.
#[test]
fn a_failed_compile_keeps_the_last_page_that_compiled() {
    let mut e = Editing::default();
    let opened = |s: &str| Event::Opened {
        source: s.to_owned(),
    };
    let _ = e.step(opened("*a*"));
    let ok = e.step(compiled(
        "*a*",
        Checked::Html {
            html: "<p>a</p>".to_owned(),
            warnings: Vec::new(),
        },
    ));
    assert!(!ok.reading.expect("a changed state").stale);
    assert_eq!(
        ok.effects,
        vec![Effect::Preview {
            html: "<p>a</p>".to_owned()
        }]
    );
    let _ = e.step(opened("*a* ]"));
    let broken = e.step(compiled(
        "*a* ]",
        Checked::Failed {
            diagnostics: vec![Diagnostic {
                message: "unexpected closing bracket".to_owned(),
                hints: vec!["escape it".to_owned()],
                from: Some(4),
                to: Some(5),
            }],
        },
    ));
    assert_eq!(broken.effects, Vec::new(), "the page shown stays");
    let broken = broken.reading.expect("a changed state");
    assert!(broken.stale);
    assert_eq!(
        broken.problems,
        vec!["1:5: unexpected closing bracket (hint: escape it)".to_owned()]
    );
    assert!(broken.runs.iter().any(|r| r.marked && r.text == "]"));
}

/// A completion replaces the word from where the offer starts to the caret, and puts the caret
/// where the item says; the offer closes.
#[test]
fn a_completion_replaces_the_word() {
    let mut e = Editing::default();
    let typed = e.step(Event::Input {
        source: "#ab c".to_owned(),
        caret: 3,
    });
    let asked = Ask::Complete {
        source: "#ab c".to_owned(),
        cursor: 3,
        explicit: false,
    };
    assert_eq!(
        typed.effects,
        vec![Effect::Frame, Effect::Ask { ask: asked }]
    );
    let _ = e.step(Event::Answered {
        answer: Answer::Offered {
            source: "#ab c".to_owned(),
            offer: Some(Offer {
                from: 1,
                items: vec![Item {
                    label: "abs".to_owned(),
                    insert: "abs()".to_owned(),
                    cursor: 4,
                    detail: None,
                }],
            }),
        },
    });
    let r = e.step(Event::Key {
        key: Key::Enter,
        caret: 3,
    });
    assert_eq!(
        r.effects,
        vec![Effect::Place {
            source: "#abs() c".to_owned(),
            caret: 5
        }]
    );
    assert_eq!(r.reading.expect("taken").menu, None);
}

/// A place is `line:column` counted in UTF-16 units from one, so it is where a textarea's
/// selection would be.
#[test]
fn a_problem_is_named_by_its_line_and_column() {
    let mut e = Editing::default();
    let source = "a\n\u{1f600}] c";
    let _ = e.step(Event::Opened {
        source: source.to_owned(),
    });
    let said = e.step(compiled(
        source,
        Checked::Failed {
            diagnostics: vec![diagnostic(Some(4)), diagnostic(None)],
        },
    ));
    assert_eq!(
        said.reading.expect("a changed state").problems,
        vec![
            "2:3: no (hint: try)".to_owned(),
            "no (hint: try)".to_owned()
        ]
    );
}
