//! A todo spelled in the tab by `suzatary_api::authored`, over the replica's nodes. The tab holds
//! no compiler, so markup passes typst's parser here and the chain's door compiles it.

use prodrome_data::literal::ProdromeError;
use prodrome_data::policy::Untrusted;
use prodrome_todo::event::{mk_reopened, mk_tended};
use prodrome_wasm_exports::wire::parse_untrusted;
use serde::{Deserialize, Serialize};
use suzatary_api::authored::{self, Close, Ending, Writing, Written};
use suzatary_api::wire::{Lifecycle, Revision, TodoWrite};
use suzatary_base::capability::{Datetime, Rejected, Typeset};
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::Zone;
use suzatary_record::record::Sides;
use suzatary_todo::{authoring, view};
use wasm_bindgen::prelude::*;

use crate::decision::{Chose, Decision};
use crate::lifecycle::instant;
use crate::{Todos, json, parsed, refused};

/// The chain a write goes to, and the zone its days are read in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Setting {
    pub(crate) chain: String,
    pub(crate) zone: Zone,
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
        let todo = parsed("the new todo", new)?;
        self.printed(&TodoWrite::Add { todo }, setting, at, actor, untrusted)
    }

    pub fn update(
        &self,
        update: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let update = parsed("the change", update)?;
        self.printed(&TodoWrite::Update { update }, setting, at, actor, untrusted)
    }

    pub fn complete(
        &self,
        todo: &str,
        note: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let write = TodoWrite::Lifecycle {
            todo: todo.to_owned(),
            kind: Lifecycle::Completed,
            note: note.to_owned(),
        };
        self.printed(&write, setting, at, actor, untrusted)
    }

    pub fn cancel(
        &self,
        todo: &str,
        note: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let write = TodoWrite::Lifecycle {
            todo: todo.to_owned(),
            kind: Lifecycle::Cancelled,
            note: note.to_owned(),
        };
        self.printed(&write, setting, at, actor, untrusted)
    }

    pub fn level(
        &self,
        levelled: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let level = parsed("the level", levelled)?;
        self.printed(&TodoWrite::Level { level }, setting, at, actor, untrusted)
    }

    pub fn edit(
        &self,
        edited: &str,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let edited = parsed("the edit", edited)?;
        self.printed(&TodoWrite::Edit { edited }, setting, at, actor, untrusted)
    }
}

impl Todos {
    /// `write` spelled over what this replica holds. `at` is the caller's claim, which nothing
    /// clamps.
    pub(crate) fn spells(
        &self,
        write: &TodoWrite,
        setting: &Setting,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<Written, JsError> {
        let (_, sides) = self.0.read().map_err(refused)?;
        let untrusted = parse_untrusted(untrusted).map_err(refused)?;
        written(write, setting, sides, instant(at)?, actor, &untrusted)
            .map_err(|e| refused(e.message()))
    }

    fn printed(
        &self,
        write: &TodoWrite,
        setting: &str,
        at: &str,
        actor: &str,
        untrusted: &str,
    ) -> Result<String, JsError> {
        let setting = parsed("the setting", setting)?;
        json(
            &self
                .spells(write, &setting, at, actor, untrusted)?
                .spelled(),
        )
    }
}

/// The events `write` is over `sides`, by the functions the box calls, so the tab and the box print
/// the same events.
fn written(
    write: &TodoWrite,
    setting: &Setting,
    sides: &Sides,
    at: Datetime,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<Written, Refusal> {
    let writing = Writing {
        chain: &setting.chain,
        untrusted,
        zone: setting.zone,
    };
    let (todo, event) = match write {
        TodoWrite::Add { todo } => {
            return authored::add(sides, todo, at, actor, writing, &Parsing);
        }
        TodoWrite::Update { update } => {
            return authored::update(sides, update, at, actor, writing, &Parsing);
        }
        TodoWrite::Edit { edited } => {
            return authored::edit(sides, edited, at, actor, writing, &Parsing);
        }
        TodoWrite::Level { level } => return authored::level(sides, level, at, actor, writing),
        TodoWrite::Lifecycle { todo, kind, note } => {
            let end = |how| authored::end(sides, &Close { todo, how, note }, at, actor);
            let bad = |failed: ProdromeError| Refusal::bad_request(failed.to_string());
            match kind {
                Lifecycle::Completed => return end(Ending::Completed),
                Lifecycle::Cancelled => return end(Ending::Cancelled),
                Lifecycle::Tended => (todo, mk_tended(todo, at, actor, note).map_err(bad)?),
                Lifecycle::Reopened => (todo, mk_reopened(todo, at, actor, note).map_err(bad)?),
            }
        }
        TodoWrite::Revise { todo, how } => (
            todo,
            match how {
                Revision::Confirm { note } => {
                    authoring::confirm_todo(sides, todo, at, actor, untrusted, note)?
                }
                Revision::Undo => {
                    let stream = view::stream_of(&sides.0, todo);
                    authoring::undo(&stream, todo, at, actor, untrusted)?
                }
                Revision::Redo => {
                    let stream = view::stream_of(&sides.0, todo);
                    authoring::redo(&stream, todo, at, actor, untrusted)?
                }
            },
        ),
    };
    Ok(Written {
        todo: todo.clone(),
        event,
        follows: Vec::new(),
    })
}

#[wasm_bindgen]
impl Todos {
    /// The events the write `decision` is over what this replica holds, as `Spelled`.
    pub fn spell(&self, decision: &str, untrusted: &str) -> Result<String, JsError> {
        let Decision { at, actor, chose } = parsed("a decision", decision)?;
        let Chose::Write { to, write } = chose else {
            return Err(refused("this decision writes no todo"));
        };
        json(&self.spells(&write, &to, &at, &actor, untrusted)?.spelled())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use prodrome_data::event::canonical_envelope;
    use prodrome_data::instant::datetime_of;
    use prodrome_data::policy::Untrusted;
    use prodrome_wasm_exports::wire::parse_instant;
    use proptest::prelude::*;
    use suzatary_api::wire::{Attachment, Edited, Gives, Grouped, Levelled, NewTodo, Timing};
    use suzatary_base::capability::Parses;
    use suzatary_record::record::{
        ChainEvent, MarkupSource, chain_vocabulary, mk_authored, stored,
    };
    use suzatary_signatures::believed::ChainSides as _;
    use suzatary_store::store::{Prodrome as _, Reads as _};
    use suzatary_stores::stores::{Healthy, InMemory};

    use super::*;
    use crate::decision::decide;

    const AT: &str = "2026-12-01T12:00:00";
    const ZONES: [&str; 3] = ["UTC", "Europe/London", "Pacific/Chatham"];

    /// A chain of three todos, as the box's store holds it and as the tab's replica of it reads.
    pub(crate) fn a_chain() -> (InMemory<ChainEvent, Healthy>, Todos) {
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

    /// What the tab spells of `write` from the row its journal keeps.
    fn spelled(tab: &Todos, write: &TodoWrite, zone: &str) -> serde_json::Value {
        let chosen = serde_json::json!({
            "type": "Write",
            "to": { "chain": "life", "zone": zone },
            "write": write,
        });
        let row = decide(&chosen.to_string(), AT, "ada").expect("a decision");
        let spelled = tab.spell(&row, r#"["triage"]"#);
        serde_json::from_str(&spelled.expect("the tab spells what the box does")).expect("JSON")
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

    /// An undo takes back the last event of the todo, and a redo brings that event again.
    #[test]
    fn a_kept_undo_and_redo_read_the_chain_they_settle_over() {
        let (store, mut tab) = a_chain();
        let write = |kind| TodoWrite::Lifecycle {
            todo: "watertheferns".to_owned(),
            kind,
            note: String::new(),
        };
        let revise = |how| TodoWrite::Revise {
            todo: "watertheferns".to_owned(),
            how,
        };
        let is_open = |tab: &Todos| {
            let read = tab.fold(None, "[]").expect("the tab folds");
            let read: serde_json::Value = serde_json::from_str(&read).expect("JSON");
            read["env"]["outcomes"]["watertheferns"].is_null()
        };
        for (step, open) in [
            (write(Lifecycle::Completed), false),
            (revise(Revision::Undo), true),
            (revise(Revision::Redo), false),
            (write(Lifecycle::Reopened), true),
            (write(Lifecycle::Tended), true),
        ] {
            let row = Setting {
                chain: "life".to_owned(),
                zone: Zone::named("UTC").expect("a zone"),
            };
            let events = tab.spells(&step, &row, AT, "ada", "[]").expect("spelled");
            for event in events.into_events() {
                store.append(stored(event)).expect("appended");
            }
            tab = tab_of(&store);
            assert_eq!(is_open(&tab), open, "{step:?}");
        }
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
                let kind = match how {
                    Ending::Completed => Lifecycle::Completed,
                    Ending::Cancelled => Lifecycle::Cancelled,
                };
                let write = TodoWrite::Lifecycle {
                    todo: todo.to_owned(),
                    kind,
                    note: "done".to_owned(),
                };
                prop_assert_eq!(
                    spelled(&tab, &write, zone),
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
                let write = match &step {
                    Touch::Level(set) => TodoWrite::Level { level: Box::new(set.clone()) },
                    Touch::Edit(edited) => TodoWrite::Edit { edited: edited.clone() },
                };
                prop_assert_eq!(
                    spelled(&tab, &write, zone),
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
            let untrusted = Untrusted::of([prodrome_data::event::Actor::new("triage").expect("an actor")]);
            let request: NewTodo = serde_json::from_value(new).expect("a new todo");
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
            let write = TodoWrite::Add { todo: Box::new(request) };
            prop_assert_eq!(
                spelled(&tab, &write, zone),
                serde_json::to_value(box_spelled).expect("printed")
            );
        }
    }
}
