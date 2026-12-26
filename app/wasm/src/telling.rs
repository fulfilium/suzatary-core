//! What a tab says of the writes the box has not taken, and what a hand-over does when a post gets
//! no receipt. A refusal for good is said once per move that made it, and once per device where the
//! device keeps a told set; a wait is said once per tab and once per such device; an answer for
//! later is said once per tab and failure.

use std::collections::BTreeSet;

use suzatary_base::spelling::with_article;
use suzatary_store::receipt::Unreceipted;
use ts_rs::TS;
use wasm_bindgen::prelude::*;

use suzatary_lines::secretary::held_replica::LET_GO;

use crate::told::Told;
use crate::{json, parsed};

/// One `written.of` engine's telling across the stores it hands over: the in-tab half of what was
/// said; the device's half is the told set the host keeps.
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct Telling {
    /// The waits said in this tab.
    waits: BTreeSet<Told>,
    /// The failures for later said in this tab, by their words.
    later: BTreeSet<String>,
}

/// A write the box refused or has not taken yet, as its store reports it.
#[derive(Debug)]
struct Untaken {
    name: String,
    reason: String,
    /// The write's print, which names it in the device's told set; none for a store whose writes
    /// the device does not keep.
    print: Option<String>,
    voice: Voice,
}

#[derive(Debug)]
enum Voice {
    /// Said, with what the person wrote in it, never empty.
    Says(Option<String>),
    /// A signature, refused or waiting with what it signs: that write says it. A refused act
    /// too: the page draws it as a row.
    Silent,
}

#[derive(Debug, Clone, Copy)]
enum Memory<'a> {
    /// The device's told set.
    Device(&'a BTreeSet<Told>),
    Tab,
}

/// What the host says, in order, and then adds to the device's told set.
#[derive(Debug, Default, serde::Serialize, TS)]
pub(crate) struct ToTell {
    said: Vec<String>,
    #[ts(as = "Vec<String>")]
    seen: Vec<Told>,
}

#[derive(Debug, serde::Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum PostFailed {
    /// Says `said` and posts nothing more: its writes go with the next sync.
    Stop { said: Vec<String> },
    /// Refuses the post's writes for good, in the failure's words, and posts the next piece.
    Refuse,
}

/// An entry of a store's `refusals()` or `waiting()`.
#[derive(serde::Deserialize)]
struct Spelled {
    hash: String,
    reason: String,
    literal: Option<String>,
    words: Option<String>,
    /// A refused Stop, Regenerate or Erase, which the page draws as a row.
    #[serde(default)]
    act: bool,
    signature: bool,
}

fn untaken(text: &str, what: &str) -> Result<Vec<Untaken>, JsError> {
    let spelled: Vec<Spelled> = parsed(what, text)?;
    Ok(spelled
        .into_iter()
        .map(|s| {
            // A write the person or the device let go says nothing: the refusal is the let-go itself.
            let silent = s.signature || s.act || s.reason == LET_GO;
            Untaken {
                name: s.hash,
                reason: s.reason,
                print: s.literal,
                voice: if silent {
                    Voice::Silent
                } else {
                    Voice::Says(s.words.filter(|w| !w.is_empty()))
                },
            }
        })
        .collect())
}

fn told_set(text: &str) -> Result<BTreeSet<Told>, JsError> {
    parsed("told", text)
}

#[wasm_bindgen]
impl Telling {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Telling {
        Telling::default()
    }

    /// `{type: "Stop", said}` or `{type: "Refuse"}`: what a post of a `noun` that got the HTTP
    /// `status` (`undefined`: no HTTP answer at all) and failed with `why` leads to.
    pub fn failed(
        &mut self,
        noun: &str,
        status: Option<u16>,
        why: &str,
    ) -> Result<String, JsError> {
        json(&self.fail(noun, Unreceipted::of(status), why))
    }

    /// `{said, seen}` after a move: each refusal it made and each wait not said yet. `before` and
    /// `refusals` are the store's `refusals()` either side of it, `waiting` its `waiting()` after,
    /// and `told` the device's told set (`[<key>]`), or `undefined` where the device keeps none.
    pub fn settled(
        &mut self,
        noun: &str,
        before: &str,
        refusals: &str,
        waiting: &str,
        told: Option<String>,
    ) -> Result<String, JsError> {
        let set = told.map(|t| told_set(&t)).transpose()?;
        let memory = set.as_ref().map_or(Memory::Tab, Memory::Device);
        let before: BTreeSet<String> = untaken(before, "refusals")?
            .into_iter()
            .map(|u| u.name)
            .collect();
        let refused = untaken(refusals, "refusals")?;
        let made = refused.iter().filter(|u| !before.contains(&u.name));
        json(&self.tell(noun, made, &untaken(waiting, "waiting")?, memory))
    }

    /// `{said, seen}` after a load: each refusal and each wait the device has not said yet, `told`
    /// its told set (`[<key>]`).
    pub fn loaded(
        &mut self,
        noun: &str,
        refusals: &str,
        waiting: &str,
        told: &str,
    ) -> Result<String, JsError> {
        let told = told_set(told)?;
        let refused = untaken(refusals, "refusals")?;
        let untold = refused.iter().filter(|u| {
            u.print
                .as_ref()
                .is_some_and(|p| !told.contains(&Told::Refused(p.clone())))
        });
        json(&self.tell(
            noun,
            untold,
            &untaken(waiting, "waiting")?,
            Memory::Device(&told),
        ))
    }
}

impl Telling {
    fn fail(&mut self, noun: &str, answer: Unreceipted, why: &str) -> PostFailed {
        let said = match answer {
            Unreceipted::Outdated => vec![format!(
                "The box runs a newer build: reload, and this {noun} goes with the next sync."
            )],
            Unreceipted::Later if self.later.insert(why.to_owned()) => vec![format!(
                "The box did not take a post of this tab's writes yet: {why}"
            )],
            Unreceipted::Unanswered | Unreceipted::Later => vec![],
            Unreceipted::Refused => return PostFailed::Refuse,
        };
        PostFailed::Stop { said }
    }

    fn tell<'u>(
        &mut self,
        noun: &str,
        refused: impl Iterator<Item = &'u Untaken>,
        waiting: &[Untaken],
        memory: Memory<'_>,
    ) -> ToTell {
        let mut told = ToTell::default();
        for u in refused {
            told.say(
                &u.voice,
                format!("The box refused {}: {}", with_article(noun), u.reason),
            );
            if let (Memory::Device(_), Some(print)) = (memory, &u.print) {
                told.seen.push(Told::Refused(print.clone()));
            }
        }
        for u in waiting {
            let key = Told::Waits(u.print.as_ref().unwrap_or(&u.name).clone());
            let on_device = match memory {
                Memory::Device(set) => set.contains(&key),
                Memory::Tab => false,
            };
            if on_device || self.waits.contains(&key) {
                continue;
            }
            told.say(
                &u.voice,
                format!(
                    "The box has not taken {} yet: {}. It goes again with the next sync",
                    with_article(noun),
                    u.reason
                ),
            );
            if let (Memory::Device(_), Some(_)) = (memory, &u.print) {
                told.seen.push(key.clone());
            }
            self.waits.insert(key);
        }
        told
    }
}

impl ToTell {
    fn say(&mut self, voice: &Voice, sentence: String) {
        match voice {
            Voice::Says(None) => self.said.push(sentence),
            Voice::Says(Some(words)) => self
                .said
                .push(format!("{sentence}. What you wrote: “{words}”")),
            Voice::Silent => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys the device's `own/seen` row already holds read the same: a refusal by its print, a
    /// wait by its print and `\0waits`.
    #[test]
    fn the_told_keys_keep_their_bytes() {
        let line = |name: &str, print: &str| Untaken {
            name: name.to_owned(),
            reason: "a rule".to_owned(),
            print: Some(print.to_owned()),
            voice: Voice::Says(None),
        };
        let refused = [line("a", "Change(a)")];
        let told = Telling::default().tell(
            "line",
            refused.iter(),
            &[line("b", "Change(b)")],
            Memory::Device(&BTreeSet::new()),
        );
        assert_eq!(
            serde_json::to_string(&told.seen).ok().as_deref(),
            Some(r#"["Change(a)","Change(b)\u0000waits"]"#)
        );
    }
}
