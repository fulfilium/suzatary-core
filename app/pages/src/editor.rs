use serde::{Deserialize, Serialize};
use ts_rs::TS;
use viewtree::machine::Stepper;

/// A field of Typst source as its editor holds it: the text, what the worker said of that very
/// text, the completions on offer and the compile in flight. The host (`web/src/typst/editor.ts`)
/// hands in what the textarea and the worker say and performs the effects a step returns. An
/// answer about another text changes nothing. Offsets are UTF-16 units.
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
}

impl Stepper for Editing {
    type Event = Event;
    type Step = Step;
    type Reading = Reading;

    fn step(&mut self, event: Event) -> Step {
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

    fn reading(&self) -> Reading {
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

#[cfg(test)]
mod frozen {
    //! The editor as it stood before the host's rules moved into the step: the old machine
    //! (`viewtree::editing`) and the old host (`web/src/typst/editor.ts`), transcribed and frozen.
    //! The law in `tests` holds the new step to it. Do not change it to match the new code.

    use super::{Ask, asks};
    use super::{Checked, Diagnostic, Effect, Item, Key, Menu, Offer, Reading, Span, line, runs};

    #[derive(Debug, Clone)]
    enum Event {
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

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Offering {
        Closed,
        Open { offer: Offer, chosen: usize },
    }

    #[derive(Debug, Clone)]
    struct Said<T> {
        source: String,
        said: T,
    }

    struct Machine {
        source: String,
        shade: Option<Said<Vec<Span>>>,
        check: Option<Said<Checked>>,
        shown: Option<String>,
        offer: Offering,
        hover: String,
    }

    #[derive(Debug, Clone)]
    struct OldReading {
        source: String,
        drawn: Reading,
        preview: Option<String>,
        caret: Option<u32>,
    }

    #[derive(Default)]
    struct Moved {
        preview: bool,
        caret: Option<u32>,
    }

    impl Machine {
        fn step(&mut self, event: Event) -> Option<OldReading> {
            let moved = self.apply(event)?;
            Some(self.reading(&moved))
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
                        Some(offer) if !offer.items.is_empty() => {
                            Offering::Open { offer, chosen: 0 }
                        }
                        Some(_) | None => Offering::Closed,
                    };
                    Some(moved)
                }
                Event::Hovered { source, text } if same(&source) => {
                    self.hover = text;
                    Some(moved)
                }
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

        fn reading(&self, moved: &Moved) -> OldReading {
            let checked = self
                .check
                .as_ref()
                .filter(|c| c.source == self.source)
                .map(|c| &c.said);
            let (problems, dropped): (&[Diagnostic], &[Diagnostic]) = match checked {
                Some(Checked::Failed { diagnostics }) => (diagnostics.as_slice(), &[]),
                Some(Checked::Html { warnings, .. }) => (&[], warnings.as_slice()),
                None => (&[], &[]),
            };
            let spans = self
                .shade
                .as_ref()
                .filter(|s| s.source == self.source)
                .map_or(&[][..], |s| s.said.as_slice());
            OldReading {
                source: self.source.clone(),
                drawn: Reading {
                    runs: runs(&self.source, spans, problems),
                    problems: problems.iter().map(|d| line(&self.source, d)).collect(),
                    dropped: dropped.iter().map(|d| line(&self.source, d)).collect(),
                    menu: match &self.offer {
                        Offering::Closed => None,
                        Offering::Open { offer, chosen } => Some(Menu {
                            items: offer.items.iter().take(12).cloned().collect::<Vec<Item>>(),
                            chosen: *chosen,
                        }),
                    },
                    hover: self.hover.clone(),
                    stale: !matches!(checked, Some(Checked::Html { .. })),
                },
                preview: if moved.preview {
                    self.shown.clone()
                } else {
                    None
                },
                caret: moved.caret,
            }
        }
    }

    /// The old host: its flags, the last reading it drew, and what it asked, in the new effects' words.
    pub(super) struct Old {
        machine: Machine,
        r: OldReading,
        inflight: bool,
        queued: bool,
        frame: bool,
        out: Vec<Effect>,
    }

    impl Old {
        pub(super) fn new() -> Old {
            let machine = Machine {
                source: String::new(),
                shade: None,
                check: None,
                shown: None,
                offer: Offering::Closed,
                hover: String::new(),
            };
            let r = machine.reading(&Moved::default());
            Old {
                machine,
                r,
                inflight: false,
                queued: false,
                frame: false,
                out: Vec::new(),
            }
        }

        pub(super) fn screen(&self) -> &Reading {
            &self.r.drawn
        }

        /// What the host asked since the last call.
        pub(super) fn said(&mut self) -> Vec<Effect> {
            std::mem::take(&mut self.out)
        }

        fn dispatch(&mut self, e: Event) {
            if let Some(r) = self.machine.step(e) {
                self.r = r;
                if let Some(html) = &self.r.preview {
                    self.out.push(Effect::Preview { html: html.clone() });
                }
            }
        }

        fn compile(&mut self) {
            if self.inflight {
                self.queued = true;
                return;
            }
            self.inflight = true;
            self.out.push(Effect::Ask {
                ask: Ask::Compile {
                    source: self.r.source.clone(),
                },
            });
        }

        fn typed(&mut self, value: &str) {
            self.dispatch(Event::Typed {
                source: value.to_owned(),
            });
            if !self.frame {
                self.frame = true;
                self.out.push(Effect::Frame);
            }
        }

        fn offer(&mut self, explicit: bool, caret: u32) {
            self.out.push(Effect::Ask {
                ask: Ask::Complete {
                    source: self.r.source.clone(),
                    cursor: caret,
                    explicit,
                },
            });
        }

        fn describe(&mut self, caret: u32) {
            self.out.push(Effect::Ask {
                ask: Ask::Hover {
                    source: self.r.source.clone(),
                    cursor: caret,
                },
            });
        }

        fn accept(&mut self, item: u32, caret: u32) {
            self.dispatch(Event::Accepted { caret, item });
            let Some(at) = self.r.caret else { return };
            let value = self.r.source.clone();
            self.out.push(Effect::Place {
                source: value.clone(),
                caret: at,
            });
            self.typed(&value);
        }

        pub(super) fn paint(&mut self, v: &str) {
            if self.r.source == v {
                return;
            }
            self.dispatch(Event::Typed {
                source: v.to_owned(),
            });
            self.compile();
        }

        pub(super) fn input(&mut self, value: &str, caret: u32) {
            self.typed(value);
            let before: Vec<u16> = value.encode_utf16().take(caret as usize).collect();
            if asks(&String::from_utf16_lossy(&before)) {
                self.offer(false, caret);
            } else {
                self.dispatch(Event::Closed);
            }
        }

        /// Whether the key was taken (its default prevented).
        pub(super) fn keydown(&mut self, key: Key, caret: u32) -> bool {
            if key == Key::Complete {
                self.offer(true, caret);
                return true;
            }
            let Some(menu) = &self.r.drawn.menu else {
                return false;
            };
            match key {
                Key::Down | Key::Up => self.dispatch(Event::Chose {
                    by: if key == Key::Down { 1 } else { -1 },
                }),
                Key::Enter | Key::Tab => {
                    let chosen = u32::try_from(menu.chosen).expect("a short menu");
                    self.accept(chosen, caret);
                }
                Key::Escape | Key::Complete => self.dispatch(Event::Closed),
            }
            true
        }

        pub(super) fn pick(&mut self, item: u32, caret: u32) {
            self.accept(item, caret);
        }

        pub(super) fn click(&mut self, caret: u32) {
            self.dispatch(Event::Closed);
            self.describe(caret);
        }

        pub(super) fn arrowed(&mut self, caret: u32) {
            if self.r.drawn.menu.is_none() {
                self.describe(caret);
            }
        }

        pub(super) fn blur(&mut self) {
            self.dispatch(Event::Closed);
        }

        pub(super) fn framed(&mut self) {
            self.frame = false;
            self.compile();
        }

        pub(super) fn compiled(&mut self, source: &str, spans: Vec<Span>, checked: Checked) {
            self.dispatch(Event::Shaded {
                source: source.to_owned(),
                spans,
            });
            self.dispatch(Event::Checked {
                source: source.to_owned(),
                checked,
            });
            self.inflight = false;
            if self.queued {
                self.queued = false;
                self.compile();
            }
        }

        pub(super) fn offered(&mut self, source: &str, offer: Option<Offer>) {
            self.dispatch(Event::Offered {
                source: source.to_owned(),
                offer,
            });
        }

        pub(super) fn hovered(&mut self, source: &str, text: String) {
            self.dispatch(Event::Hovered {
                source: source.to_owned(),
                text,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    //! The editor over runs of keystrokes and of the worker's answers, which come in any order and
    //! after the text has moved on.

    use proptest::prelude::*;
    use viewtree::machine::Stepper;

    use super::frozen::Old;
    use super::{
        Answer, Ask, Checked, Diagnostic, Editing, Effect, Event, Item, Key, Offer, Reading, Span,
        runs,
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
}
