use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::secretary::verbs::FilingArgs;
use crate::secretary::{Call, SecretarySurface};
use crate::verb::{Chained, Verb};
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::changes;
use suzatary_inbox::secretary::changes::Changeset;
use suzatary_inbox::secretary::proposal::Proposal;

/// Propose chain acts, which only a tap applies.
pub struct ProposeChanges;

#[derive(Deserialize, JsonSchema)]
pub struct ProposeChangesArgs {
    #[schemars(required, with = "Vec<Value>")]
    acts: Option<Value>,
    #[serde(flatten)]
    filing: FilingArgs,
}

impl ProposeChangesArgs {
    /// The acts as the model sent them, which the sweep checks before the verb runs.
    pub(crate) fn acts(&self) -> Option<&Value> {
        self.acts.as_ref()
    }
}

impl Verb for ProposeChanges {
    type Surface = SecretarySurface;
    type Args = Chained<ProposeChangesArgs>;
    type Answer = Value;
    const NAME: &'static str = "propose_changes";
    const DESCRIPTION: &'static str = "PROPOSE A CHANGESET — chain acts you want made and are NOT SURE OF. \
        Nothing is appended: the owner sees the acts as a DIFF, row by row with \
        before and after, and confirms, denies with a reason, or replies.\n\n\
        PROPOSE A CHANGESET for anything that changes a real commitment of \
        theirs — a new todo at or under 45, any change to a todo THEY wrote, anything \
        about identity documents, money, legal or medical, a cancellation, a \
        repricing across rows. When in doubt, propose. SECRETARY.md has the \
        rule.\n\n\
        `acts` is an ARRAY of objects, each with an `act` of add, update, \
        complete, cancel, tend, reprice, situation, moves, members or note and a `todo` naming the id — `todo` \
        on EVERY act, not `todo_id`. An `add` takes `body` and `rationale` \
        and a price (`priority` as '45%', the `deadline_*` fields, or a cycle \
        — `recur_every_days` or `periodic_every_days` with \
        `cycle_from_priority` and `cycle_to_priority`, exactly as on todo_add), \
        plus `kind`, `detail`, `waiting_on`, `parent` (as on todo_add); an `update` takes only \
        what changes; `complete`, `cancel` and `tend` (a pass at a recurring \
        todo, which stays open) take an optional `note`; a `reprice` takes one \
        price in any of those spellings and `rationale` — making a chore \
        recurring is a reprice. On a SITUATION (a todo of kind situation, a fact with a level) a \
        reprice takes `priority` as a whole percentage, which is its LEVEL, and `rationale`, the \
        reason for it; a `situation` declares one, with `todo` its new id, `title` (Typst markup), \
        `component` (the group that holds it), `level` ('70%') and `why`, in one act; a `moves` \
        gives a todo its moves: `moves` is the text `+s=0.9,+t<=0.4/1,-u` (`+s=0.9` holds \
        situation s at or above 0.9 once the todo is done, `<=` at or below it, `/0.3` the level \
        if the deadline passes unmet, `@0.8` how likely, `-s` drops a move), `due` a day or \
        `none` (absent keeps the deadline) and `why` the reason; a situation whose level a \
        measure writes is refused; a `members` names a GROUP as its `todo` and the todos to attach to \
        it (`add`) and detach from it (`remove`), both optional lists of ids — it is how a todo \
        moves between groups; a `note` records on its `todo`, usually a group, an entry that every \
        todo below it reads as context — `kind` (note, decision or rule) and `words` (Typst \
        markup) for a new one, `entry` (its name from a todo's `context`) beside `kind` and \
        `words` to revise one, or `entry` and `retire: true` to retire one. The acts happen IN ORDER, so a \
        changeset may add a todo and then complete it.\n\n\
        Every act is built against the chain the moment you propose it, so an \
        id already taken or a todo that is not there is refused NOW. `why` and \
        `sources` are REQUIRED and are what they read first, exactly as on \
        propose_email. `chain` picks the store, as everywhere else.\n\n\
        ⚠️ `serves` and `revises` are the same two arguments `propose_email` \
        takes, and mean the same thing.";

    fn run(call: &Call<'_>, Chained(args): Chained<ProposeChangesArgs>) -> Result<Value, Refusal> {
        let reasons = args.filing.reasons()?;
        let changeset = Changeset::new(
            call.chain.name.as_str(),
            changes::acts_of(args.acts.as_ref())?,
        )
        .map_err(|failed| Refusal::bad_request(failed.to_string()))?;

        check(call, &changeset)?;
        let index = args
            .filing
            .file(call, Proposal::Changes(changeset.clone()), &reasons)?;
        Ok(json!({
            "proposed": index,
            "chain": call.chain.name.as_str(),
            "acts": changeset.acts().len(),
            "why": reasons.why(),
            "next": "The owner sees this as a DIFF — every row with its before and after — and \
                     confirms it, denies it with a reason, or replies. Nothing is on the chain \
                     until they confirm. Do not propose the same changeset twice; if they deny \
                     one, read the reason and propose the corrected one or ask.",
        }))
    }
}

/// Build `changeset` against the chain as the tap will build it, appending nothing, so a card
/// the chain would refuse is refused while it is fixable.
pub(crate) fn check(call: &Call<'_>, changeset: &Changeset) -> Result<(), Refusal> {
    changes::checked(
        changeset,
        call.caps.chain,
        &changes::Building {
            now: suzatary_base::zone::Moment {
                at: call.caps.clock.now(),
                zone: call.deployment.zone,
            },
            by: crate::secretary::WRITES_AS,
            untrusted: &call.chain.untrusted,
            typeset: call.caps.render,
        },
    )
}
