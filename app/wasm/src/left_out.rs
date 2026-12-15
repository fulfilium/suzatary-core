//! What this device's readings left out (SPEC law 44), by the reader that read it. A reading told
//! again replaces that reader's last, and the page draws the join of every reader's, with the one
//! line that says it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use crate::{json, parsed};

/// What a reader knows of its own objects that its reading does not: the names the box refused, and
/// the names of signatures, which rest on what they sign and are no act of their own.
#[derive(Debug, Default)]
pub(crate) struct Marks {
    pub(crate) refused: BTreeSet<String>,
    pub(crate) signatures: BTreeSet<String>,
}

impl Marks {
    /// The marks of the rows a page hands a reading, `[{hash, text, refused?}]`.
    pub(crate) fn of_rows(rows: &str) -> Result<Marks, String> {
        #[derive(Deserialize)]
        struct Row {
            hash: String,
            text: String,
            refused: Option<String>,
        }
        let rows: Vec<Row> = serde_json::from_str(rows).map_err(|e| e.to_string())?;
        let mut marks = Marks::default();
        for row in rows {
            if row.text.starts_with("Signed(") {
                marks.signatures.insert(row.hash.clone());
            }
            if row.refused.is_some() {
                marks.refused.insert(row.hash);
            }
        }
        Ok(marks)
    }
}

/// A reading's `tips` with the cure `Reset` on each name it leaves out that the box refused, which
/// a reset lets go of, and no signature counted among what rests on a name.
pub(crate) fn cured(tips: &str, marks: &Marks) -> Result<String, String> {
    let mut read: serde_json::Value = serde_json::from_str(tips).map_err(|e| e.to_string())?;
    if let Some(left) = read
        .get_mut("excluded")
        .and_then(serde_json::Value::as_array_mut)
    {
        for out in left {
            if let Some(resting) = out
                .get_mut("resting")
                .and_then(serde_json::Value::as_array_mut)
            {
                resting.retain(|n| n.as_str().is_none_or(|n| !marks.signatures.contains(n)));
            }
            if let Some(name) = out.get("name").and_then(serde_json::Value::as_str)
                && marks.refused.contains(name)
            {
                out["cure"] = serde_json::to_value(ObjectCure::Reset).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(read.to_string())
}

/// What a reset of its copy does for an object a reading left out: it lets go of it, as of one the
/// box refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ObjectCure {
    Reset,
}

/// A copy of a chain this device keeps that cannot be used as it is: `Reset` where resetting it
/// from the box is the way out, else a word about the copy, which the wire spells `"None"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
enum Cure {
    #[serde(rename = "None")]
    Word,
    Reset,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct Row {
    chain: String,
    why: String,
    cure: Cure,
}

/// What a reader says of a copy it keeps; the sentence is the core's.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
enum Cause {
    /// A word about the copy, in the reader's words.
    Word { chain: String, why: String },
    /// The box answered with an earlier epoch than this device has heard from it.
    Behind { chain: String },
    /// What this device keeps of it does not read (`why`).
    Unread { chain: String, why: String },
    /// A part of it (`what`) did not read and is kept aside.
    Aside { chain: String, what: String },
}

impl From<Cause> for Row {
    fn from(cause: Cause) -> Row {
        match cause {
            Cause::Word { chain, why } => Row { chain, why, cure: Cure::Word },
            Cause::Behind { chain } => Row {
                chain,
                why: "the box answered with an earlier epoch than this device has heard from it, so its state was lost; this device keeps reading the later word until the box's epoch passes it, or this copy is reset".to_owned(),
                cure: Cure::Word,
            },
            Cause::Unread { chain, why } => Row {
                chain,
                why: format!("what this device keeps of it does not read ({why}), so nothing done here can be kept until it is reset from the box, which writes over that copy and whatever it held"),
                cure: Cure::Reset,
            },
            Cause::Aside { chain, what } => Row {
                chain,
                why: format!("part of what this device keeps of it did not read ({what}); that part is kept aside and the store works without it, and writing over this copy from the box removes it"),
                cure: Cure::Reset,
            },
        }
    }
}

/// A name that is no object: its least why, every object resting on it, and `Reset` where the box
/// refused it, which a reset from the box lets go of.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Object {
    why: String,
    resting: BTreeSet<String>,
    /// The copy whose reset from the box lets go of it, where the box refused it.
    copy: Option<String>,
}

/// A semilattice whose bottom is `Left::default()`: names and chains by union, each keeping its
/// least why (and a name every object resting on it), and rows as a set. It prints with the line
/// that says it (`said`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(into = "Printed")]
pub(crate) struct Left {
    objects: BTreeMap<String, Object>,
    chains: BTreeMap<String, String>,
    rows: BTreeSet<Row>,
}

/// What a reader tells: `{objects, chains, rows}`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Told {
    objects: Vec<ToldObject>,
    chains: Vec<ToldChain>,
    rows: Vec<Cause>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToldObject {
    name: String,
    why: String,
    resting: BTreeSet<String>,
    /// Said only where a reset lets go of the object; a reading that cannot refuse says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cure: Option<ObjectCure>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToldChain {
    chain: String,
    why: String,
}

/// An object left out as the page draws it: `cure` names the copy to reset, where that lets go of it.
#[derive(Serialize)]
struct LeftObject {
    name: String,
    why: String,
    resting: BTreeSet<String>,
    cure: Option<Remedy>,
}

#[derive(Serialize)]
struct Remedy {
    copy: String,
}

#[derive(Serialize)]
struct Printed {
    objects: Vec<LeftObject>,
    chains: Vec<ToldChain>,
    rows: Vec<Row>,
    said: String,
}

fn least(held: &mut String, why: String) {
    if why < *held {
        *held = why;
    }
}

use suzatary_base::spelling::plural;

impl Left {
    fn join(&mut self, other: Left) {
        for (name, o) in other.objects {
            match self.objects.get_mut(&name) {
                Some(held) => {
                    least(&mut held.why, o.why);
                    held.resting.extend(o.resting);
                    held.copy = held.copy.take().into_iter().chain(o.copy).min();
                }
                None => {
                    self.objects.insert(name, o);
                }
            }
        }
        for (chain, why) in other.chains {
            match self.chains.get_mut(&chain) {
                Some(held) => least(held, why),
                None => {
                    self.chains.insert(chain, why);
                }
            }
        }
        self.rows.extend(other.rows);
    }

    fn objects_said(&self) -> String {
        let n = self.objects.len();
        let resting = self
            .objects
            .values()
            .flat_map(|o| &o.resting)
            .collect::<BTreeSet<_>>()
            .len();
        format!(
            "{n} {} on this device {} left out ({resting} resting on {})",
            plural(n, "object", "objects"),
            plural(n, "was", "were"),
            plural(n, "it", "them"),
        )
    }

    fn chains_said(&self) -> String {
        match self.chains.keys().collect::<Vec<_>>()[..] {
            [chain] => format!(
                "the chain {chain} could not be read, so what refers into it is unpriced until it reads"
            ),
            _ => format!(
                "{} chains could not be read, so what refers into them is unpriced until they read",
                self.chains.len()
            ),
        }
    }

    /// A copy is said to need the owner only where the owner can do something for it: a reset
    /// that writes over it. A row with no cure is a word about the copy, never a call.
    fn rows_said(&self) -> String {
        let (asking, telling): (Vec<&Row>, Vec<&Row>) =
            self.rows.iter().partition(|r| r.cure == Cure::Reset);
        let mut parts = Vec::new();
        match asking[..] {
            [] => {}
            [one] => parts.push(format!("this device's copy of {} needs you", one.chain)),
            _ => parts.push(format!("{} of this device's copies need you", asking.len())),
        }
        match telling[..] {
            [] => {}
            [one] => parts.push(format!("a word on this device's copy of {}", one.chain)),
            _ => parts.push(format!(
                "a word on {} of this device's copies",
                telling.len()
            )),
        }
        parts.join("; ")
    }

    /// The one line: what was left out of what was read, then what could not be read at all, then
    /// what this device keeps.
    fn said(&self) -> String {
        let parts = [
            (!self.objects.is_empty()).then(|| self.objects_said()),
            (!self.chains.is_empty()).then(|| self.chains_said()),
            (!self.rows.is_empty()).then(|| self.rows_said()),
        ];
        let line = parts.into_iter().flatten().collect::<Vec<_>>().join("; ");
        suzatary_base::spelling::capitalised(&line)
    }
}

impl Left {
    /// What `reader` told, each object a reset of the reader's copy lets go of marked as such.
    fn of(reader: &str, told: Told) -> Left {
        let mut left = Left {
            rows: told.rows.into_iter().map(Row::from).collect(),
            ..Left::default()
        };
        for o in told.objects {
            left.join(Left {
                objects: BTreeMap::from([(
                    o.name,
                    Object {
                        why: o.why,
                        resting: o.resting,
                        copy: o.cure.map(|ObjectCure::Reset| reader.to_owned()),
                    },
                )]),
                ..Left::default()
            });
        }
        for c in told.chains {
            left.join(Left {
                chains: BTreeMap::from([(c.chain, c.why)]),
                ..Left::default()
            });
        }
        left
    }
}

impl From<Left> for Printed {
    fn from(left: Left) -> Printed {
        let said = left.said();
        Printed {
            objects: left
                .objects
                .into_iter()
                .map(|(name, o)| LeftObject {
                    name,
                    why: o.why,
                    resting: o.resting,
                    cure: o.copy.map(|copy| Remedy { copy }),
                })
                .collect(),
            chains: left
                .chains
                .into_iter()
                .map(|(chain, why)| ToldChain { chain, why })
                .collect(),
            rows: left.rows.into_iter().collect(),
            said,
        }
    }
}

/// Each reader's last reading's left-out parts.
#[wasm_bindgen]
#[derive(Default)]
pub struct LeftOut(BTreeMap<String, Left>);

#[wasm_bindgen]
impl LeftOut {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> LeftOut {
        LeftOut::default()
    }

    /// `left` (`{objects, chains, rows}`, each row a `Cause`) as what `reader` last left out;
    /// answers the join of every reader's with its line (`{objects, chains, rows, said}`), each
    /// part in name order, or `undefined` when that join did not move.
    pub fn told(&mut self, reader: &str, left: &str) -> Result<Option<String>, JsError> {
        let left = Left::of(
            reader,
            parsed::<Told>(&format!("what {reader} left out"), left)?,
        );
        let was = self.all();
        if left == Left::default() {
            self.0.remove(reader);
        } else {
            self.0.insert(reader.to_owned(), left);
        }
        let now = self.all();
        if now == was {
            Ok(None)
        } else {
            json(&now).map(Some)
        }
    }
}

impl LeftOut {
    fn all(&self) -> Left {
        let mut all = Left::default();
        for left in self.0.values() {
            all.join(left.clone());
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;

    const NAMES: [&str; 4] = ["a1", "b2", "c3", "d4"];
    const WHYS: [&str; 3] = [
        "failed to parse",
        "not held",
        "does not hash to its own name",
    ];

    fn pick(of: &'static [&'static str]) -> impl Strategy<Value = String> {
        prop::sample::select(of).prop_map(str::to_owned)
    }

    fn told() -> impl Strategy<Value = Told> {
        let object = (
            pick(&NAMES),
            pick(&WHYS),
            prop::collection::btree_set(pick(&NAMES), 0..3),
            prop::sample::select(vec![None, Some(ObjectCure::Reset)]),
        )
            .prop_map(|(name, why, resting, cure)| ToldObject {
                name,
                why,
                resting,
                cure,
            });
        let chain = (pick(&NAMES), pick(&WHYS)).prop_map(|(chain, why)| ToldChain { chain, why });
        let cause = prop_oneof![
            (pick(&NAMES), pick(&WHYS)).prop_map(|(chain, why)| Cause::Word { chain, why }),
            pick(&NAMES).prop_map(|chain| Cause::Behind { chain }),
            (pick(&NAMES), pick(&WHYS)).prop_map(|(chain, why)| Cause::Unread { chain, why }),
            (pick(&NAMES), pick(&WHYS)).prop_map(|(chain, what)| Cause::Aside { chain, what }),
        ];
        (
            prop::collection::vec(object, 0..4),
            prop::collection::vec(chain, 0..3),
            prop::collection::vec(cause, 0..3),
        )
            .prop_map(|(objects, chains, rows)| Told {
                objects,
                chains,
                rows,
            })
    }

    fn left() -> impl Strategy<Value = Left> {
        told().prop_map(|t| Left::of("r", t))
    }

    fn joined(a: &Left, b: &Left) -> Left {
        let mut j = a.clone();
        j.join(b.clone());
        j
    }

    fn said(told: &str) -> String {
        let left = serde_json::from_str::<Told>(told).expect("a telling reads");
        Left::of("r", left).said()
    }

    proptest! {
        /// Two readers telling in either order, or one telling twice, leave the page one set.
        #[test]
        fn the_join_is_a_semilattice(a in left(), b in left(), c in left()) {
            prop_assert_eq!(joined(&a, &Left::default()), a.clone());
            prop_assert_eq!(joined(&a, &a), a.clone());
            prop_assert_eq!(joined(&a, &b), joined(&b, &a));
            prop_assert_eq!(joined(&joined(&a, &b), &c), joined(&a, &joined(&b, &c)));
        }

        /// Whatever order readers tell in, the register answers the join of each reader's last
        /// telling, and says nothing when that join did not move.
        #[test]
        fn the_register_answers_the_join_of_each_reader_s_last(
            script in prop::collection::vec((0..3usize, told()), 0..12),
        ) {
            let mut register = LeftOut::new();
            let mut last: BTreeMap<usize, Left> = BTreeMap::new();
            let mut shown = Left::default();
            for (reader, t) in script {
                let text = serde_json::to_string(&t).expect("a telling prints");
                let answered = register.told(&format!("reader/{reader}"), &text).ok().flatten();
                last.insert(reader, Left::of(&format!("reader/{reader}"), t));
                let whole = last.values().fold(Left::default(), |a, b| joined(&a, b));
                prop_assert_eq!(answered.is_some(), whole != shown);
                if let Some(answered) = answered {
                    prop_assert_eq!(answered, serde_json::to_string(&whole).expect("a join prints"));
                }
                shown = whole;
            }
        }
    }

    #[test]
    fn what_was_left_out_is_said_in_one_line() {
        let empty = r#"{"objects":[],"chains":[],"rows":[]}"#;
        assert_eq!(said(empty), "");
        assert_eq!(
            said(
                r#"{"objects":[{"name":"a1","why":"w","resting":["b2","c3"]}],"chains":[],"rows":[]}"#
            ),
            "1 object on this device was left out (2 resting on it)"
        );
        assert_eq!(
            said(
                r#"{"objects":[{"name":"a1","why":"w","resting":[]},{"name":"b2","why":"w","resting":["c3"]}],"chains":[{"chain":"x","why":"w"},{"chain":"y","why":"w"}],"rows":[]}"#
            ),
            "2 objects on this device were left out (1 resting on them); 2 chains could not be read, so what refers into them is unpriced until they read"
        );
        assert_eq!(
            said(r#"{"objects":[],"chains":[{"chain":"life","why":"w"}],"rows":[]}"#),
            "The chain life could not be read, so what refers into it is unpriced until it reads"
        );
    }

    /// A copy is said to need the owner only where a reset can help it.
    #[test]
    fn a_row_asks_for_the_owner_only_where_a_reset_helps() {
        assert_eq!(
            said(
                r#"{"objects":[],"chains":[],"rows":[{"type":"Unread","chain":"store/lines","why":"w"},{"type":"Aside","chain":"store/asks","what":"w"},{"type":"Behind","chain":"store/inbox"},{"type":"Word","chain":"store/topics","why":"w"}]}"#
            ),
            "2 of this device's copies need you; a word on 2 of this device's copies"
        );
        let behind = serde_json::from_str::<Told>(
            r#"{"objects":[],"chains":[],"rows":[{"type":"Behind","chain":"c"}]}"#,
        )
        .expect("reads");
        let [row] = Left::of("r", behind)
            .rows
            .into_iter()
            .collect::<Vec<_>>()
            .try_into()
            .expect("one row");
        assert_eq!(row.cure, Cure::Word);
        assert!(
            row.why
                .starts_with("the box answered with an earlier epoch")
        );
    }
}
