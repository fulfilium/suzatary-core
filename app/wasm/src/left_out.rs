//! What this device's readings left out (SPEC law 44), by the reader that read it. A reading told
//! again replaces that reader's last. The page draws the join of every reader's: what a person must
//! know or can act on, in words (`Notice`), and Settings lists all of it by name (`Detail`).

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::{Absent, Excluded, Unread};
use prodrome_data::event::Hash;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use wasm_bindgen::prelude::*;

use suzatary_api::wire::StoreName;
use suzatary_base::chains::spoken;
use suzatary_base::spelling::plural;
use suzatary_signatures::wire::signatures::FailedChain;

use crate::bars::label;
use crate::object_rows::Standing;
use crate::{json, parsed};

/// What a reader knows of its own objects that its reading does not: the names the box refused, each
/// with the box's words, and each signature with the name it signs, which it rests on: it is no act of its own.
#[derive(Debug, Default)]
pub(crate) struct Marks {
    pub(crate) refused: BTreeMap<String, String>,
    pub(crate) signatures: BTreeMap<String, String>,
}

impl Marks {
    pub(crate) fn of<'s>(rows: impl IntoIterator<Item = Standing<'s>>) -> Marks {
        let mut marks = Marks::default();
        for (name, text, refused) in rows {
            if let Some((signed, _)) = text
                .strip_prefix("Signed(object='")
                .and_then(|rest| rest.split_once('\''))
            {
                marks.signatures.insert(name.to_hex(), signed.to_owned());
            }
            if let Some(why) = refused {
                marks.refused.insert(name.to_hex(), why.to_owned());
            }
        }
        marks
    }
}

/// What a reading leaves out.
#[derive(Debug, Default, Serialize, Deserialize, TS)]
pub(crate) struct Tips {
    pub(crate) excluded: Vec<LeftObject>,
}

/// An object that is no object, and those resting on it, left out with it.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub(crate) struct LeftObject {
    pub(crate) name: String,
    pub(crate) why: String,
    pub(crate) resting: BTreeSet<String>,
    /// Said only where a reset lets go of the object.
    #[serde(default)]
    pub(crate) cure: Option<ObjectCure>,
}

impl From<&Excluded> for LeftObject {
    fn from(out: &Excluded) -> Self {
        Self {
            name: out.name.to_hex(),
            why: match &out.why {
                Absent::NotHeld => "not held".to_owned(),
                Absent::Unread(why) => unread(&out.name, why),
                Absent::Refused(words) => words.clone(),
            },
            resting: out.resting.iter().map(|name| name.to_hex()).collect(),
            cure: None,
        }
    }
}

/// Why the print under `name` is not an object, in the words the Prodrome's exports use.
fn unread(name: &Hash, why: &Unread) -> String {
    match why {
        Unread::Tampered(computed) => format!(
            "does not hash to its own name (tampered/corrupt): its bytes hash to {}",
            computed.to_hex()
        ),
        Unread::Io(_) | Unread::NotText | Unread::Unparsed(_) => {
            format!("failed to parse: {}", why.refusal(name))
        }
    }
}

/// A reading's `tips` with the box's words and the cure `Reset` on each name it leaves out that the
/// box refused, which a reset lets go of, and no signature told beside the object it signs: neither among
/// what rests on a name, nor by itself where the box refused both.
pub(crate) fn cured(tips: &str, marks: &Marks) -> Result<Tips, String> {
    let mut read: Tips = serde_json::from_str(tips).map_err(|e| e.to_string())?;
    read.excluded.retain(|out| {
        marks
            .signatures
            .get(&out.name)
            .is_none_or(|signed| !marks.refused.contains_key(signed))
    });
    for out in &mut read.excluded {
        out.resting
            .retain(|name| !marks.signatures.contains_key(name));
        if let Some(why) = marks.refused.get(&out.name) {
            out.why.clone_from(why);
            out.cure = Some(ObjectCure::Reset);
        }
    }
    Ok(read)
}

/// What a reset of its copy does for an object a reading left out: it lets go of it, as of one the
/// box refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) enum ObjectCure {
    Reset,
}

/// What a reader says of a copy it keeps; the sentence is the core's.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(tag = "type", deny_unknown_fields)]
pub(crate) enum Cause {
    /// A word about the copy, in the reader's words, which the device sees to by itself.
    Word { chain: String, why: String },
    /// The box answered with an earlier epoch than this device has heard from it.
    Behind { chain: String },
    /// What this device keeps of it does not read (`why`).
    Unread { chain: String, why: String },
    /// A part of it (`what`) did not read and is kept aside.
    Aside { chain: String, what: String },
    /// This many acts on this todo chain were made on what the box no longer holds.
    Stranded {
        chain: String,
        #[ts(type = "number")]
        acts: usize,
    },
}

/// A copy this device keeps (`store/inbox`, `store/chain/life`), as a sentence names it.
fn copy_of(copy: &str) -> String {
    let name = copy.strip_prefix("store/").unwrap_or(copy);
    match name.strip_prefix("chain/") {
        Some(chain) => spoken(chain).to_owned(),
        None => StoreName::ALL
            .into_iter()
            .find(|store| store.kind().name() == name)
            .map_or_else(|| format!("“{name}”"), |store| label(store).to_owned()),
    }
}

impl Cause {
    fn notice(&self) -> Option<Notice> {
        match self {
            Cause::Word { .. } => None,
            Cause::Behind { chain } => {
                let of = copy_of(chain);
                Some(Notice::Told {
                    key: format!("behind/{chain}"),
                    short: format!("the box has an older copy of {of} than this device"),
                    words: format!(
                        "The box went back to an older copy of {of}. This device keeps showing the newer one until the box has caught up."
                    ),
                })
            }
            Cause::Unread { chain, .. } => {
                let of = copy_of(chain);
                Some(Notice::Reset {
                    words: format!(
                        "What this device keeps of {of} cannot be read, so nothing you do there can be kept here. A reset takes it from the box again."
                    ),
                    copy: chain.clone(),
                    of,
                })
            }
            Cause::Aside { chain, .. } => {
                let of = copy_of(chain);
                Some(Notice::Reset {
                    words: format!(
                        "Part of what this device keeps of {of} could not be read and is set aside. The rest works. A reset takes it all from the box again."
                    ),
                    copy: chain.clone(),
                    of,
                })
            }
            Cause::Stranded { chain, acts } => {
                let changes = plural(*acts, "change", "changes");
                let of = spoken(chain);
                Some(Notice::Told {
                    key: format!("stranded/{chain}"),
                    short: format!("{acts} {changes} to {of} cannot be sent"),
                    words: format!(
                        "{acts} {changes} made here to {of} cannot be sent: the box has replaced what {} made on. Open the todo and make {} again if you still want {}; the reset there drops {}.",
                        plural(*acts, "it was", "they were"),
                        plural(*acts, "it", "them"),
                        plural(*acts, "it", "them"),
                        plural(*acts, "the old one", "the old ones")
                    ),
                })
            }
        }
    }

    fn detail(self) -> Detail {
        let (name, why) = match self {
            Cause::Word { chain, why } | Cause::Unread { chain, why } => (chain, why),
            Cause::Behind { chain } => (
                chain,
                "the box answered with an earlier epoch than this device has heard".to_owned(),
            ),
            Cause::Aside { chain, what } => (chain, format!("kept aside: {what}")),
            Cause::Stranded { chain, acts } => (
                chain,
                format!("{acts} unsent, made on what the box no longer holds"),
            ),
        };
        Detail {
            name,
            why,
            resting: BTreeSet::new(),
        }
    }
}

/// What the page tells the person, in words and by no object's name.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Notice {
    /// The box refused a change made here, for `why`; `resting` later ones wait on it, and a reset
    /// of `copy`, which holds `of`, lets go of them all. The page finds what the change was by its
    /// `name`.
    Refused {
        name: String,
        why: String,
        #[ts(type = "number")]
        resting: usize,
        copy: String,
        of: String,
    },
    /// `key` stays while its words count otherwise.
    Told {
        key: String,
        #[serde(skip)]
        short: String,
        words: String,
    },
    /// `copy`, which holds `of`, is mended by a reset from the box.
    Reset {
        copy: String,
        #[serde(skip)]
        of: String,
        words: String,
    },
}

impl Notice {
    /// What it is about: two readers that say it otherwise tell one thing.
    fn key(&self) -> &str {
        match self {
            Notice::Refused { name, .. } => name,
            Notice::Told { key, .. } => key,
            Notice::Reset { copy, .. } => copy,
        }
    }
}

/// One thing left out or said of a copy, by its name, for whoever looks into it in Settings.
#[derive(Debug, Serialize, TS)]
pub(crate) struct Detail {
    name: String,
    why: String,
    resting: BTreeSet<String>,
}

/// A name that is no object: its least why, and every object resting on it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Object {
    why: String,
    resting: BTreeSet<String>,
    /// The copy whose reset from the box lets go of it, where the box refused it.
    copy: Option<String>,
}

/// A semilattice whose bottom is `Left::default()`: names and chains by union, each keeping its
/// least why (and a name every object resting on it), and what is said of the copies as a set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(into = "Printed")]
pub(crate) struct Left {
    objects: BTreeMap<String, Object>,
    chains: BTreeMap<String, String>,
    rows: BTreeSet<Cause>,
}

/// What a reader tells that its reading left out.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub(crate) struct Told {
    objects: Vec<LeftObject>,
    /// Each chain that did not read at all, so what refers into it is unpriced.
    chains: Vec<FailedChain>,
    rows: Vec<Cause>,
}

/// `said` is the notices in one line, empty when there are none.
#[derive(Serialize, TS)]
#[ts(rename = "Left")]
pub(crate) struct Printed {
    said: String,
    notices: Vec<Notice>,
    details: Vec<Detail>,
}

fn least(held: &mut String, why: String) {
    if why < *held {
        *held = why;
    }
}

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

    fn notices(&self) -> Vec<Notice> {
        let refused = self.objects.iter().filter_map(|(name, o)| {
            let copy = o.copy.clone()?;
            Some(Notice::Refused {
                name: name.clone(),
                why: o.why.trim_end_matches('.').to_owned(),
                resting: o.resting.len(),
                of: copy_of(&copy),
                copy,
            })
        });
        let chains = self.chains.keys().map(|chain| {
            let of = spoken(chain);
            Notice::Told {
                key: format!("unpriced/{chain}"),
                short: format!("{of} cannot be read here"),
                words: format!("This device cannot read {of} yet, so a todo that waits on one of them shows no price until it can."),
            }
        });
        // One reset mends all of a copy, and a copy that does not read at all sorts before its parts.
        let mut told = BTreeSet::new();
        refused
            .chain(chains)
            .chain(self.rows.iter().filter_map(Cause::notice))
            .filter(|n| told.insert(n.key().to_owned()))
            .collect()
    }
}

/// The notices in one line: the refused changes, then what is to know, then the copies to reset.
fn said(notices: &[Notice]) -> String {
    let refused = notices
        .iter()
        .filter(|n| matches!(n, Notice::Refused { .. }))
        .count();
    let told = notices.iter().filter_map(|n| match n {
        Notice::Told { short, .. } => Some(short.clone()),
        Notice::Refused { .. } | Notice::Reset { .. } => None,
    });
    let resets: BTreeSet<&str> = notices
        .iter()
        .filter_map(|n| match n {
            Notice::Reset { of, .. } => Some(of.as_str()),
            Notice::Refused { .. } | Notice::Told { .. } => None,
        })
        .collect();
    let refusals = match refused {
        0 => None,
        1 => Some("the box refused a change you made here".to_owned()),
        n => Some(format!("the box refused {n} changes you made here")),
    };
    let mending = match resets.iter().collect::<Vec<_>>()[..] {
        [] => None,
        [of] => Some(format!("this device's copy of {of} needs a reset")),
        _ => Some(format!(
            "{} of this device's copies need a reset",
            resets.len()
        )),
    };
    let line = refusals
        .into_iter()
        .chain(told)
        .chain(mending)
        .collect::<Vec<_>>()
        .join("; ");
    suzatary_base::spelling::capitalised(&line)
}

impl Left {
    /// What `reader` told, each object a reset of the reader's copy lets go of marked as such.
    fn of(reader: &str, told: Told) -> Left {
        let mut left = Left {
            rows: told.rows.into_iter().collect(),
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
        let notices = left.notices();
        let objects = left.objects.into_iter().map(|(name, o)| Detail {
            name,
            why: match o.copy {
                Some(_) => format!("the box refused it: {}", o.why),
                None => o.why,
            },
            resting: o.resting,
        });
        let chains = left.chains.into_iter().map(|(name, why)| Detail {
            name,
            why,
            resting: BTreeSet::new(),
        });
        Printed {
            said: said(&notices),
            notices,
            details: objects
                .chain(chains)
                .chain(left.rows.into_iter().map(Cause::detail))
                .collect(),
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
    /// answers the join of every reader's as `{said, notices, details}`, or `undefined` when that join did not move.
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
            .prop_map(|(name, why, resting, cure)| LeftObject {
                name,
                why,
                resting,
                cure,
            });
        let chain = (pick(&NAMES), pick(&WHYS)).prop_map(|(chain, why)| FailedChain { chain, why });
        let cause = prop_oneof![
            (pick(&NAMES), pick(&WHYS)).prop_map(|(chain, why)| Cause::Word { chain, why }),
            pick(&NAMES).prop_map(|chain| Cause::Behind { chain }),
            (pick(&NAMES), pick(&WHYS)).prop_map(|(chain, why)| Cause::Unread { chain, why }),
            (pick(&NAMES), pick(&WHYS)).prop_map(|(chain, what)| Cause::Aside { chain, what }),
            (pick(&NAMES), 1..3usize).prop_map(|(chain, acts)| Cause::Stranded { chain, acts }),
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

    fn line(told: &str) -> String {
        let left = serde_json::from_str::<Told>(told).expect("a telling reads");
        Printed::from(Left::of("r", left)).said
    }

    /// The box refuses a change and then the signature that rests on it: that is one refusal to tell,
    /// and a signature refused by itself is one too.
    #[test]
    fn a_refused_signature_is_told_only_without_the_object_it_signs() {
        let tips = r#"{"excluded":[
            {"name":"a1","why":"refused","resting":["b2"]},
            {"name":"b2","why":"rests on a1","resting":[]},
            {"name":"d4","why":"forged","resting":[]}]}"#;
        let marks = Marks {
            refused: ["a1", "b2", "d4"]
                .map(|n| (n.to_owned(), "no".to_owned()))
                .into(),
            signatures: [("b2", "a1"), ("d4", "c3")]
                .map(|(s, o)| (s.to_owned(), o.to_owned()))
                .into(),
        };
        let told = cured(tips, &marks).expect("the tips read").excluded;
        let names: Vec<&str> = told.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["a1", "d4"]);
        assert!(told.iter().all(|o| o.resting.is_empty()));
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

        /// A thing is told once, whatever its readers say of it.
        #[test]
        fn no_two_notices_are_about_one_thing(a in left(), b in left()) {
            let notices = joined(&a, &b).notices();
            let keys: BTreeSet<&str> = notices.iter().map(Notice::key).collect();
            prop_assert_eq!(keys.len(), notices.len());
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

    /// The page is silent where nothing is lost and nothing is to be done; Settings still names it.
    #[test]
    fn what_needs_no_person_is_said_nowhere_but_in_the_details() {
        let told = r#"{"objects":[{"name":"a1","why":"not held","resting":["b2"]}],"chains":[],"rows":[{"type":"Word","chain":"store/topics","why":"w"}]}"#;
        let left = Left::of("r", serde_json::from_str(told).expect("a telling reads"));
        let printed = Printed::from(left);
        assert_eq!(printed.said, "");
        assert!(printed.notices.is_empty());
        let named: Vec<&str> = printed.details.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(named, ["a1", "store/topics"]);
    }

    #[test]
    fn what_a_person_must_know_is_said_in_one_line_of_their_words() {
        assert_eq!(
            line(
                r#"{"objects":[{"name":"a1","why":"w","resting":[],"cure":"Reset"}],"chains":[{"chain":"life","why":"w"}],"rows":[{"type":"Unread","chain":"store/lines","why":"w"},{"type":"Stranded","chain":"life","acts":1}]}"#
            ),
            "The box refused a change you made here; My todos cannot be read here; 1 change to My todos cannot be sent; this device's copy of conversations needs a reset"
        );
        assert_eq!(
            line(
                r#"{"objects":[],"chains":[],"rows":[{"type":"Unread","chain":"store/lines","why":"w"},{"type":"Aside","chain":"store/chain/life","what":"w"}]}"#
            ),
            "2 of this device's copies need a reset"
        );
    }
}
