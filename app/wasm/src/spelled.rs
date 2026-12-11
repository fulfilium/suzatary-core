//! A todo spelled in the tab by `suzatary_api::authored`, over the replica's nodes. The tab holds
//! no compiler, so markup passes typst's parser here and the chain's door compiles it.

use prodrome_data::instant::datetime_of;
use prodrome_wasm_exports::wire::{parse_instant, parse_untrusted};
use serde::Deserialize;
use suzatary_api::authored::{self, Writing};
use suzatary_api::wire::{Membership, NewTodo, UpdateTodo};
use suzatary_base::capability::{Datetime, Rejected, Typeset};
use suzatary_base::zone::Zone;
use wasm_bindgen::prelude::*;

use crate::{Todos, json, parsed, refused};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Setting {
    chain: String,
    categories: Vec<String>,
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
        let categories: Vec<&str> = setting.categories.iter().map(String::as_str).collect();
        let (_, sides) = self.0.read().map_err(refused)?;
        let written = write(
            sides,
            at,
            Writing {
                chain: &setting.chain,
                untrusted: &untrusted,
                categories: &categories,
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
    use suzatary_api::wire::Attachment;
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
                "home",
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
            prop::sample::select(vec!["home", "work"]),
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
            .prop_map(|(body, category, percent, rationale, id, parent)| {
                let mut new = serde_json::json!({
                    "body": body, "category": category, "rationale": rationale,
                    "priority": {"how": "flat", "percent": percent},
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
        /// A todo spelled in the tab is the todo the box spells from the same fields: the same
        /// events, whichever id, parent and zone, since both run `authored::add` over one chain.
        #[test]
        fn a_todo_spelled_in_the_tab_is_the_todo_the_box_spells(
            new in fields(),
            zone in prop::sample::select(ZONES.to_vec()),
        ) {
            let (store, tab) = a_chain();
            let setting = serde_json::json!({
                "chain": "life", "categories": ["home", "work"], "zone": zone,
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
                    categories: &["home", "work"],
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
                "chain": "life", "categories": ["home", "work"], "zone": zone,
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
                        categories: &["home", "work"],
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
