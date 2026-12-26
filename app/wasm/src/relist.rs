//! A conversations list asked for, from its first read to its answer. A read that names title
//! lines the device lacks is answered by fetching them and reading again, until a read names the
//! lines the last fetch asked for (they did not come) or a fetch fails. One value for each ask:
//! two lists asked at once do not share a step.

use serde::Serialize;
use ts_rs::TS;
use wasm_bindgen::prelude::*;

use crate::{json, parsed, refused};

#[derive(Debug, PartialEq, Eq)]
enum State {
    /// The next read is the first, or follows a fetch of `asked`.
    Reading {
        asked: Vec<String>,
    },
    Fetching {
        asked: Vec<String>,
    },
    /// The last fetch failed: the next read is the answer, whatever it lacks.
    Failed,
}

/// What the worker does next.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Relisting {
    /// Fetch these title lines, then say how it ended.
    Fetch { need: Vec<String> },
    /// Answer with the list just read.
    Answer,
}

/// An event that came while the other one was awaited.
#[derive(Debug, PartialEq, Eq)]
enum Misordered {
    ReadWhileFetching,
    FetchEndedUnasked,
}

impl State {
    /// The list was read, lacking the title lines `need`.
    fn listed(self, need: Vec<String>) -> Result<(State, Relisting), Misordered> {
        match self {
            State::Reading { asked } if !need.is_empty() && need != asked => Ok((
                State::Fetching {
                    asked: need.clone(),
                },
                Relisting::Fetch { need },
            )),
            State::Reading { .. } | State::Failed => Ok((State::Failed, Relisting::Answer)),
            State::Fetching { .. } => Err(Misordered::ReadWhileFetching),
        }
    }

    /// The fetch ended, `came` when every line came; the list is read again.
    fn fetched(self, came: bool) -> Result<State, Misordered> {
        match self {
            State::Fetching { asked } if came => Ok(State::Reading { asked }),
            State::Fetching { .. } => Ok(State::Failed),
            State::Reading { .. } | State::Failed => Err(Misordered::FetchEndedUnasked),
        }
    }
}

impl Misordered {
    fn said(&self) -> JsError {
        refused(match self {
            Misordered::ReadWhileFetching => "a list was read while its fetch was out",
            Misordered::FetchEndedUnasked => "a fetch ended that was not asked",
        })
    }
}

#[wasm_bindgen]
pub struct Relist(Option<State>);

#[wasm_bindgen]
impl Relist {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Relist {
        Relist(Some(State::Reading { asked: Vec::new() }))
    }

    /// The list was read; `need` (`[hash]`) is the title lines it lacks.
    pub fn listed(&mut self, need: &str) -> Result<String, JsError> {
        let need = parsed("need", need)?;
        let (state, effect) = self.state()?.listed(need).map_err(|m| m.said())?;
        self.0 = Some(state);
        json(&effect)
    }

    /// The fetch ended, `came` when every line came; the list is read again.
    pub fn fetched(&mut self, came: bool) -> Result<(), JsError> {
        self.0 = Some(self.state()?.fetched(came).map_err(|m| m.said())?);
        Ok(())
    }
}

impl Relist {
    fn state(&mut self) -> Result<State, JsError> {
        self.0
            .take()
            .ok_or_else(|| refused("a list that failed is asked no more"))
    }
}

impl Default for Relist {
    fn default() -> Self {
        Relist::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// `reads[i]` is what the (i+1)th read of the list lacked and `came[i]` how the ith fetch
    /// ended. Answers the fetches asked and the read that was answered.
    fn run(reads: &[Vec<String>], came: &[bool]) -> (Vec<Vec<String>>, usize) {
        let mut state = State::Reading { asked: Vec::new() };
        let mut fetched = Vec::new();
        for (at, need) in reads.iter().enumerate() {
            let (next, effect) = state.listed(need.clone()).expect("ordered");
            match effect {
                Relisting::Answer => return (fetched, at),
                Relisting::Fetch { need } => {
                    state = next.fetched(came[fetched.len()]).expect("ordered");
                    fetched.push(need);
                }
            }
        }
        unreachable!("a list is answered by its last read")
    }

    /// Reads long enough that each fetch has a read after it.
    fn script() -> impl Strategy<Value = (Vec<Vec<String>>, Vec<bool>)> {
        let hash = prop::sample::select(vec!["a", "b", "c"]).prop_map(str::to_owned);
        (
            prop::collection::vec(prop::collection::vec(hash, 0..3), 1..9),
            prop::collection::vec(any::<bool>(), 9),
        )
            .prop_map(|(mut reads, came)| {
                reads.push(Vec::new());
                (reads, came)
            })
    }

    proptest! {
        /// A list is answered by a read that lacks nothing, lacks what was just fetched, or
        /// follows a failed fetch, and by no earlier read: no read asks for ever.
        #[test]
        fn a_list_is_answered_by_the_first_read_a_fetch_cannot_better((reads, came) in script()) {
            let (fetched, answered) = run(&reads, &came);
            prop_assert_eq!(&fetched[..], &reads[..answered]);
            let ends = |at: usize| {
                reads[at].is_empty() || at > 0 && (!came[at - 1] || reads[at] == reads[at - 1])
            };
            prop_assert_eq!((0..reads.len()).find(|at| ends(*at)), Some(answered));
        }
    }
}
