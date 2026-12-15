//! A todo spelled in the tab by `suzatary_api::authored`, over the replica's nodes. The tab holds
//! no compiler, so markup passes typst's parser here and the chain's door compiles it.

use prodrome_data::event::Hash;
use prodrome_data::instant::datetime_of;
use prodrome_wasm_exports::wire::{parse_instant, parse_untrusted};
use serde::Deserialize;
use suzatary_api::authored::{self, Close, Writing};
use suzatary_api::wire::{Levelled, Membership, Moved, NewTodo, UpdateTodo};
use suzatary_base::capability::{Datetime, Rejected, Typeset};
use suzatary_base::zone::Zone;
use suzatary_inbox::situations::Ending;
use wasm_bindgen::prelude::*;

use crate::{Todos, json, parsed, refused};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Setting {
    chain: String,
    zone: Zone,
}

/// Typst's parser alone.
struct Parsing;

impl Typeset for Parsing {
    fn closed(&self, _source: &str) -> Result<String, Rejected> {
        Ok(String::new())
    }
}

#[wasm_bindgen]
impl Todos {
    pub fn add(
        &self,
        new: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let new: NewTodo = parsed("the new todo", new)?;
        self.writing(setting, at, untrusted, |sides, at, writing| {
            authored::add(sides, &new, at, actor, writing, &Parsing)
        })
    }

    pub fn update(
        &self,
        update: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let update: UpdateTodo = parsed("the change", update)?;
        self.writing(setting, at, untrusted, |sides, at, writing| {
            authored::update(sides, &update, at, actor, writing, &Parsing)
        })
    }

    /// A todo completed, spelled with the levels its moves write.
    pub fn complete(
        &self,
        todo: &str,
        note: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let home = self.home()?;
        self.writing(setting, at, untrusted, |sides, at, writing| {
            let close = Close {
                todo,
                how: Ending::Completed,
                note,
                home,
            };
            authored::end(sides, &close, at, actor, writing, &Parsing)
        })
    }

    /// A todo cancelled, spelled with the levels a missed deadline leaves.
    pub fn cancel(
        &self,
        todo: &str,
        note: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let home = self.home()?;
        self.writing(setting, at, untrusted, |sides, at, writing| {
            let close = Close {
                todo,
                how: Ending::Cancelled,
                note,
                home,
            };
            authored::end(sides, &close, at, actor, writing, &Parsing)
        })
    }

    /// A todo attached to a group or detached from it, spelled as a revision of the group.
    pub fn regroup(
        &self,
        membership: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let membership: Membership = parsed("the membership", membership)?;
        self.writing(setting, at, untrusted, |sides, at, writing| {
            authored::regroup(sides, &membership, at, actor, writing)
        })
    }

    /// A situation's level, spelled with its reason.
    pub fn level(
        &self,
        levelled: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let levelled: Levelled = parsed("the level", levelled)?;
        self.writing(setting, at, untrusted, |sides, at, writing| {
            authored::level(sides, &levelled, at, actor, writing, &Parsing)
        })
    }

    /// A todo's moves, spelled as one revision of its effects.
    pub fn moves(
        &self,
        moved: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let moved: Moved = parsed("the moves", moved)?;
        self.writing(setting, at, untrusted, |sides, at, writing| {
            authored::moves(sides, &moved, at, actor, writing)
        })
    }

    /// The prodrome the tab's chain is written to.
    fn home(&self) -> Result<Option<Hash>, JsError> {
        let (read, _) = self.0.read().map_err(refused)?;
        Ok(suzatary_signatures::chain_set::home(read.dag).unwrap_or(None))
    }

    fn writing(
        &self,
        setting: &str,
        at: &str,
        untrusted: &str,
        write: impl FnOnce(
            &suzatary_record::record::Sides,
            Datetime,
            Writing<'_>,
        ) -> Result<authored::Written, suzatary_base::refusal::Refusal>,
    ) -> Result<String, JsError> {
        let setting: Setting = parsed("the setting", setting)?;
        let at = parse_instant("at", at).map_err(refused)?;
        let at = datetime_of(at).map_err(|e| refused(format!("at: {e}")))?;
        let untrusted = parse_untrusted(untrusted).map_err(refused)?;
        let (_, sides) = self.0.read().map_err(refused)?;
        let written = write(
            sides,
            at,
            Writing {
                chain: &setting.chain,
                untrusted: &untrusted,
                zone: setting.zone,
            },
        )
        .map_err(|e| refused(e.to_string()))?;
        json(&written.spelled())
    }
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::canonical_envelope;
    use prodrome_data::policy::Untrusted;
    use proptest::prelude::*;
    use suzatary_api::wire::{Attachment, Gives};
    use suzatary_base::capability::Parses;
    use suzatary_record::record::{
        ChainEvent, MarkupSource, chain_vocabulary, mk_authored, stored,
    };
    use suzatary_signatures::believed::ChainSides as _;
    use suzatary_store::store::{Prodrome as _, Reads as _};
    use suzatary_stores::stores::{Healthy, InMemory};

    use super::*;

    const AT: &str = "2026-12-01T12:00:00";
    const ZONES: [&str; 3] = ["UTC", "Europe/London", "Pacific/Chatham"];

    /// A chain of three todos, as the box's store holds it and as the tab's replica of it reads.
    fn home_of(store: &InMemory<ChainEvent, Healthy>) -> Option<prodrome_data::event::Hash> {
        suzatary_signatures::chain_set::home(store.graph().expect("the chain reads").dag())
            .unwrap_or(None)
    }

    fn a_chain() -> (InMemory<ChainEvent, Healthy>, Todos) {
        let store = InMemory::<ChainEvent, Healthy>::at(chain_vocabulary());
        let day = datetime_of(parse_instant("at", "2026-11-01T12:00:00").expect("an instant"))
            .expect("a day");
        for body in ["Pay the rent", "Pay the rent again", "Water the ferns"] {
            let todo = authoring_slug(body);
            let record = mk_authored(
                &todo,
                day,
                "ada",
                "todo",
                day,
                MarkupSource::escaped(body),
                prodrome_term::fpl::mk_flat(0.7).expect("a term"),
                vec!["Because.".to_owned()],
                "",
                MarkupSource::empty(),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("a record");
            store.append(stored(record)).expect("appended");
        }
        let tab = tab_of(&store);
        (store, tab)
    }

    /// The tab's replica of what the box's store holds.
    fn tab_of(store: &InMemory<ChainEvent, Healthy>) -> Todos {
        let objects: Vec<serde_json::Value> = store
            .objects()
            .expect("read")
            .iter()
            .map(|(name, envelope)| {
                serde_json::json!({ "hash": name.to_hex(), "text": canonical_envelope(envelope) })
            })
            .collect();
        Todos::new(&serde_json::Value::Array(objects).to_string()).expect("reads")
    }

    /// [`a_chain`] with two situations and three todos that move them: a gain and a cost, a move that
    /// may not hold under a deadline to come, and a deadline long past.
    fn a_plan() -> (InMemory<ChainEvent, Healthy>, Todos) {
        use prodrome_data::level::{Level, Likelihood};
        use prodrome_data::moves::{Bound, Move, mk_outcome};
        use prodrome_todo::event::{Effects, mk_effects_revised};
        let (store, _) = a_chain();
        let day = datetime_of(parse_instant("at", "2026-11-01T12:00:00").expect("an instant"))
            .expect("a day");
        let id = |name: &str| prodrome_data::event::TodoId::new(name).expect("an id");
        let level = |value| Level::new(value).expect("a level");
        let done = |bound, likelihood| Move { bound, likelihood };
        let least = |value| Bound::AtLeast {
            level: level(value),
        };
        let most = |value| Bound::AtMost {
            level: level(value),
        };
        for (name, flat) in [("calm", 0.4), ("tidy", 0.9)] {
            let record = mk_authored(
                name,
                day,
                "ada",
                "situation",
                day,
                MarkupSource::escaped(name),
                prodrome_term::fpl::mk_flat(flat).expect("a term"),
                vec!["Because.".to_owned()],
                "",
                MarkupSource::empty(),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("a record");
            store.append(stored(record)).expect("appended");
        }
        let past = datetime_of(parse_instant("at", "2026-11-15T12:00:00").expect("an instant"))
            .expect("a day");
        let ahead = datetime_of(parse_instant("at", "2027-01-01T12:00:00").expect("an instant"))
            .expect("a day");
        let effects = [
            (
                "paytherent",
                Effects::Open {
                    moves: [
                        (id("calm"), done(least(0.8), Likelihood::CERTAIN)),
                        (id("tidy"), done(most(0.3), Likelihood::CERTAIN)),
                    ]
                    .into(),
                },
            ),
            (
                "paytherentagain",
                Effects::Due {
                    deadline: ahead,
                    moves: [(
                        id("calm"),
                        mk_outcome(
                            done(least(0.6), Likelihood::new(0.5).expect("a likelihood")),
                            level(0.1),
                        )
                        .expect("an outcome"),
                    )]
                    .into(),
                },
            ),
            (
                "watertheferns",
                Effects::Due {
                    deadline: past,
                    moves: [(
                        id("calm"),
                        mk_outcome(done(least(0.9), Likelihood::CERTAIN), level(0.1))
                            .expect("an outcome"),
                    )]
                    .into(),
                },
            ),
        ];
        for (todo, effects) in effects {
            let event = mk_effects_revised::<suzatary_record::record::Record>(
                todo, day, "ada", effects, "moves",
            )
            .expect("effects");
            store.append(stored(event)).expect("appended");
        }
        let tab = tab_of(&store);
        (store, tab)
    }

    /// One todo of [`a_plan`] and how it ends.
    fn an_ending() -> impl Strategy<Value = (&'static str, Ending)> {
        (
            prop::sample::select(vec![
                "paytherent",
                "paytherentagain",
                "watertheferns",
                "calm",
                "nothing",
            ]),
            prop::sample::select(vec![Ending::Completed, Ending::Cancelled]),
        )
    }

    /// What a person sets from the phone.
    #[derive(Debug, Clone)]
    enum Touch {
        Level(Levelled),
        Moves(Moved),
    }

    /// A level or the moves of one todo of [`a_plan`], over situations it has, one it has not and one
    /// that is no situation, and over days that are none.
    fn a_touch() -> impl Strategy<Value = Touch> {
        let situation = || prop::sample::select(vec!["calm", "tidy", "paytherent", "nothing"]);
        let level = (
            situation(),
            0u8..=120,
            prop::sample::select(vec!["", "Because."]),
        )
            .prop_map(|(situation, percent, why)| {
                Touch::Level(Levelled {
                    situation: situation.to_owned(),
                    percent,
                    why: why.to_owned(),
                })
            });
        let give = (situation(), 0u8..=100, prop::option::of(0u8..=100)).prop_map(
            |(situation, done, missed)| Gives {
                situation: situation.to_owned(),
                done,
                missed,
            },
        );
        let moves = (
            prop::sample::select(vec![
                "paytherent",
                "paytherentagain",
                "watertheferns",
                "nothing",
            ]),
            prop::collection::vec(give, 0..3),
            prop::option::of(prop::sample::select(vec![
                "2027-01-01",
                "2026-11-20",
                "someday",
            ])),
        )
            .prop_map(|(todo, gives, due)| {
                Touch::Moves(Moved {
                    todo: todo.to_owned(),
                    gives,
                    due: due.map(str::to_owned),
                })
            });
        prop_oneof![level, moves]
    }

    fn authoring_slug(body: &str) -> String {
        suzatary_todo::authoring::slug(body).expect("a slug")
    }

    fn fields() -> impl Strategy<Value = serde_json::Value> {
        (
            prop::sample::select(vec![
                "Pay the rent",
                "Call *Ada*",
                "Water the ferns",
                "- one\n- two",
            ]),
            0u32..=100,
            prop::sample::select(vec![
                "",
                "Because.",
                "A longer reason, which says why this is the number it is.",
            ]),
            prop::option::of(prop::sample::select(vec![
                "paytherent",
                "freshid",
                "another-id",
            ])),
            prop::option::of(prop::sample::select(vec!["paytherent", "watertheferns"])),
        )
            .prop_map(|(body, percent, rationale, id, parent)| {
                let mut new = serde_json::json!({
                    "body": body, "category": "", "rationale": rationale,
                    "priority": {"how": "recur", "days": 30, "from_percent": percent, "to_percent": 10},
                });
                if let Some(id) = id {
                    new["id"] = id.into();
                }
                if let Some(parent) = parent {
                    new["parent"] = parent.into();
                }
                new
            })
    }

    proptest! {
        /// A run of completions and cancellations is spelled in the tab as the box spells it, the levels
        /// each writes included, each step over the chain the one before it left. A step the box refuses is
        /// skipped.
        #[test]
        fn a_completion_spelled_in_the_tab_is_the_one_the_box_spells(
            steps in prop::collection::vec(an_ending(), 1..8),
            zone in prop::sample::select(ZONES.to_vec()),
        ) {
            let (store, mut tab) = a_plan();
            let setting = serde_json::json!({ "chain": "life", "zone": zone });
            let untrusted = Untrusted::of([prodrome_data::event::Actor::new("triage").expect("an actor")]);
            let at = datetime_of(parse_instant("at", AT).expect("an instant")).expect("a day");
            for (todo, how) in steps {
                let sides = store.sides().expect("the chain reads");
                let written = authored::end(
                    &sides,
                    &Close { todo, how, note: "done", home: home_of(&store) },
                    at,
                    "ada",
                    Writing {
                        chain: "life",
                        untrusted: &untrusted,
                        zone: Zone::named(zone).expect("a zone"),
                    },
                    &Parses,
                );
                let Ok(written) = written else { continue };
                let spell = match how {
                    Ending::Completed => Todos::complete,
                    Ending::Cancelled => Todos::cancel,
                };
                let tab_spelled = spell(&tab, todo, "done", &setting.to_string(), AT, "ada", r#"["triage"]"#);
                prop_assert_eq!(
                    serde_json::from_str::<serde_json::Value>(&tab_spelled.expect("the tab spells what the box does")).expect("JSON"),
                    serde_json::to_value(written.spelled()).expect("printed")
                );
                for event in written.into_events() {
                    store.append(stored(event)).expect("appended");
                }
                tab = tab_of(&store);
            }
        }

        /// Ending a todo whose deadline has passed never raises a level: after any run of endings, the
        /// levels the plan holds are no higher than before the missed todo ends, whichever way it ends.
        #[test]
        fn ending_a_missed_todo_never_raises_a_level(
            before in prop::collection::vec(an_ending(), 0..6),
            how in prop::sample::select(vec![Ending::Completed, Ending::Cancelled]),
        ) {
            let (store, _) = a_plan();
            let untrusted = Untrusted::of([prodrome_data::event::Actor::new("triage").expect("an actor")]);
            let at = datetime_of(parse_instant("at", AT).expect("an instant")).expect("a day");
            let writing = || Writing { chain: "life", untrusted: &untrusted, zone: Zone::UTC };
            let end = |todo, how| {
                let sides = store.sides().expect("the chain reads");
                let written = authored::end(&sides, &Close { todo, how, note: "", home: home_of(&store) }, at, "ada", writing(), &Parses);
                if let Ok(written) = written {
                    for event in written.into_events() {
                        store.append(stored(event)).expect("appended");
                    }
                }
            };
            let levels = || -> Vec<f64> {
                let sides = store.sides().expect("the chain reads");
                ["calm", "tidy"].map(|name| {
                    let record = suzatary_todo::todos::current(&sides.0, at, name).expect("a situation");
                    match record.payload.spec.out() {
                        prodrome_term::term::TermF::Kernel(prodrome_term::term::KernelF::Flat { value }) => *value,
                        _ => f64::NAN,
                    }
                }).to_vec()
            };
            for (todo, how) in before {
                end(todo, how);
            }
            let held = levels();
            end("watertheferns", how);
            for (after, held) in levels().into_iter().zip(held) {
                prop_assert!(after <= held, "{after} rose from {held}");
            }
        }

        /// A run of level sets and move edits is spelled in the tab as the box spells it, each step
        /// over the chain the one before it left. A step the box refuses is skipped.
        #[test]
        fn a_level_or_a_move_spelled_in_the_tab_is_the_one_the_box_spells(
            steps in prop::collection::vec(a_touch(), 1..6),
            zone in prop::sample::select(ZONES.to_vec()),
        ) {
            let (store, mut tab) = a_plan();
            let setting = serde_json::json!({ "chain": "life", "zone": zone }).to_string();
            let untrusted = Untrusted::of([prodrome_data::event::Actor::new("triage").expect("an actor")]);
            let at = datetime_of(parse_instant("at", AT).expect("an instant")).expect("a day");
            let writing = || Writing {
                chain: "life",
                untrusted: &untrusted,
                zone: Zone::named(zone).expect("a zone"),
            };
            for step in steps {
                let sides = store.sides().expect("the chain reads");
                let boxed = match &step {
                    Touch::Level(set) => authored::level(&sides, set, at, "ada", writing(), &Parses),
                    Touch::Moves(moved) => authored::moves(&sides, moved, at, "ada", writing()),
                };
                // A refusal is the box's own words; the tab cannot make a `JsError` off the wasm target.
                let Ok(written) = boxed else { continue };
                let tabbed = match &step {
                    Touch::Level(set) => tab.level(&serde_json::to_string(set).expect("printed"), &setting, AT, "ada", r#"["triage"]"#),
                    Touch::Moves(moved) => tab.moves(&serde_json::to_string(moved).expect("printed"), &setting, AT, "ada", r#"["triage"]"#),
                };
                prop_assert_eq!(
                    serde_json::from_str::<serde_json::Value>(&tabbed.expect("the tab spells what the box does")).expect("JSON"),
                    serde_json::to_value(written.spelled()).expect("printed")
                );
                for event in written.into_events() {
                    store.append(stored(event)).expect("appended");
                }
                tab = tab_of(&store);
            }
        }

        /// A todo spelled in the tab is the todo the box spells from the same fields: the same
        /// events, whichever id, parent and zone, since both run `authored::add` over one chain.
        #[test]
        fn a_todo_spelled_in_the_tab_is_the_todo_the_box_spells(
            new in fields(),
            zone in prop::sample::select(ZONES.to_vec()),
        ) {
            let (store, tab) = a_chain();
            let setting = serde_json::json!({
                "chain": "life", "zone": zone,
            });
            let untrusted = Untrusted::of([prodrome_data::event::Actor::new("triage").expect("an actor")]);
            let request: NewTodo = serde_json::from_value(new.clone()).expect("a new todo");
            let at = datetime_of(parse_instant("at", AT).expect("an instant")).expect("a day");
            let sides = store.sides().expect("the chain reads");
            let box_spelled = authored::add(
                &sides,
                &request,
                at,
                "ada",
                Writing {
                    chain: "life",
                    untrusted: &untrusted,
                    zone: Zone::named(zone).expect("a zone"),
                },
                &Parses,
            );
            prop_assume!(box_spelled.is_ok());
            let box_spelled = box_spelled.expect("assumed").spelled();
            let tab_spelled = tab.add(&new.to_string(), &setting.to_string(), AT, "ada", r#"["triage"]"#);
            prop_assert_eq!(
                serde_json::from_str::<serde_json::Value>(&tab_spelled.expect("the tab spells what the box does")).expect("JSON"),
                serde_json::to_value(box_spelled).expect("printed")
            );
        }

        /// A run of attaches and detaches is spelled in the tab as the box spells it, each step
        /// over the chain the one before it left. A step the box refuses is skipped.
        #[test]
        fn a_membership_spelled_in_the_tab_is_the_one_the_box_spells(
            steps in prop::collection::vec(
                (
                    prop::sample::select(vec!["paytherent", "watertheferns", "freshid"]),
                    prop::sample::select(vec!["paytherent", "paytherentagain", "watertheferns"]),
                    prop::sample::select(vec![Attachment::Attach, Attachment::Detach]),
                ),
                1..6,
            ),
            zone in prop::sample::select(ZONES.to_vec()),
        ) {
            let (store, mut tab) = a_chain();
            let setting = serde_json::json!({
                "chain": "life", "zone": zone,
            });
            let untrusted = Untrusted::of([prodrome_data::event::Actor::new("triage").expect("an actor")]);
            let at = datetime_of(parse_instant("at", AT).expect("an instant")).expect("a day");
            for (group, member, how) in steps {
                let membership = Membership { group: group.to_owned(), member: member.to_owned(), how };
                let sides = store.sides().expect("the chain reads");
                let box_spelled = authored::regroup(
                    &sides,
                    &membership,
                    at,
                    "ada",
                    Writing {
                        chain: "life",
                        untrusted: &untrusted,
                            zone: Zone::named(zone).expect("a zone"),
                    },
                );
                // A refusal is the box's own words; the tab cannot make a `JsError` off the wasm target.
                let Ok(written) = box_spelled else { continue };
                let membership_json = serde_json::to_string(&membership).expect("printed");
                let tab_spelled = tab.regroup(&membership_json, &setting.to_string(), AT, "ada", r#"["triage"]"#);
                prop_assert_eq!(
                    serde_json::from_str::<serde_json::Value>(&tab_spelled.expect("the tab spells what the box does")).expect("JSON"),
                    serde_json::to_value(written.spelled()).expect("printed")
                );
                store.append(stored(written.event)).expect("appended");
                tab = tab_of(&store);
            }
        }
    }
}
