//! The readings a page prices its list through, kept while their name stands, so a page that
//! prices its rows again finds each term's price already read.
//!
//! A reading is named by its chain, the version of every chain held (`set`) and its instant. The
//! session keeps the newest [`KEPT`]: the page's reading, and those it replaced while a page
//! still reads them. A price asked through a kept reading is the price a fresh reading of the
//! same name gives.

use std::collections::{HashMap, VecDeque};

use prodrome_data::instant::{Instant, datetime_of, iso};
use prodrome_fpl::fpl::{self, Env};
use prodrome_term::term::Term;
use prodrome_wasm_exports::json;
use prodrome_wasm_exports::wire::{object, parse_instant, parse_specs};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasm_bindgen::prelude::*;

use crate::{Chains, Linker, Todos, grow, parsed, printed, refused};

/// The page's reading, and those it replaced while a page still reads them.
const KEPT: usize = 4;

#[wasm_bindgen]
#[derive(Default)]
pub struct Readings(VecDeque<Kept>);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Name {
    chain: String,
    set: String,
    at: String,
}

struct Kept {
    name: Name,
    read: String,
    linker: Linker,
    env: Env,
    at: Instant,
    prices: HashMap<String, Priced>,
}

/// A term's price, `None` for `∅`, or why it does not price.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type")]
pub(crate) enum Priced {
    Value { v: Option<f64> },
    Refused { why: String },
}

/// What a page prices its rows through: a kept reading, or the box's rows, each `Ref` pricing as
/// its row's value at `at`.
#[derive(Deserialize)]
#[serde(tag = "type")]
enum Basis {
    Fold { reading: Name },
    Rows { at: String, functions: Value },
}

#[wasm_bindgen]
impl Readings {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Readings {
        Readings::default()
    }

    /// The reading of `todos`, the chain `chain` as `chains` holds it at version `set`, at `at`
    /// under `untrusted`: `{type: "Read", reading, at, specs, functions}`, kept while it is among
    /// the newest four.
    pub fn read(
        &mut self,
        todos: &Todos,
        chains: &Chains,
        chain: &str,
        set: &str,
        at: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let name = Name {
            chain: chain.to_owned(),
            set: set.to_owned(),
            at: at.to_owned(),
        };
        if let Some(kept) = self.0.iter().find(|k| k.name == name) {
            return Ok(kept.read.clone());
        }
        let f = todos.folded(Some(at.to_owned()), untrusted)?;
        let read = printed(&object(vec![
            ("type", Value::String("Read".to_owned())),
            (
                "reading",
                serde_json::to_value(&name).map_err(|e| refused(e.to_string()))?,
            ),
            ("at", Value::String(iso(f.now))),
            (
                "specs",
                Value::Object(
                    f.specs
                        .iter()
                        .map(|(todo, terms)| {
                            let terms = terms.iter().map(json::to_json).collect();
                            (todo.as_str().to_owned(), Value::Array(terms))
                        })
                        .collect(),
                ),
            ),
            ("functions", f.functions_json()),
        ]))?;
        let linker = chains.linker_of(
            f.functions,
            datetime_of(f.now).map_err(|e| refused(format!("at: {e}")))?,
        );
        if self.0.len() == KEPT {
            self.0.pop_front();
        }
        self.0.push_back(Kept {
            name,
            read: read.clone(),
            linker,
            env: f.env,
            at: f.now,
            prices: HashMap::new(),
        });
        Ok(read)
    }

    /// The list's tree of `members` grouped `by`, as `grow` grows it, each node priced through
    /// `basis`: a kept reading, which a page that reads again finds no longer kept, or the box's
    /// rows.
    pub fn tree(&mut self, basis: &str, members: &str, by: &str) -> Result<String, JsError> {
        let basis: Basis = parsed("basis", basis)?;
        let line = match basis {
            Basis::Fold { reading } => {
                let kept = self
                    .0
                    .iter_mut()
                    .find(|k| k.name == reading)
                    .ok_or_else(|| {
                        refused("that reading is no longer kept; the page reads again")
                    })?;
                grow::grow(members, by, &mut |t| kept.price(t))?
            }
            // Each `Ref` is its row's function, and nothing is bound.
            Basis::Rows { at, functions } => {
                let specs = parse_specs(&functions.to_string()).map_err(refused)?;
                let at = parse_instant("at", &at).map_err(refused)?;
                let linker = Chains::default().linker_of(
                    specs,
                    datetime_of(at).map_err(|e| refused(format!("at: {e}")))?,
                );
                grow::grow(members, by, &mut |t| fresh(&linker, &Env::new(), at, t))?
            }
        };
        crate::json(&line)
    }
}

impl Kept {
    fn price(&mut self, term: &Term) -> Priced {
        let key = json::to_json(term).to_string();
        let (linker, env, at) = (&self.linker, &self.env, self.at);
        self.prices
            .entry(key)
            .or_insert_with(|| fresh(linker, env, at, term))
            .clone()
    }
}

/// `term` priced through `linker` at `at` under `env`, read afresh: a loop reads `∅`, and a
/// term that does not link is refused in the Prodrome's sentence.
fn fresh(linker: &Linker, env: &Env, at: Instant, term: &Term) -> Priced {
    match linker.linked(term).fulfillment(at, env) {
        fpl::Standing::Term(v) => Priced::Value { v },
        fpl::Standing::OnLoop => Priced::Value { v: None },
        fpl::Standing::Unknown(nodes) => Priced::Refused {
            why: format!(
                "link: {}",
                suzatary_signatures::believed::unlinked(&nodes, &None)
            ),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use prodrome_term::term::{KernelF, TermF};
    use proptest::prelude::*;
    use serde_json::json;

    /// The six-todo chain the box's vectors are written from, and its todos.
    fn chain() -> (Todos, Vec<String>, String) {
        #[derive(Deserialize)]
        struct Link {
            hash: String,
            literal: String,
        }
        #[derive(Deserialize)]
        struct Chain {
            links: Vec<Link>,
            untrusted: Vec<String>,
        }
        let chain: Chain = serde_json::from_str(include_str!("../../api/tests/web/chain.json"))
            .expect("the vector chain reads");
        let objects: Vec<Value> = chain
            .links
            .iter()
            .map(|l| json!({"hash": l.hash, "text": l.literal}))
            .collect();
        let mut ids: Vec<String> = chain
            .links
            .iter()
            .filter_map(|l| l.literal.split("todo='").nth(1)?.split('\'').next())
            .map(str::to_owned)
            .collect();
        ids.sort();
        ids.dedup();
        let todos = Todos::from_keeper(&Value::Array(objects).to_string())
            .expect("the vector chain's objects read");
        (todos, ids, json!(chain.untrusted).to_string())
    }

    /// A term over the chain's todos and one it does not hold, joined as a group joins them.
    fn term(ids: &[String], picks: &[usize]) -> Term {
        let refs: Vec<Term> = picks
            .iter()
            .map(|k| {
                Term::new(TermF::Ref {
                    store: None,
                    entity: ids.get(*k).map_or("nosuchtodo", String::as_str).to_owned(),
                })
            })
            .collect();
        match &refs[..] {
            [one] => one.clone(),
            _ => Term::new(TermF::Kernel(KernelF::Mean {
                members: refs
                    .into_iter()
                    .map(|term| prodrome_term::term::Member { weight: 1.0, term })
                    .collect(),
                p: -4.0,
            })),
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        /// A price read through a kept reading, once and again from the memo, is the price a
        /// fresh reading of the same name gives.
        #[test]
        fn a_kept_price_is_a_fresh_price(picks in prop::collection::vec(0..8usize, 1..4), hour in 0..(24 * 40u32)) {
            let (todos, ids, untrusted) = chain();
            let chains = Chains::new();
            let at = format!("2026-09-{:02}T{:02}:00:00", 3 + hour / 24 % 25, hour % 24);
            let mut session = Readings::new();
            session.read(&todos, &chains, "life", "life:1", &at, &untrusted).expect("a reading");
            let t = term(&ids, &picks);
            let kept = session.0.back_mut().expect("the reading just kept");
            let (first, again) = (kept.price(&t), kept.price(&t));
            let f = todos.folded(Some(at), &untrusted).expect("a fold");
            let linker = chains.linker_of(f.functions, datetime_of(f.now).expect("an instant"));
            let now = fresh(&linker, &f.env, f.now, &t);
            prop_assert_eq!(&first, &now);
            prop_assert_eq!(&again, &now);
        }
    }

    #[test]
    fn the_session_keeps_the_newest_four_readings_and_folds_none_again() {
        let (todos, _, untrusted) = chain();
        let chains = Chains::new();
        let mut session = Readings::new();
        for hour in 0..6 {
            let at = format!("2026-09-04T{hour:02}:00:00");
            session
                .read(&todos, &chains, "life", "life:1", &at, &untrusted)
                .expect("a reading");
        }
        let kept: Vec<&str> = session.0.iter().map(|k| k.name.at.as_str()).collect();
        assert_eq!(
            kept,
            [
                "2026-09-04T02:00:00",
                "2026-09-04T03:00:00",
                "2026-09-04T04:00:00",
                "2026-09-04T05:00:00"
            ]
        );
        let kept = session.0.back().map(|k| k.read.clone());
        let none = Todos::from_keeper("[]").expect("no objects read");
        let again = session
            .read(
                &none,
                &chains,
                "life",
                "life:1",
                "2026-09-04T05:00:00",
                &untrusted,
            )
            .ok();
        assert_eq!(
            again, kept,
            "a name kept is read from the session, never folded again"
        );
        let (_, ids, _) = chain();
        let priced = session.0.back_mut().map(|k| k.price(&term(&ids, &[0])));
        assert!(
            matches!(priced, Some(Priced::Value { v: Some(_) })),
            "{priced:?}"
        );
    }
}
