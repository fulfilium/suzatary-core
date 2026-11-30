//! A field of Typst source as its editor holds it: the text, what the worker said of that very text and the
//! completions on offer. An answer about another text changes nothing; only typing and an accepted
//! completion change the text. Offsets are UTF-16 units.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "EditSpan")]
pub struct Span {
    pub from: u32,
    pub to: u32,
    pub tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "EditDiagnostic")]
pub struct Diagnostic {
    pub message: String,
    pub hints: Vec<String>,
    pub from: Option<u32>,
    pub to: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "EditChecked")]
pub enum Checked {
    Html {
        html: String,
        warnings: Vec<Diagnostic>,
    },
    Failed {
        diagnostics: Vec<Diagnostic>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "EditItem")]
pub struct Item {
    pub label: String,
    pub insert: String,
    pub cursor: u32,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "EditOffer")]
pub struct Offer {
    pub from: u32,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "EditEvent")]
pub enum Event {
    Typed {
        source: String,
    },
    Shaded {
        source: String,
        spans: Vec<Span>,
    },
    Checked {
        source: String,
        checked: Checked,
    },
    Offered {
        source: String,
        offer: Option<Offer>,
    },
    Chose {
        by: i32,
    },
    Closed,
    Hovered {
        source: String,
        text: String,
    },
    Accepted {
        caret: u32,
        item: u32,
    },
}

/// What the offer says: none, or its list with the one chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Offering {
    Closed,
    Open { offer: Offer, chosen: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Said<T> {
    /// The text it is about.
    source: String,
    said: T,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editing {
    source: String,
    shade: Option<Said<Vec<Span>>>,
    check: Option<Said<Checked>>,
    /// The last page that compiled, kept while a later text does not, so the preview never empties
    /// under the cursor.
    shown: Option<String>,
    offer: Offering,
    hover: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "EditRun")]
pub struct Run {
    pub text: String,
    pub tag: Option<String>,
    pub marked: bool,
}

/// What the browser draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "EditReading")]
pub struct Reading {
    pub source: String,
    pub runs: Vec<Run>,
    pub problems: Vec<String>,
    pub dropped: Vec<String>,
    pub menu: Option<Menu>,
    pub hover: String,
    /// The preview is not of this text, or this text does not compile.
    pub stale: bool,
    /// The page to show in the preview, when it is not the one shown.
    pub preview: Option<String>,
    /// Where the caret goes, when a completion changed the text.
    pub caret: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "EditMenu")]
pub struct Menu {
    pub items: Vec<Item>,
    pub chosen: usize,
}

/// How many completions the menu lists.
const MENU: usize = 12;

/// Typing a name, or `#` before one, asks for completions; anything else closes them.
#[must_use]
pub fn asks(before: &str) -> bool {
    before
        .chars()
        .last()
        .is_some_and(|c| c.is_alphabetic() || c.is_numeric() || "_.#-".contains(c))
}

/// What a step that changed the state asks the browser to redraw beyond the reading.
#[derive(Debug, Default)]
struct Moved {
    /// The preview shows another page.
    preview: bool,
    /// The caret goes here: a completion changed the text.
    caret: Option<u32>,
}

impl Editing {
    #[must_use]
    pub fn of(source: &str) -> Editing {
        Editing {
            source: source.to_owned(),
            shade: None,
            check: None,
            shown: None,
            offer: Offering::Closed,
            hover: String::new(),
        }
    }

    /// What the browser draws after `event`, or none when it changes nothing.
    pub fn step(&mut self, event: Event) -> Option<Reading> {
        let moved = self.apply(event)?;
        Some(self.reading(&moved))
    }

    /// What the browser draws at the start, before anything happened.
    #[must_use]
    pub fn start(&self) -> Reading {
        self.reading(&Moved::default())
    }

    fn apply(&mut self, event: Event) -> Option<Moved> {
        let same = |s: &str| s == self.source;
        let moved = Moved::default();
        match event {
            Event::Typed { source } => self.typed(source).then_some(moved),
            Event::Closed => self.close().then_some(moved),
            Event::Chose { by } => self.chose(by).then_some(moved),
            Event::Accepted { caret, item } => {
                let (source, caret) = self.taken(caret, item)?;
                self.close();
                self.typed(source);
                Some(Moved {
                    caret: Some(caret),
                    ..moved
                })
            }
            Event::Shaded { source, spans } if same(&source) => {
                self.shade = Some(Said {
                    source,
                    said: spans,
                });
                Some(moved)
            }
            Event::Checked { source, checked } if same(&source) => {
                let preview = if let Checked::Html { html, .. } = &checked {
                    self.shown = Some(html.clone());
                    true
                } else {
                    false
                };
                self.check = Some(Said {
                    source,
                    said: checked,
                });
                Some(Moved { preview, ..moved })
            }
            Event::Offered { source, offer } if same(&source) => {
                self.offer = match offer {
                    Some(offer) if !offer.items.is_empty() => Offering::Open { offer, chosen: 0 },
                    Some(_) | None => Offering::Closed,
                };
                Some(moved)
            }
            Event::Hovered { source, text } if same(&source) => {
                self.hover = text;
                Some(moved)
            }
            // An answer about a text the field no longer holds.
            Event::Shaded { .. }
            | Event::Checked { .. }
            | Event::Offered { .. }
            | Event::Hovered { .. } => None,
        }
    }

    fn typed(&mut self, source: String) -> bool {
        if source == self.source {
            return false;
        }
        self.source = source;
        self.hover.clear();
        true
    }

    fn close(&mut self) -> bool {
        std::mem::replace(&mut self.offer, Offering::Closed) != Offering::Closed
    }

    fn chose(&mut self, by: i32) -> bool {
        let Offering::Open { offer, chosen } = &mut self.offer else {
            return false;
        };
        let n = offer.items.len();
        let back = by.unsigned_abs() as usize % n;
        *chosen = if by < 0 {
            (*chosen + n - back) % n
        } else {
            (*chosen + back) % n
        };
        true
    }

    /// The text and the caret after taking item `item` of the offer with the caret at `caret`.
    fn taken(&self, caret: u32, item: u32) -> Option<(String, u32)> {
        let Offering::Open { offer, .. } = &self.offer else {
            return None;
        };
        let item = offer.items.get(item as usize)?;
        let units: Vec<u16> = self.source.encode_utf16().collect();
        let from = (offer.from as usize).min(units.len());
        let caret = (caret as usize).clamp(from, units.len());
        let mut text = units[..from].to_vec();
        text.extend(item.insert.encode_utf16());
        text.extend_from_slice(&units[caret..]);
        Some((
            String::from_utf16_lossy(&text),
            offer.from.saturating_add(item.cursor),
        ))
    }

    /// What the compiler said of the text the field holds now.
    fn checked(&self) -> Option<&Checked> {
        self.check
            .as_ref()
            .filter(|c| c.source == self.source)
            .map(|c| &c.said)
    }

    fn reading(&self, moved: &Moved) -> Reading {
        let checked = self.checked();
        let (problems, dropped) = match checked {
            Some(Checked::Failed { diagnostics }) => (diagnostics.as_slice(), &[][..]),
            Some(Checked::Html { warnings, .. }) => (&[][..], warnings.as_slice()),
            None => (&[][..], &[][..]),
        };
        let spans = self
            .shade
            .as_ref()
            .filter(|s| s.source == self.source)
            .map_or(&[][..], |s| s.said.as_slice());
        Reading {
            source: self.source.clone(),
            runs: runs(&self.source, spans, problems),
            problems: problems.iter().map(|d| line(&self.source, d)).collect(),
            dropped: dropped.iter().map(|d| line(&self.source, d)).collect(),
            menu: match &self.offer {
                Offering::Closed => None,
                Offering::Open { offer, chosen } => Some(Menu {
                    items: offer.items.iter().take(MENU).cloned().collect(),
                    chosen: *chosen,
                }),
            },
            hover: self.hover.clone(),
            stale: !matches!(checked, Some(Checked::Html { .. })),
            preview: if moved.preview {
                self.shown.clone()
            } else {
                None
            },
            caret: moved.caret,
        }
    }
}

/// `source` cut at the edges of `shades` and of the places `marks` name, in order, the runs
/// between the cuts partitioning it. A cut inside a character moves to the character's start.
#[must_use]
pub fn runs(source: &str, shades: &[Span], marks: &[Diagnostic]) -> Vec<Run> {
    let units: Vec<u16> = source.encode_utf16().collect();
    let n = units.len();
    let at = |x: u32| (x as usize).min(n);
    let marked: Vec<(usize, usize)> = marks
        .iter()
        .filter_map(|m| {
            let (from, to) = (m.from?, m.to?);
            Some((at(from), at(to.max(from.saturating_add(1)))))
        })
        .collect();
    let mut cuts: Vec<usize> = [0, n]
        .into_iter()
        .chain(shades.iter().flat_map(|s| [at(s.from), at(s.to)]))
        .chain(marked.iter().flat_map(|&(from, to)| [from, to]))
        .map(|c| {
            // The low half of a pair is no place to cut.
            if c > 0 && c < n && (0xDC00..0xE000).contains(&units[c]) {
                c - 1
            } else {
                c
            }
        })
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|w| Run {
            text: String::from_utf16_lossy(&units[w[0]..w[1]]),
            tag: shades
                .iter()
                .find(|s| at(s.from) <= w[0] && w[0] < at(s.to))
                .map(|s| s.tag.clone()),
            marked: marked.iter().any(|&(from, to)| from <= w[0] && w[0] < to),
        })
        .collect()
}

/// `line:column`, one-based, of a UTF-16 offset.
fn position(source: &str, at: u32) -> String {
    let before: Vec<u16> = source.encode_utf16().take(at as usize).collect();
    let line = before.iter().filter(|u| **u == 0x0A).count() + 1;
    let column = before.iter().rev().take_while(|u| **u != 0x0A).count() + 1;
    format!("{line}:{column}")
}

fn line(source: &str, d: &Diagnostic) -> String {
    let at = d
        .from
        .map_or_else(String::new, |f| format!("{}: ", position(source, f)));
    let mut hints = String::new();
    for h in &d.hints {
        hints.push_str(" (hint: ");
        hints.push_str(h);
        hints.push(')');
    }
    format!("{at}{}{hints}", d.message)
}

/// A wasm-bindgen class `$class` over an `Editing`: `new(source)`, `start()`, `step(event)` and the
/// static `asks(before)`, each reading or printing the JSON of the types above. Needs `wasm-bindgen`.
#[macro_export]
macro_rules! export_editing {
    ($class:ident) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        pub struct $class($crate::editing::Editing);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $class {
            #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
            pub fn new(source: &str) -> $class {
                $class($crate::editing::Editing::of(source))
            }

            pub fn start(&self) -> String {
                serde_json::to_string(&self.0.start()).expect("a reading is strings and numbers")
            }

            pub fn step(&mut self, event: &str) -> Result<Option<String>, wasm_bindgen::JsError> {
                let event = serde_json::from_str(event)
                    .map_err(|e| wasm_bindgen::JsError::new(&format!("step: {e}")))?;
                Ok(self
                    .0
                    .step(event)
                    .map(|r| serde_json::to_string(&r).expect("a reading is strings and numbers")))
            }

            pub fn asks(before: &str) -> bool {
                $crate::editing::asks(before)
            }
        }
    };
}

#[cfg(test)]
mod tests {
    //! The editor's machine over runs of keystrokes and of the worker's answers, which come in any
    //! order and after the text has moved on.

    use proptest::prelude::*;

    use super::{Checked, Diagnostic, Editing, Event, Item, Offer, Span, runs};

    /// Texts a script types and the worker answers about: a few, so answers meet the text they were
    /// asked of and texts they were not. One holds a character of two UTF-16 units.
    const TEXTS: [&str; 5] = ["", "a", "ab", "a\u{1f600}b", "= Title\n*x*"];

    #[derive(Debug, Clone)]
    enum Do {
        Type(usize),
        Shaded(usize),
        Checked(usize, bool),
        Offered(usize, bool),
        Hovered(usize),
        Chose(i32),
        Closed,
        Accepted(u32, u32),
    }

    fn script() -> impl Strategy<Value = Vec<Do>> {
        let text = || 0..TEXTS.len();
        proptest::collection::vec(
            prop_oneof![
                4 => text().prop_map(Do::Type),
                2 => text().prop_map(Do::Shaded),
                3 => (text(), any::<bool>()).prop_map(|(t, ok)| Do::Checked(t, ok)),
                2 => (text(), any::<bool>()).prop_map(|(t, some)| Do::Offered(t, some)),
                1 => text().prop_map(Do::Hovered),
                1 => (-2i32..3).prop_map(Do::Chose),
                1 => Just(Do::Closed),
                2 => (0u32..6, 0u32..3).prop_map(|(c, i)| Do::Accepted(c, i)),
            ],
            0..30,
        )
    }

    fn diagnostic(from: Option<u32>) -> Diagnostic {
        Diagnostic {
            message: "no".to_owned(),
            hints: vec!["try".to_owned()],
            from,
            to: from.map(|f| f + 1),
        }
    }

    fn event(d: &Do) -> Event {
        let source = |t: &usize| TEXTS[*t].to_owned();
        match d {
            Do::Type(t) => Event::Typed { source: source(t) },
            Do::Shaded(t) => Event::Shaded {
                source: source(t),
                spans: vec![Span {
                    from: 0,
                    to: 1,
                    tag: "strong".to_owned(),
                }],
            },
            Do::Checked(t, true) => Event::Checked {
                source: source(t),
                checked: Checked::Html {
                    html: format!("<p>{}</p>", TEXTS[*t]),
                    warnings: vec![diagnostic(None)],
                },
            },
            Do::Checked(t, false) => Event::Checked {
                source: source(t),
                checked: Checked::Failed {
                    diagnostics: vec![diagnostic(Some(1))],
                },
            },
            Do::Offered(t, some) => Event::Offered {
                source: source(t),
                offer: some.then(|| Offer {
                    from: 1,
                    items: ["x", "yz"]
                        .map(|i| Item {
                            label: i.to_owned(),
                            insert: i.to_owned(),
                            cursor: 1,
                            detail: None,
                        })
                        .to_vec(),
                }),
            },
            Do::Hovered(t) => Event::Hovered {
                source: source(t),
                text: "hover".to_owned(),
            },
            Do::Chose(by) => Event::Chose { by: *by },
            Do::Closed => Event::Closed,
            Do::Accepted(caret, item) => Event::Accepted {
                caret: *caret,
                item: *item,
            },
        }
    }

    fn span() -> impl Strategy<Value = Span> {
        (0u32..8, 0u32..8).prop_map(|(from, len)| Span {
            from,
            to: from + len,
            tag: "t".to_owned(),
        })
    }

    proptest! {
            /// The runs partition the source whatever the spans and marks, which may reach past its end
        /// or into a character of two units.
        #[test]
        fn the_runs_partition_the_source(
            source in "[ab\n\u{e9}\u{1f600}]{0,6}",
            spans in proptest::collection::vec(span(), 0..4),
            marks in proptest::collection::vec((0u32..9, 0u32..4), 0..3),
        ) {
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

        /// No text the person typed is lost, whatever order the worker's answers come in: the text
        /// is the last one typed or accepted, an answer about another text changes nothing, and a
        /// preview is replaced only by a page that compiled.
        #[test]
        fn no_typed_text_is_lost(acts in script()) {
            let mut editing = Editing::of("");
            let mut held = String::new();
            for act in &acts {
                let was = editing.start();
                let ev = event(act);
                let stale = match &ev {
                    Event::Shaded { source, .. } | Event::Checked { source, .. }
                    | Event::Offered { source, .. } | Event::Hovered { source, .. } => *source != held,
                    Event::Typed { .. } | Event::Chose { .. } | Event::Closed | Event::Accepted { .. } => false,
                };
                let said = editing.step(ev.clone());
                if stale {
                    prop_assert!(said.is_none(), "{ev:?} about a text no longer held");
                }
                if let Some(r) = &said {
                    held.clone_from(&r.source);
                    if let Some(page) = &r.preview {
                        let Event::Checked { checked: Checked::Html { html, .. }, .. } = &ev else {
                            return Err(TestCaseError::fail(format!("{ev:?} replaced the preview")));
                        };
                        prop_assert_eq!(page, html);
                    }
                }
                let now = editing.start();
                match (&ev, &said) {
                    (Event::Typed { source }, _) => prop_assert_eq!(&now.source, source),
                    (Event::Accepted { .. }, Some(r)) => prop_assert_eq!(&now.source, &r.source),
                    _ => prop_assert_eq!(&now.source, &was.source, "{:?} moved the text", ev),
                }
                prop_assert_eq!(&now.source, &held);
            }
        }
    }

    /// A failed compile keeps the last page that compiled, marked stale, and says what is wrong
    /// where the text is.
    #[test]
    fn a_failed_compile_keeps_the_last_page_that_compiled() {
        let mut e = Editing::of("");
        let typed = |s: &str| Event::Typed {
            source: s.to_owned(),
        };
        let _ = e.step(typed("*a*"));
        let ok = e
            .step(Event::Checked {
                source: "*a*".to_owned(),
                checked: Checked::Html {
                    html: "<p>a</p>".to_owned(),
                    warnings: Vec::new(),
                },
            })
            .expect("a changed state");
        assert!(!ok.stale);
        assert_eq!(ok.preview.as_deref(), Some("<p>a</p>"));
        let _ = e.step(typed("*a* ]"));
        let broken = e
            .step(Event::Checked {
                source: "*a* ]".to_owned(),
                checked: Checked::Failed {
                    diagnostics: vec![Diagnostic {
                        message: "unexpected closing bracket".to_owned(),
                        hints: vec!["escape it".to_owned()],
                        from: Some(4),
                        to: Some(5),
                    }],
                },
            })
            .expect("a changed state");
        assert!(broken.stale);
        assert_eq!(broken.preview, None, "the page shown stays");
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
        let mut e = Editing::of("");
        let _ = e.step(Event::Typed {
            source: "#ab c".to_owned(),
        });
        let _ = e.step(Event::Offered {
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
        });
        let r = e
            .step(Event::Accepted { caret: 3, item: 0 })
            .expect("taken");
        assert_eq!(
            (r.source.as_str(), r.caret, r.menu),
            ("#abs() c", Some(5), None)
        );
    }

    /// A place is `line:column` counted in UTF-16 units from one, so it is where a textarea's
    /// selection would be.
    #[test]
    fn a_problem_is_named_by_its_line_and_column() {
        let mut e = Editing::of("");
        let source = "a\n\u{1f600}] c";
        let _ = e.step(Event::Typed {
            source: source.to_owned(),
        });
        let said = e
            .step(Event::Checked {
                source: source.to_owned(),
                checked: Checked::Failed {
                    diagnostics: vec![diagnostic(Some(4)), diagnostic(None)],
                },
            })
            .expect("a changed state");
        assert_eq!(
            said.problems,
            vec![
                "2:3: no (hint: try)".to_owned(),
                "no (hint: try)".to_owned()
            ]
        );
    }
}
