//! A field of Typst source as its editor holds it: the text, what the worker said of that very
//! text, the completions on offer and the compile in flight. The host (`web/src/typst/editor.ts`)
//! hands in what the textarea and the worker say and performs the effects a step returns. An
//! answer about another text changes nothing. Offsets are UTF-16 units.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Editing {
    source: String,
    shade: Option<Said<Vec<Span>>>,
    check: Option<Said<Checked>>,
    /// The last page that compiled, kept while a later text does not, so the preview never empties
    /// under the cursor.
    shown: Option<String>,
    offer: Offering,
    hover: String,
    frame: Frame,
    worker: Worker,
}

/// What the textarea and the worker say.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "EditEvent")]
pub(crate) enum Event {
    /// The page's text: the field opens on it, or the page's text moved.
    Opened {
        source: String,
    },
    /// The person typed; `caret` is where the selection starts.
    Input {
        source: String,
        caret: u32,
    },
    Key {
        key: Key,
        caret: u32,
    },
    Clicked {
        caret: u32,
    },
    /// An arrow key came up.
    Arrowed {
        caret: u32,
    },
    Blurred,
    /// The person took item `item` of the menu.
    Picked {
        item: u32,
        caret: u32,
    },
    /// The frame a `Frame` effect waits for has come.
    Framed,
    Answered {
        answer: Answer,
    },
}

/// A key the editor may take; the host sends no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[ts(rename = "EditKey")]
pub(crate) enum Key {
    Down,
    Up,
    Enter,
    Tab,
    Escape,
    /// Control and space: complete here.
    Complete,
}

/// What the editor asks the host to do once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "EditEffect")]
pub(crate) enum Effect {
    /// Answered with `Framed` at the next animation frame.
    Frame,
    /// Answered with `Answered`.
    Ask { ask: Ask },
    /// The textarea holds `source` with the caret at `caret`: a completion was taken.
    Place { source: String, caret: u32 },
    /// The preview shows `html`, a page that compiled.
    Preview { html: String },
}

/// What the editor's worker is asked; each answer names the text it is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "EditAsk")]
pub(crate) enum Ask {
    /// Shade and check the text, answered with `Compiled`.
    Compile {
        source: String,
    },
    Complete {
        source: String,
        cursor: u32,
        explicit: bool,
    },
    Hover {
        source: String,
        cursor: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "EditAnswer")]
pub(crate) enum Answer {
    Compiled {
        source: String,
        spans: Vec<Span>,
        checked: Checked,
    },
    Offered {
        source: String,
        offer: Option<Offer>,
    },
    Hovered {
        source: String,
        text: String,
    },
}

/// What one step changed: the reading to draw where it moved, and the effects in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "EditStep")]
pub(crate) struct Step {
    pub(crate) reading: Option<Reading>,
    pub(crate) effects: Vec<Effect>,
}

/// What the browser draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "EditReading")]
pub(crate) struct Reading {
    pub(crate) runs: Vec<Run>,
    pub(crate) problems: Vec<String>,
    pub(crate) dropped: Vec<String>,
    pub(crate) menu: Option<Menu>,
    pub(crate) hover: String,
    /// The preview is not of this text, or this text does not compile.
    pub(crate) stale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "EditRun")]
pub(crate) struct Run {
    pub(crate) text: String,
    pub(crate) tag: Option<String>,
    pub(crate) marked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "EditMenu")]
pub(crate) struct Menu {
    pub(crate) items: Vec<Item>,
    pub(crate) chosen: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "EditSpan")]
pub(crate) struct Span {
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "EditDiagnostic")]
pub(crate) struct Diagnostic {
    pub(crate) message: String,
    pub(crate) hints: Vec<String>,
    pub(crate) from: Option<u32>,
    pub(crate) to: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "EditChecked")]
pub(crate) enum Checked {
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
pub(crate) struct Item {
    pub(crate) label: String,
    pub(crate) insert: String,
    pub(crate) cursor: u32,
    pub(crate) detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "EditOffer")]
pub(crate) struct Offer {
    pub(crate) from: u32,
    pub(crate) items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Offering {
    #[default]
    Closed,
    Open {
        offer: Offer,
        chosen: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Said<T> {
    /// The text it is about.
    source: String,
    said: T,
}

/// Keystrokes inside one frame compile once, at the frame's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Frame {
    #[default]
    Idle,
    Awaited,
}

/// At most one compile is in flight; the newest text waits behind it and older ones are dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Worker {
    #[default]
    Idle,
    Compiling,
    /// The text moved while compiling: the text held when the answer comes compiles next.
    CompilingThenAgain,
}

/// How many completions the menu lists.
const MENU: usize = 12;

/// Typing a name, or `#` before one, asks for completions; anything else closes them.
fn asks(before: &str) -> bool {
    before
        .chars()
        .last()
        .is_some_and(|c| c.is_alphabetic() || c.is_numeric() || "_.#-".contains(c))
}

/// What a step gathers: whether the reading moved, and the effects in order.
#[derive(Default)]
struct Out {
    drawn: bool,
    effects: Vec<Effect>,
}

impl Out {
    fn drew(&mut self, moved: bool) {
        self.drawn |= moved;
    }

    fn ask(&mut self, ask: Ask) {
        self.effects.push(Effect::Ask { ask });
    }
}

impl Editing {
    pub(crate) fn step(&mut self, event: Event) -> Step {
        let mut out = Out::default();
        match event {
            Event::Opened { source } => {
                if self.typed(source) {
                    out.drawn = true;
                    self.compile(&mut out);
                }
            }
            Event::Input { source, caret } => {
                out.drew(self.typed(source));
                self.await_frame(&mut out);
                if asks(&self.before(caret)) {
                    out.ask(Ask::Complete {
                        source: self.source.clone(),
                        cursor: caret,
                        explicit: false,
                    });
                } else {
                    out.drew(self.close());
                }
            }
            Event::Key { key, caret } => self.key(key, caret, &mut out),
            Event::Picked { item, caret } => self.accept(item as usize, caret, &mut out),
            Event::Clicked { caret } => {
                out.drew(self.close());
                self.describe(caret, &mut out);
            }
            Event::Arrowed { caret } => match self.offer {
                Offering::Closed => self.describe(caret, &mut out),
                Offering::Open { .. } => {}
            },
            Event::Blurred => out.drew(self.close()),
            Event::Framed => {
                self.frame = Frame::Idle;
                self.compile(&mut out);
            }
            Event::Answered { answer } => self.answered(answer, &mut out),
        }
        Step {
            reading: out.drawn.then(|| self.reading()),
            effects: out.effects,
        }
    }

    fn key(&mut self, key: Key, caret: u32, out: &mut Out) {
        match (key, &self.offer) {
            (Key::Complete, _) => out.ask(Ask::Complete {
                source: self.source.clone(),
                cursor: caret,
                explicit: true,
            }),
            (Key::Down | Key::Up | Key::Enter | Key::Tab | Key::Escape, Offering::Closed) => {}
            (Key::Down, Offering::Open { .. }) => out.drew(self.chose(1)),
            (Key::Up, Offering::Open { .. }) => out.drew(self.chose(-1)),
            (Key::Enter | Key::Tab, Offering::Open { chosen, .. }) => {
                self.accept(*chosen, caret, out);
            }
            (Key::Escape, Offering::Open { .. }) => out.drew(self.close()),
        }
    }

    fn accept(&mut self, item: usize, caret: u32, out: &mut Out) {
        let Some((source, caret)) = self.taken(caret, item) else {
            return;
        };
        self.close();
        self.typed(source.clone());
        out.drawn = true;
        out.effects.push(Effect::Place { source, caret });
        self.await_frame(out);
    }

    fn describe(&self, caret: u32, out: &mut Out) {
        out.ask(Ask::Hover {
            source: self.source.clone(),
            cursor: caret,
        });
    }

    fn await_frame(&mut self, out: &mut Out) {
        if self.frame == Frame::Idle {
            self.frame = Frame::Awaited;
            out.effects.push(Effect::Frame);
        }
    }

    fn compile(&mut self, out: &mut Out) {
        self.worker = match self.worker {
            Worker::Idle => {
                out.ask(Ask::Compile {
                    source: self.source.clone(),
                });
                Worker::Compiling
            }
            Worker::Compiling | Worker::CompilingThenAgain => Worker::CompilingThenAgain,
        };
    }

    fn answered(&mut self, answer: Answer, out: &mut Out) {
        let same = |s: &str| s == self.source;
        match answer {
            Answer::Compiled {
                source,
                spans,
                checked,
            } => {
                if same(&source) {
                    if let Checked::Html { html, .. } = &checked {
                        self.shown = Some(html.clone());
                        out.effects.push(Effect::Preview { html: html.clone() });
                    }
                    self.shade = Some(Said {
                        source: source.clone(),
                        said: spans,
                    });
                    self.check = Some(Said {
                        source,
                        said: checked,
                    });
                    out.drawn = true;
                }
                match std::mem::take(&mut self.worker) {
                    Worker::CompilingThenAgain => self.compile(out),
                    Worker::Idle | Worker::Compiling => {}
                }
            }
            Answer::Offered { source, offer } if same(&source) => {
                self.offer = match offer {
                    Some(offer) if !offer.items.is_empty() => Offering::Open { offer, chosen: 0 },
                    Some(_) | None => Offering::Closed,
                };
                out.drawn = true;
            }
            Answer::Hovered { source, text } if same(&source) => {
                self.hover = text;
                out.drawn = true;
            }
            Answer::Offered { .. } | Answer::Hovered { .. } => {}
        }
    }

    /// The text before a caret at UTF-16 offset `caret`.
    fn before(&self, caret: u32) -> String {
        let units: Vec<u16> = self.source.encode_utf16().take(caret as usize).collect();
        String::from_utf16_lossy(&units)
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
        std::mem::take(&mut self.offer) != Offering::Closed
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
    fn taken(&self, caret: u32, item: usize) -> Option<(String, u32)> {
        let Offering::Open { offer, .. } = &self.offer else {
            return None;
        };
        let item = offer.items.get(item)?;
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

    pub(crate) fn reading(&self) -> Reading {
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
        }
    }
}

/// `source` cut at the edges of `shades` and of the places `marks` name, in order, the runs
/// between the cuts partitioning it. A cut inside a character moves to the character's start.
fn runs(source: &str, shades: &[Span], marks: &[Diagnostic]) -> Vec<Run> {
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

/// One field's editor in the tab: `reading()`, the JSON of the `EditReading` it opens with, and
/// `step(event)`, JSON of an `EditEvent` in and of an `EditStep` out.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
#[derive(Default)]
pub struct Editor(Editing);

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl Editor {
    #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Editor {
        Editor::default()
    }

    #[must_use]
    pub fn reading(&self) -> String {
        serde_json::to_string(&self.0.reading()).expect("a reading is strings and numbers")
    }

    /// # Errors
    /// The event is not the JSON of an `EditEvent`.
    pub fn step(&mut self, event: &str) -> Result<String, wasm_bindgen::JsError> {
        let event = serde_json::from_str(event)
            .map_err(|e| wasm_bindgen::JsError::new(&format!("step: {e}")))?;
        Ok(serde_json::to_string(&self.0.step(event)).expect("a step is strings and numbers"))
    }
}

#[cfg(test)]
mod frozen;
#[cfg(test)]
mod tests;
