//! The open list, swept: one secretary round whose only write is `propose_changes`, over the
//! [`candidates`] the mail offers: `complete` or `cancel` on a todo that round showed, `reprice`
//! on a situation it showed.

pub mod candidates;

use serde_json::{Map, Value};
use suzatary_lines::secretary::conversations;
use suzatary_lines::secretary::spoken::asked_by_the_box;
use suzatary_signatures::believed::ChainSides as _;

use super::daily::{Run, begin};
use super::review::{Noticed, noticed};
use super::surface::{SecretaryCall, SecretaryVerb, Subset};
use super::verbs::Show;
use super::{Bound, MAX_ROUNDS};
use crate::conversation::ask::Ask;
use crate::conversation::round::{Rules, Sink};
use crate::secretary::Secretary;
use crate::verb::{Chained, Request, Verb};
use candidates::{Candidate, Match, OpenTodo, Subject};
use prodrome_data::event::TodoId;
use prodrome_data::instant::instant_of;
use prodrome_data::instant::iso;
use prodrome_todo::todo::Write;
use suzatary_base::capability::Datetime;
use suzatary_base::conversation_id::{ConversationId, Daily};
use suzatary_base::refusal::{Refusal, shown as quoted};
use suzatary_connect::deployment::Deployment;
use suzatary_connect::settings::Settables;
use suzatary_conversations::secretary::model::Halt;
use suzatary_conversations::secretary::store::Stored;
use suzatary_conversations::secretary::verb_name::Effect;
use suzatary_inbox::secretary::changes::Act;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_record::level::Level;
use suzatary_record::record::TodoEvent;
use suzatary_signatures::believed::one_outcome;

/// At most this many candidates per todo, in [`Match`] rank order then newest first.
pub(crate) const PER_TODO: usize = 6;

/// At most this many todos per round, freshest evidence first; the rest wait a day.
pub(crate) const PER_ROUND: usize = 15;

/// The most characters of one message the round pre-loads; the model can still call `show`.
pub(crate) const CLIP_CHARS: usize = 4000;

/// The verbs this round may call: every `Reads` verb plus `propose_changes`, derived from
/// each verb's declared [`Effect`] so a new write cannot join.
pub(crate) const SURFACE: Subset = Subset {
    allows: |verb| {
        verb.class().powers().effect == Effect::Reads || verb == SecretaryVerb::ProposeChanges
    },
    refuses: |called, listed| {
        Refusal::not_found(format!(
            "the sweep may not call {} — its verbs are {listed}",
            quoted(called)
        ))
    },
};

const ASK_HEADER: &str = "Below is every open todo with later mail that might bear on it, and \
                          that mail's own content as `show` would answer it, written out as text. \
                          For each todo: if the mail plainly says it is done or moot, call \
                          `propose_changes` with ONE act — `complete` or `cancel` — naming that \
                          todo, a `why` in a sentence, and `sources` naming at least the \
                          `mail:<hash>` you rested it on. A SITUATION (`situation:<id>`, listed \
                          with its level and when that was last written) is not done or moot: it \
                          holds a level. If the mail since then plainly shows its state is not \
                          that level, call `propose_changes` with ONE `reprice` act naming it, \
                          `level` the new level as a whole percentage, `rationale` the reason, \
                          and a `why` and `sources` as above; price it against the anchors in \
                          SECRETARY.md. If the mail does not plainly say so, or there is nothing \
                          here that bears on it, propose nothing for that todo or situation — the \
                          quiet majority stays quiet (CLAUDE.md, \"do not match on age\"). You \
                          may only propose `complete` or `cancel` for a todo and `reprice` for a \
                          situation, never `add`, `update` or anything else, and only for what is \
                          listed below.";

/// The gathered open list after the bounds, so an unbounded turn cannot be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bounded {
    /// The todos laid before the model, freshest evidence first.
    pub todos: Vec<(OpenTodo, Vec<Candidate>)>,
    /// How many open todos had any candidate before [`PER_ROUND`] applied.
    pub considered: usize,
}

impl Bounded {
    #[must_use]
    pub fn candidate_count(&self) -> usize {
        self.todos.iter().map(|(_, found)| found.len()).sum()
    }
}

fn bound(mut gathered: Vec<(OpenTodo, Vec<Candidate>)>) -> Bounded {
    let considered = gathered.len();
    for (_, candidates) in &mut gathered {
        candidates.sort_by(|a, b| a.matched.cmp(&b.matched).then(b.at.cmp(&a.at)));
        candidates.truncate(PER_TODO);
    }
    // After the sort each todo's first candidate is its best; `gather` drops todos with none.
    gathered.sort_by(|(_, a), (_, b)| {
        let newest_a = a.first().map(|candidate| candidate.at);
        let newest_b = b.first().map(|candidate| candidate.at);
        newest_b.cmp(&newest_a)
    });
    gathered.truncate(PER_ROUND);
    Bounded {
        todos: gathered,
        considered,
    }
}

fn clip(text: &str) -> String {
    let head = suzatary_base::spelling::shorten(text, CLIP_CHARS);
    let more = text[head.len()..].chars().count();
    if more == 0 {
        return text.to_owned();
    }
    format!("{head}\n… [clipped, {more} more characters; call show for the rest]")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Swept {
    pub stored: Stored,
    /// How many times the model was asked; zero when nothing open had later mail.
    pub rounds: usize,
    pub proposed: Vec<(usize, suzatary_conversations::secretary::store::Standing)>,
}

/// One sweep pass: the conversations that do not read are named in today's review first, so a
/// set that stops reading on a day with no card standing is still named by that day's sweep.
#[must_use]
pub fn pass(
    caps: &Secretary<'_>,
    deployment: &Deployment,
    settables: &Settables,
    chains: &[Bound<'_>],
    system: &str,
) -> Noticed<Result<Run<Swept>, Refusal>> {
    noticed(caps, deployment.zone, || {
        sweep(caps, deployment, settables, chains, system)
    })
}

/// A todo with no later mail proposes nothing, and nothing runs while the model is under a limit.
fn sweep(
    caps: &Secretary<'_>,
    deployment: &Deployment,
    settables: &Settables,
    chains: &[Bound<'_>],
    system: &str,
) -> Result<Run<Swept>, Refusal> {
    let bound = chains
        .first()
        .ok_or_else(|| Refusal::internal("a deployment names at least one chain"))?;
    let round = match begin(caps, deployment.zone, Daily::Sweep)? {
        Run::Done(round) => round,
        Run::Paused(limited) => return Ok(Run::Paused(limited)),
    };
    let id = round.id.clone();
    let gathered = gather(bound, deployment.zone)?;
    if gathered.todos.is_empty() {
        // A day with nothing to sweep opens no conversation and runs no model.
        return Ok(Run::Done(Swept {
            stored: round.idle(caps),
            rounds: 0,
            proposed: Vec::new(),
        }));
    }
    let already = round.open(caps)?.proposals.len();

    let text = user_turn(deployment, settables, chains, &id, &gathered);
    conversations::append(
        caps.conversations,
        &id,
        &asked_by_the_box(caps.clock.now(), Daily::Sweep.into(), text, Vec::new()),
    )?;

    // An act may name only what this round showed, not any open todo.
    let swept: std::collections::BTreeMap<String, &Subject> = gathered
        .todos
        .iter()
        .map(|(todo, _)| (todo.id.as_str().to_owned(), &todo.subject))
        .collect();

    let run = |request: Request<SecretaryCall>, sent| {
        if let SecretaryCall::ProposeChanges(Chained(args)) = &request.call {
            refuse_bad_act(&swept, args.acts())?;
        }
        super::run(deployment, settables, chains, &id, request, sent)
    };
    let halt = Halt::new();
    let answered = super::held(
        caps,
        &id,
        &Rules {
            ask: Ask::Transcript { model: caps.model },
            journal: caps.journal,
            system,
            verbs: &SURFACE,
            run: &run,
            bound: MAX_ROUNDS,
            sink: &Sink::quiet(&halt),
            load: crate::conversation::round::LOAD_NOTHING,
            retry: suzatary_lines::secretary::transcript::Retry::Allowed,
            confirms: &super::confirming(chains, caps.clock),
        },
    )?;
    if let Some(answered) = &answered {
        answered.ending.ran()?;
    }

    let stored = conversations::read(caps.conversations, &id)?;
    let proposed = stored
        .lines(&suzatary_inbox::secretary::inbox::fold(caps.inbox)?)
        // The sweep files into this inbox before it reads, so every line it just filed is placed.
        .into_standings()
        .into_iter()
        .filter(|standing| {
            standing.asking.index >= already
                && matches!(standing.object.asked.proposal, Proposal::Changes(_))
        })
        .map(|standing| (standing.asking.index, standing))
        .collect();
    Ok(Run::Done(Swept {
        stored,
        rounds: answered.map_or(0, |answered| answered.rounds),
        proposed,
    }))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DryRun {
    pub todos: Vec<(TodoId, usize)>,
    pub considered: usize,
    pub in_round: usize,
    pub candidates: usize,
    /// The length in characters of the user turn a real sweep would send.
    pub turn_chars: usize,
}

/// Gathers and bounds exactly as [`pass`] does, opening no conversation and calling no model.
pub fn dry_run(
    caps: &Secretary<'_>,
    deployment: &Deployment,
    settables: &Settables,
    chains: &[Bound<'_>],
) -> Result<DryRun, Refusal> {
    let bound_chain = chains
        .first()
        .ok_or_else(|| Refusal::internal("a deployment names at least one chain"))?;
    let gathered = gather(bound_chain, deployment.zone)?;
    let today = deployment.zone.day(instant_of(caps.clock.now()));
    let id = ConversationId::daily(Daily::Sweep, today);
    let turn = user_turn(deployment, settables, chains, &id, &gathered);
    Ok(DryRun {
        todos: gathered
            .todos
            .iter()
            .map(|(todo, found)| (todo.id.clone(), found.len()))
            .collect(),
        considered: gathered.considered,
        in_round: gathered.todos.len(),
        candidates: gathered.candidate_count(),
        turn_chars: turn.chars().count(),
    })
}

fn gather(chain: &Bound<'_>, zone: suzatary_base::zone::Zone) -> Result<Bounded, Refusal> {
    let now = chain.caps.clock.now();
    let sides = chain.caps.chain.sides()?;
    let nodes = &sides.0;
    let records = suzatary_record::decoration::records_of(nodes);
    let events = suzatary_todo::view::events_of(nodes);
    let mut open = Vec::new();
    for entry in prodrome_reading::view::entries(nodes, &sides.1, now, &chain.policy.untrusted)
        .map_err(|failed| Refusal::internal(failed.to_string()))?
    {
        if one_outcome(entry.outcome()).is_some() {
            continue;
        }
        let Some(record) = entry.content().first().and_then(|name| records.get(name)) else {
            continue;
        };
        // `created` is a day; a message counts from when that day began where the owner is.
        let created = prodrome_data::instant::datetime_of(
            zone.start(instant_of(record.payload.created).date()),
        )
        .map_err(|failed| Refusal::internal(failed.to_string()))?;
        let (subject, since) = if record.payload.is_situation() {
            match Level::words(suzatary_todo::one_store::in_force(&entry)) {
                Some(level) => (
                    Subject::Situation { level },
                    judged(&events, &entry.key, created, &chain.policy.untrusted),
                ),
                // A level a measure writes is the measure's, not the mail's.
                None => continue,
            }
        } else {
            (
                Subject::Todo,
                since(&events, &entry.key, created, &chain.policy.untrusted),
            )
        };
        open.push(OpenTodo {
            id: entry.key.clone(),
            subject,
            since,
            source: record.payload.source.clone(),
            body: record.payload.body.clone(),
        });
    }

    let found = candidates::candidates(&open, chain.caps.corpus, now)
        .map_err(|failed| Refusal::internal(failed.to_string()))?;
    let mut grouped: std::collections::BTreeMap<String, Vec<Candidate>> =
        std::collections::BTreeMap::new();
    for candidate in found {
        grouped
            .entry(candidate.todo.as_str().to_owned())
            .or_default()
            .push(candidate);
    }
    let found: Vec<(OpenTodo, Vec<Candidate>)> = open
        .into_iter()
        .filter_map(|todo| {
            let found = grouped.remove(todo.id.as_str())?;
            (!found.is_empty()).then_some((todo, found))
        })
        .collect();
    Ok(bound(found))
}

/// The floor a todo's evidence must be after: the start of its `created` day, or its latest
/// reopen when that is later. Only a trusted actor's reopen counts: an untrusted one binds
/// nothing, so it cannot hide the mail that closes a todo.
fn since(
    events: &[TodoEvent],
    todo: &TodoId,
    created: Datetime,
    untrusted: &prodrome_data::policy::Untrusted,
) -> Datetime {
    latest(events, todo, created, |event| {
        matches!(event, TodoEvent::Reopened(_)) && !untrusted.actors().contains(event.actor())
    })
}

/// The instant a situation's mail counts from: the last write of its level, since rewriting its
/// words judges nothing. An untrusted record's level binds; an untrusted revision only claims one.
fn judged(
    events: &[TodoEvent],
    todo: &TodoId,
    created: Datetime,
    untrusted: &prodrome_data::policy::Untrusted,
) -> Datetime {
    latest(events, todo, created, |event| {
        Write::of(event).any(|write| matches!(write, Write::Spec(_)))
            && (matches!(event, TodoEvent::Authored(_))
                || !untrusted.actors().contains(event.actor()))
    })
}

fn latest(
    events: &[TodoEvent],
    todo: &TodoId,
    created: Datetime,
    counts: impl Fn(&TodoEvent) -> bool,
) -> Datetime {
    events
        .iter()
        .filter(|event| event.todo() == todo && counts(event))
        .map(TodoEvent::at)
        .fold(created, std::cmp::max)
}

/// The round's user turn, loading messages through the `show` verb so there is no second reader.
fn user_turn(
    deployment: &Deployment,
    settables: &Settables,
    chains: &[Bound<'_>],
    id: &ConversationId,
    gathered: &Bounded,
) -> String {
    use std::fmt::Write as _;

    let mut out = String::from(ASK_HEADER);
    out.push_str("\n\n");
    for (todo, candidates) in &gathered.todos {
        let _ = match &todo.subject {
            Subject::Todo => write!(
                out,
                "### todo:{}\nopen since: {}\n\n{}\n\n",
                todo.id.as_str(),
                iso(instant_of(todo.since)),
                todo.body.as_str(),
            ),
            Subject::Situation { level } => write!(
                out,
                "### situation:{}\nlevel {level}, last written {}\n\n{}\n\n",
                todo.id.as_str(),
                iso(instant_of(todo.since)),
                todo.body.as_str(),
            ),
        };
        for candidate in candidates {
            let mut args = Map::new();
            args.insert("id".to_owned(), Value::from(candidate.message.as_str()));
            let (loaded, refused) =
                match super::call(deployment, settables, chains, id, Show::NAME, &args) {
                    Ok(super::verb_answer::VerbAnswer { value, .. }) => {
                        (clip(&readable(&value)), false)
                    }
                    Err(refusal) => (refusal.message().to_owned(), true),
                };
            let _ = write!(
                out,
                "- candidate mail:{} at {} ({}{}):\n{}\n\n",
                candidate.message.as_str(),
                iso(instant_of(candidate.at)),
                match_word(&candidate.matched),
                if refused { ", show refused" } else { "" },
                loaded,
            );
        }
    }
    out
}

/// A verb's answer as text a person reads: each field on a line of its own as `name: value`, a
/// string as itself with its line breaks, each item of a list on a `- ` line, and anything nested
/// indented under its name.
fn readable(value: &Value) -> String {
    let mut out = String::new();
    nested(&mut out, value, 0);
    out.trim_end().to_owned()
}

/// `value` under a name or a list's dash, each of its lines indented by `depth` spaces.
fn nested(out: &mut String, value: &Value, depth: usize) {
    use std::fmt::Write as _;

    let pad = " ".repeat(depth);
    match value {
        Value::Object(fields) => {
            for (name, field) in fields {
                headed(out, &format!("{pad}{name}:"), field, depth);
            }
        }
        Value::Array(items) => {
            for item in items {
                headed(out, &format!("{pad}-"), item, depth);
            }
        }
        Value::String(text) => {
            for line in text.lines() {
                let _ = writeln!(out, "{pad}{line}");
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {
            let _ = writeln!(out, "{pad}{value}");
        }
    }
}

/// `value` after `head`: on the same line when it is one line or empty, else on the lines below it.
fn headed(out: &mut String, head: &str, value: &Value, depth: usize) {
    use std::fmt::Write as _;

    match value {
        Value::String(text) if !text.contains('\n') => {
            let _ = writeln!(out, "{head} {text}");
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {
            let _ = writeln!(out, "{head} {value}");
        }
        Value::Array(items) if items.is_empty() => {
            let _ = writeln!(out, "{head} none");
        }
        Value::Object(fields) if fields.is_empty() => {
            let _ = writeln!(out, "{head} none");
        }
        Value::String(_) | Value::Object(_) | Value::Array(_) => {
            let _ = writeln!(out, "{head}");
            nested(out, value, depth + 2);
        }
    }
}

fn match_word(matched: &Match) -> String {
    match matched {
        Match::SameThread => "the same thread".to_owned(),
        Match::SameSender => "the same sender".to_owned(),
        Match::NamesReferent(referent) => format!("names {referent:?}"),
    }
}

/// The sweep's extra rule: every act is `complete` or `cancel` on a todo in `swept`, or `reprice`
/// on a situation in it.
fn refuse_bad_act(
    swept: &std::collections::BTreeMap<String, &Subject>,
    acts: Option<&Value>,
) -> Result<(), Refusal> {
    let acts = suzatary_inbox::secretary::changes::acts_of(acts)?;
    for act in &acts {
        match (act, swept.get(act.todo())) {
            (Act::Complete { .. } | Act::Cancel { .. }, Some(Subject::Todo))
            | (Act::Reprice { .. }, Some(Subject::Situation { .. })) => {}
            (_, None) => {
                return Err(Refusal::bad_request(format!(
                    "the sweep may only act on a todo or a situation it swept, and {} was not \
                     among those shown this round",
                    quoted(act.todo())
                )));
            }
            (other, Some(_)) => {
                return Err(Refusal::bad_request(format!(
                    "the sweep may only propose `complete` or `cancel` for a todo and `reprice` \
                     for a situation, never `{}` (act on {})",
                    other.word(),
                    quoted(other.todo())
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sweep_allows_reads_and_propose_changes_and_nothing_else() {
        for &verb in SecretaryVerb::ALL {
            let expected = match verb.class().powers().effect {
                Effect::Reads => true,
                Effect::Proposes => verb.name() == "propose_changes",
                Effect::Binds(_)
                | Effect::Settles
                | Effect::Syncs
                | Effect::Pulls
                | Effect::Watches => false,
            };
            assert_eq!((SURFACE.allows)(verb), expected, "{verb}");
        }
        let offered: Vec<&str> = SURFACE.verbs().map(SecretaryVerb::name).collect();
        assert!(offered.contains(&"propose_changes"), "{offered:?}");
        assert!(!offered.contains(&"record"), "{offered:?}");
    }

    /// A trusted reopen moves the floor up to it; an untrusted one, one on another todo, and
    /// one before the created day never move it.
    #[test]
    fn only_a_trusted_reopen_moves_the_floor() {
        let created = dt(2026, 9, 5, 0, 0, 0);
        let untrusted =
            prodrome_data::policy::Untrusted::of([
                prodrome_data::event::Actor::new("triage").expect("a name")
            ]);
        let reopened = |todo: &str, day: u32, who: &str| {
            prodrome_todo::event::mk_reopened(todo, dt(2026, 9, day, 9, 0, 0), who, "")
                .expect("a reopen")
        };
        let todo = todo_id("flightcheckin");
        for (events, floor) in [
            (vec![], created),
            (vec![reopened("flightcheckin", 10, "triage")], created),
            (vec![reopened("other", 10, "ada")], created),
            (vec![reopened("flightcheckin", 1, "ada")], created),
            (
                vec![reopened("flightcheckin", 8, "ada")],
                dt(2026, 9, 8, 9, 0, 0),
            ),
            (
                vec![
                    reopened("flightcheckin", 8, "ada"),
                    reopened("flightcheckin", 12, "triage"),
                ],
                dt(2026, 9, 8, 9, 0, 0),
            ),
        ] {
            assert_eq!(
                since(&events, &todo, created, &untrusted),
                floor,
                "{events:?}"
            );
        }
    }

    fn todo_id(id: &str) -> prodrome_data::event::TodoId {
        prodrome_data::event::TodoId::new(id).expect("a valid id")
    }

    fn dt(
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> suzatary_base::capability::Datetime {
        suzatary_base::capability::Datetime::new(year, month, day, hour, minute, second, 0)
            .expect("a real instant")
    }
}
