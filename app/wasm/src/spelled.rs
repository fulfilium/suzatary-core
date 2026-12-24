//! A todo spelled in the tab by `suzatary_api::authored`, over the replica's nodes. The tab holds
//! no compiler, so markup passes typst's parser here and the chain's door compiles it.

use prodrome_data::instant::datetime_of;
use prodrome_wasm_exports::wire::{parse_instant, parse_untrusted};
use serde::Deserialize;
use suzatary_api::authored::{self, Close, Ending, Writing};
use suzatary_api::wire::{Edited, Levelled, NewTodo, UpdateTodo};
use suzatary_base::capability::{Datetime, Rejected, Typeset};
use suzatary_base::zone::Zone;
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

    /// A todo completed.
    pub fn complete(
        &self,
        todo: &str,
        note: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let how = Ending::Completed;
        self.writing(setting, at, untrusted, |sides, at, _| {
            authored::end(sides, &Close { todo, how, note }, at, actor)
        })
    }

    /// A todo cancelled.
    pub fn cancel(
        &self,
        todo: &str,
        note: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let how = Ending::Cancelled;
        self.writing(setting, at, untrusted, |sides, at, _| {
            authored::end(sides, &Close { todo, how, note }, at, actor)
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
            authored::level(sides, &levelled, at, actor, writing)
        })
    }

    /// One Save of the Edit sheet, spelled as an event for each part that changes.
    pub fn edit(
        &self,
        edited: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let edited: Edited = parsed("the edit", edited)?;
        self.writing(setting, at, untrusted, |sides, at, writing| {
            authored::edit(sides, &edited, at, actor, writing, &Parsing)
        })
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
        .map_err(|e| refused(e.message()))?;
        json(&written.spelled())
    }
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::canonical_envelope;
    use prodrome_data::policy::Untrusted;
    use proptest::prelude::*;
    use suzatary_api::wire::{Attachment, Gives, Grouped, Timing};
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
        Todos::from_keeper(&serde_json::Value::Array(objects).to_string()).expect("reads")
    }

    /// [`a_chain`] with two situations and three todos linked to them: one with no deadline, one with
    /// a deadline to come, and one with a deadline long past.
    fn a_plan() -> (InMemory<ChainEvent, Healthy>, Todos) {
        use prodrome_data::level::{Level, Likelihood, Share};
        use prodrome_data::moves::{Bound, Move, mk_outcome};
        use prodrome_todo::event::{Effects, mk_effects_revised};
        let (store, _) = a_chain();
        let day = datetime_of(parse_instant("at", "2026-11-01T12:00:00").expect("an instant"))
            .expect("a day");
        let id = |name: &str| prodrome_data::event::TodoId::new(name).expect("an id");
        let level = |value| Level::new(value).expect("a level");
        let closes = |share| Move {
            bound: Bound::Closes {
                share: Share::new(share).expect("a share"),
            },
            likelihood: Likelihood::CERTAIN,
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
                    moves: [(id("calm"), closes(0.8)), (id("tidy"), closes(0.3))].into(),
                },
            ),
            (
                "paytherentagain",
                Effects::Due {
                    deadline: ahead,
                    moves: [(
                        id("calm"),
                        mk_outcome(closes(0.6), level(0.1)).expect("an outcome"),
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
                        mk_outcome(closes(0.9), level(0.1)).expect("an outcome"),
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
        Edit(Box<Edited>),
    }

    /// A level, or one Save over a todo of [`a_plan`]: situations it has, one it has not, one that is
    /// no situation, and groups that are none.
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
        let give = prop_oneof![
            (situation(), 0u8..=120, prop::option::of(0u8..=120)).prop_map(
                |(goal, done, missed)| Gives::Set {
                    goal: goal.to_owned(),
                    done,
                    missed,
                }
            ),
            situation().prop_map(|goal| Gives::Drop {
                goal: goal.to_owned()
            }),
        ];
        let due = |day: &str| {
            serde_json::from_value(serde_json::json!({ "when": "due", "day": day })).expect("a day")
        };
        let timing = prop::sample::select(vec![
            due("2026-12-30"),
            due("2026-11-20"),
            Timing::Every { days: 30 },
            Timing::Every { days: 0 },
            Timing::Never,
        ]);
        let text = |of: [&'static str; 2]| prop::option::of(prop::sample::select(of.to_vec()));
        let grouped = (
            prop::sample::select(vec!["paytherentagain", "watertheferns", "freshid"]),
            prop::sample::select(vec![Attachment::Attach, Attachment::Detach]),
        )
            .prop_map(|(group, how)| Grouped {
                group: group.to_owned(),
                how,
            });
        let edit = (
            prop::sample::select(vec![
                "paytherent",
                "paytherentagain",
                "watertheferns",
                "nothing",
            ]),
            (
                text(["Pay the rent.", ""]),
                text(["By *transfer*.", ""]),
                text(["a reply", ""]),
            ),
            prop::option::of(timing),
            prop::collection::vec(give, 0..3),
            prop::collection::vec(grouped, 0..2),
        )
            .prop_map(
                |(todo, (body, detail, waiting_on), timing, goals, groups)| {
                    Touch::Edit(Box::new(Edited {
                        todo: todo.to_owned(),
                        body: body.map(str::to_owned),
                        detail: detail.map(str::to_owned),
                        waiting_on: waiting_on.map(str::to_owned),
                        timing,
                        goals,
                        groups,
                    }))
                },
            );
        prop_oneof![1 => level, 4 => edit]
    }

    /// Whether the tab reads the todo as one that comes back.
    fn repeats(tab: &Todos, todo: &str) -> bool {
        let read = tab.fold(None, "[]").expect("the tab folds");
        let read: serde_json::Value = serde_json::from_str(&read).expect("JSON");
        read["specs"][todo].to_string().contains(r#""recur""#)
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
        /// A run of completions and cancellations is spelled in the tab as the box spells it, each step
        /// over the chain the one before it left. A step the box refuses is skipped.
        #[test]
        fn a_completion_spelled_in_the_tab_is_the_one_the_box_spells(
            steps in prop::collection::vec(an_ending(), 1..8),
            zone in prop::sample::select(ZONES.to_vec()),
        ) {
            let (store, mut tab) = a_plan();
            let setting = serde_json::json!({ "chain": "life", "zone": zone });
            let at = datetime_of(parse_instant("at", AT).expect("an instant")).expect("a day");
            for (todo, how) in steps {
                let sides = store.sides().expect("the chain reads");
                let written = authored::end(
                    &sides,
                    &Close { todo, how, note: "done" },
                    at,
                    "ada",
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

        /// A run of level sets and Saves is spelled in the tab as the box spells it, each step
        /// over the chain the one before it left. A step the box refuses is skipped. A todo repeats
        /// after a Save exactly when that Save said so.
        #[test]
        fn a_level_or_an_edit_spelled_in_the_tab_is_the_one_the_box_spells(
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
                    Touch::Level(set) => authored::level(&sides, set, at, "ada", writing()),
                    Touch::Edit(edited) => authored::edit(&sides, edited, at, "ada", writing(), &Parses),
                };
                // A refusal is the box's own words; the tab cannot make a `JsError` off the wasm target.
                let Ok(written) = boxed else { continue };
                let tabbed = match &step {
                    Touch::Level(set) => tab.level(&serde_json::to_string(set).expect("printed"), &setting, AT, "ada", r#"["triage"]"#),
                    Touch::Edit(edited) => tab.edit(&serde_json::to_string(edited).expect("printed"), &setting, AT, "ada", r#"["triage"]"#),
                };
                prop_assert_eq!(
                    serde_json::from_str::<serde_json::Value>(&tabbed.expect("the tab spells what the box does")).expect("JSON"),
                    serde_json::to_value(written.spelled()).expect("printed")
                );
                for event in written.into_events() {
                    store.append(stored(event)).expect("appended");
                }
                tab = tab_of(&store);
                if let Touch::Edit(edited) = &step && let Some(timing) = &edited.timing {
                    let every = matches!(timing, Timing::Every { .. });
                    prop_assert_eq!(repeats(&tab, &edited.todo), every, "{:?}", timing);
                }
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
    }
}
