//! The editor as it stood before the host's rules moved into the step: the old machine
//! (`viewtree::editing`) and the old host (`web/src/typst/editor.ts`), transcribed and frozen.
//! The law in `tests.rs` holds the new step to it. Do not change it to match the new code.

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
                    Some(offer) if !offer.items.is_empty() => Offering::Open { offer, chosen: 0 },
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
