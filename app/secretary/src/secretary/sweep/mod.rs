//! The open list, swept: one secretary round over every open todo and standing card. It writes
//! two things: a `propose_changes` that a `evidence::Claim` admits (one todo closed, or one
//! situation repriced, on evidence that round showed), and a `card_settled` that ends one card
//! on a mail the round showed for it.

pub mod candidates;
mod cards;
mod day;
mod evidence;
mod prior;
mod rehearsal;
mod wording;

pub use rehearsal::{DryRun, dry_run};

use std::cell::RefCell;

use serde_json::{Map, Value};
use suzatary_lines::secretary::conversations;
use suzatary_lines::secretary::spoken::asked_by_the_box;
use suzatary_signatures::believed::ChainSides as _;

use super::daily::{Run, begin};
use super::review::{Noticed, noticed};
use super::surface::{SecretaryCall, SecretaryVerb, Subset};
use super::verb_answer::VerbAnswer;
use super::verbs::Show;
use super::{Bound, MAX_ROUNDS};
use crate::conversation::ask::Ask;
use crate::conversation::round::{Rules, Sink};
use crate::secretary::Secretary;
use crate::verb::{Chained, Request, Verb};
use candidates::{Candidate, Match, OpenTodo, Shown, Subject};
use cards::Card;
use evidence::Claim;
use prior::Prior;
use prodrome_data::event::TodoId;
use prodrome_data::instant::instant_of;
use prodrome_data::instant::iso;
use suzatary_base::capability::Datetime;
use suzatary_base::conversation_id::{ConversationId, Daily};
use suzatary_base::reference::{MailHash, ProposalRef};
use suzatary_base::refusal::{Refusal, shown as quoted};
use suzatary_connect::deployment::Deployment;
use suzatary_connect::settings::Settables;
use suzatary_conversations::secretary::model::Halt;
use suzatary_conversations::secretary::store::Stored;
use suzatary_conversations::secretary::taint::Taint;
use suzatary_conversations::secretary::verb_name::Effect;
use suzatary_held::held_value::withheld;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_record::level::Level;
use suzatary_record::record::TodoEvent;
use suzatary_signatures::believed::one_outcome;

/// At most this many candidates per todo or card, in [`Match`] rank order then newest first.
pub(crate) const PER_TODO: usize = 6;

/// At most this many todos' mail, and as many cards', per round, freshest first; the rest wait a day.
pub(crate) const PER_ROUND: usize = 15;

/// The most characters of one message the round pre-loads; the model can still call `show`.
pub(crate) const CLIP_CHARS: usize = 4000;

/// The most characters of a todo's body on its line of the list; the model can still read it whole.
const LINE_CHARS: usize = 300;

/// The verbs this round may call: every `Reads` verb plus its two writes, derived from
/// each verb's declared [`Effect`] so a new write cannot join.
pub(crate) const SURFACE: Subset = Subset {
    allows: |verb| {
        verb.class().powers().effect == Effect::Reads
            || matches!(
                verb,
                SecretaryVerb::ProposeChanges | SecretaryVerb::CardSettled
            )
    },
    refuses: |called, listed| {
        Refusal::not_found(format!(
            "the sweep may not call {} — its verbs are {listed}",
            quoted(called)
        ))
    },
};

/// Heads the standing cards, on the days that have some.
const CARDS_HEADER: &str = "## Standing cards with later mail\n\nEach card below still waits for \
                            the person's tap. When one of its later mails SAYS that the thing is \
                            over (cancelled, moved, already done), call `card_settled` with that \
                            card and that `mail:<hash>`. A mail that only bears on it is not \
                            enough: when in doubt, leave it.\n\n";

const ASK_HEADER: &str = "Below is the whole open list, one line for each todo, and then each \
                          todo or situation with later mail that might bear on it, with that \
                          mail's own content as `show` would answer it. Read the list once, as \
                          SECRETARY.md's \"Sweeping the open list\" says, and look for three \
                          things. (1) MAIL: the mail plainly says a todo is done or moot. \
                          `complete` or `cancel` it, with the `mail:<hash>` in `sources`. (2) THE \
                          SAME REQUEST TWICE: two todos ask for the same act about the same \
                          matter, so that doing one leaves nothing to do in the other. A similar \
                          title is not that. Read both whole before you decide. `cancel` the one \
                          that says less, with the todo you keep in `sources`; if the one you \
                          close says something the other does not (a date, a link, a goal it \
                          helps), move it over in the same card with an `update` that has \
                          `detail_append` alone, or a `moves`, and say in `why` what moves. (3) \
                          AN EVENT THAT IS OVER: a line says that the last day its todo names is \
                          past, and that day is when an event took place, so nothing is left to \
                          do. Close it, with the todo itself in `sources`. A deadline that passed \
                          is not that: its work can still be owed. A SITUATION \
                          (`situation:<id>`) is not done or moot: it holds a level. If its mail \
                          plainly shows that its state is not that level, `reprice` it: `level` \
                          the new level as a whole percentage against the anchors in \
                          SECRETARY.md, `rationale` the reason, and the mail in `sources`. Each \
                          card is one `propose_changes` that closes ONE todo or reprices ONE \
                          situation, with a `why` in a sentence. Age is no evidence. When you are \
                          not sure, propose nothing: most days end with no card.";

/// One open todo or situation, with what the round shows that may settle it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    pub todo: OpenTodo,
    pub mail: Vec<Candidate>,
}

/// The open list after the bounds, so an unbounded turn cannot be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bounded {
    /// Every open todo, and each situation with mail: the freshest mail first.
    pub listed: Vec<Listed>,
    /// The standing cards with later mail, the freshest first.
    pub cards: Vec<Card>,
    /// How many had any candidate before [`PER_ROUND`] applied.
    pub considered: usize,
}

impl Bounded {
    fn listed(&self, id: &str) -> Option<&Listed> {
        self.listed
            .iter()
            .find(|listed| listed.todo.id.as_str() == id)
    }

    fn todos(&self) -> impl Iterator<Item = (&OpenTodo, &Shown)> {
        self.listed
            .iter()
            .filter_map(|listed| match &listed.todo.subject {
                Subject::Todo(shown) => Some((&listed.todo, shown)),
                Subject::Situation { .. } => None,
            })
    }

    fn with_mail(&self) -> impl Iterator<Item = &Listed> {
        self.listed.iter().filter(|listed| !listed.mail.is_empty())
    }

    /// That this round showed `mail` for `card`, so it came after the card was filed.
    fn shown(&self, card: &ProposalRef, mail: &MailHash) -> Result<(), Refusal> {
        self.cards
            .iter()
            .any(|one| {
                one.reference == *card && one.mail.iter().any(|found| found.message == *mail)
            })
            .then_some(())
            .ok_or_else(|| {
                Refusal::bad_request(format!(
                    "mail:{} was not shown for {card}: end a card only on one of its own later \
                     mails",
                    mail.as_str()
                ))
            })
    }

    /// Whether anything could be proposed or ended at all.
    fn holds_a_question(&self) -> bool {
        !self.cards.is_empty()
            || self.with_mail().next().is_some()
            || self.todos().any(|(_, shown)| shown.over.is_some())
            || self.todos().nth(1).is_some()
    }
}

/// Ranks each item's mail, keeps the best [`PER_TODO`], and leaves mail to the [`PER_ROUND`]
/// items whose best is freshest, which come first.
fn ranked<T>(items: Vec<T>, mail: fn(&mut T) -> &mut Vec<Candidate>) -> Vec<T> {
    let mut keyed: Vec<_> = items
        .into_iter()
        .map(|mut one| {
            let found = mail(&mut one);
            found.sort_by(|a, b| a.matched.cmp(&b.matched).then(b.at.cmp(&a.at)));
            found.truncate(PER_TODO);
            // The first candidate is now the best, and an item with none sorts last.
            (found.first().map(|best| best.at), one)
        })
        .collect();
    keyed.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let mut items: Vec<T> = keyed.into_iter().map(|(_, one)| one).collect();
    for late in items.iter_mut().skip(PER_ROUND) {
        mail(late).clear();
    }
    items
}

fn bound(listed: Vec<Listed>, cards: Vec<Card>) -> Bounded {
    let considered = listed.iter().filter(|one| !one.mail.is_empty()).count();
    let mut listed = ranked(listed, |one| &mut one.mail);
    listed.retain(|one| match &one.todo.subject {
        Subject::Todo(_) => true,
        Subject::Situation { .. } => !one.mail.is_empty(),
    });
    let mut cards = ranked(cards, |one| &mut one.mail);
    cards.retain(|one| !one.mail.is_empty());
    Bounded {
        listed,
        cards,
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
    /// How many times the model was asked; zero when the list held no question.
    pub rounds: usize,
    pub proposed: Vec<(usize, suzatary_conversations::secretary::store::Standing)>,
    /// The cards a later mail had settled.
    pub ended: Vec<ProposalRef>,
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
    sends_as: &[String],
) -> Noticed<Result<Run<Swept>, Refusal>> {
    noticed(caps, deployment.zone, || {
        sweep(caps, deployment, settables, chains, system, sends_as)
    })
}

fn sweep(
    caps: &Secretary<'_>,
    deployment: &Deployment,
    settables: &Settables,
    chains: &[Bound<'_>],
    system: &str,
    sends_as: &[String],
) -> Result<Run<Swept>, Refusal> {
    let step = |id: &ConversationId, request, sent| {
        super::run(deployment, settables, chains, id, request, sent)
    };
    let heard = match hear(caps, deployment, settables, chains, system, sends_as, &step)? {
        Run::Done(heard) => heard,
        Run::Paused(limited) => return Ok(Run::Paused(limited)),
    };
    let proposed = heard
        .stored
        .lines(&suzatary_inbox::secretary::inbox::fold(caps.inbox)?)
        // The sweep files into this inbox before it reads, so every line it just filed is placed.
        .into_standings()
        .into_iter()
        .filter(|standing| {
            standing.asking.index >= heard.already
                && matches!(standing.object.asked.proposal, Proposal::Changes(_))
        })
        .map(|standing| (standing.asking.index, standing))
        .collect();
    Ok(Run::Done(Swept {
        stored: heard.stored,
        rounds: heard.rounds,
        proposed,
        ended: heard.ended,
    }))
}

/// Runs a request the round admitted.
type Step<'a> =
    dyn Fn(&ConversationId, Request<SecretaryCall>, Taint) -> Result<VerbAnswer, Refusal> + 'a;

/// What one round came to.
struct Heard {
    stored: Stored,
    /// How many proposals the day's conversation held before this round.
    already: usize,
    rounds: usize,
    list: Bounded,
    turn_chars: usize,
    claims: Vec<Claim>,
    ended: Vec<ProposalRef>,
}

/// One round over the open list of the first chain, each admitted request run by `step`. A list
/// that holds no question opens no conversation and asks no model.
fn hear(
    caps: &Secretary<'_>,
    deployment: &Deployment,
    settables: &Settables,
    chains: &[Bound<'_>],
    system: &str,
    sends_as: &[String],
    step: &Step<'_>,
) -> Result<Run<Heard>, Refusal> {
    let bound = chains
        .first()
        .ok_or_else(|| Refusal::internal("a deployment names at least one chain"))?;
    let round = match begin(caps, deployment.zone, Daily::Sweep)? {
        Run::Done(round) => round,
        Run::Paused(limited) => return Ok(Run::Paused(limited)),
    };
    let id = round.id.clone();
    let (list, prior) = gather(bound, deployment.zone, sends_as)?;
    if !list.holds_a_question() {
        let stored = round.idle(caps);
        return Ok(Run::Done(Heard {
            already: stored.proposals.len(),
            stored,
            rounds: 0,
            list,
            turn_chars: 0,
            claims: Vec::new(),
            ended: Vec::new(),
        }));
    }
    let already = round.open(caps)?.proposals.len();

    let text = user_turn(deployment, settables, chains, bound.name, &id, &list);
    let turn_chars = text.chars().count();
    conversations::append(
        caps.conversations,
        &id,
        &asked_by_the_box(caps.clock.now(), Daily::Sweep.into(), text, Vec::new()),
    )?;

    let asked = RefCell::new((prior, Vec::new()));
    let ended = RefCell::new(Vec::new());
    let run = |request: Request<SecretaryCall>, sent| {
        if let SecretaryCall::CardSettled(args) = &request.call {
            let (card, mail) = args.asked()?;
            list.shown(&card, &mail)?;
            let answer = step(&id, request, sent)?;
            ended.borrow_mut().push(card);
            return Ok(answer);
        }
        let SecretaryCall::ProposeChanges(Chained(args)) = &request.call else {
            return step(&id, request, sent);
        };
        if request
            .chain
            .as_deref()
            .is_some_and(|named| named != bound.name)
        {
            return Err(Refusal::bad_request(format!(
                "the sweep read the chain {} and proposes on no other",
                quoted(bound.name)
            )));
        }
        let (acts, reasons) = args.asked()?;
        let claim = Claim::admitted(bound.name, &list, &asked.borrow().0, &acts, &reasons)?;
        let answer = step(&id, request, sent)?;
        let (prior, claims) = &mut *asked.borrow_mut();
        prior.filed(&claim);
        claims.push(claim);
        Ok(answer)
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
    let (_, claims) = asked.into_inner();
    Ok(Run::Done(Heard {
        ended: ended.into_inner(),
        stored: conversations::read(caps.conversations, &id)?,
        already,
        rounds: answered.map_or(0, |answered| answered.rounds),
        list,
        turn_chars,
        claims,
    }))
}

/// The open list of `chain` without what a waiting card would settle, the standing cards with
/// later mail, and what the owner was asked.
fn gather(
    chain: &Bound<'_>,
    zone: suzatary_base::zone::Zone,
    sends_as: &[String],
) -> Result<(Bounded, Prior), Refusal> {
    let now = chain.caps.clock.now();
    let today = zone.day(instant_of(now));
    let sides = chain.caps.chain.sides()?;
    let nodes = &sides.0;
    let records = suzatary_record::decoration::records_of(nodes);
    let events = suzatary_todo::view::events_of(nodes);
    let worded = wording::worded(&events, &chain.policy.untrusted, zone);
    let inbox = suzatary_inbox::secretary::inbox::fold(chain.caps.inbox)?;
    let prior = Prior::of(chain.name, inbox.objects(), &worded);
    let mut open = Vec::new();
    for entry in prodrome_reading::view::entries(nodes, &sides.1, now, &chain.policy.untrusted)
        .map_err(|failed| Refusal::internal(failed.to_string()))?
    {
        if one_outcome(entry.outcome()).is_some() || prior.settling.contains(&entry.key) {
            continue;
        }
        let Some(record) = entry.content().first().and_then(|name| records.get(name)) else {
            continue;
        };
        // `created` is a day; a message counts from when that day began where the owner is.
        let made = instant_of(record.payload.created).date();
        let created = prodrome_data::instant::datetime_of(zone.start(made))
            .map_err(|failed| Refusal::internal(failed.to_string()))?;
        let (subject, since) = if record.payload.is_situation() {
            match Level::words(suzatary_todo::one_store::in_force(&entry)) {
                Some(level) => (
                    Subject::Situation { level },
                    // Rewriting the words judges nothing, so the mail counts from the judgment.
                    entry
                        .reading
                        .judged
                        .iter()
                        .copied()
                        .max()
                        .unwrap_or(created),
                ),
                // A level a measure writes is the measure's, not the mail's.
                None => continue,
            }
        } else {
            let over = worded
                .get(&entry.key)
                .and_then(|worded| day::last_named(&worded.wordings))
                .filter(|day| made <= *day && *day < today && !prior.over_answered(&entry.key));
            (
                Subject::Todo(Shown {
                    made,
                    over,
                    apart: prior.apart(&entry.key),
                }),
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

    let mut listed = Vec::with_capacity(open.len());
    for todo in open {
        let mut mail = candidates::candidates(&todo, chain.caps.corpus, now)
            .map_err(|failed| Refusal::internal(failed.to_string()))?;
        let answered = prior.mail_answered(&todo.id);
        mail.retain(|found| answered.is_none_or(|answered| found.at > answered));
        listed.push(Listed { todo, mail });
    }
    let cards = cards::standing(
        inbox.objects(),
        chain.caps.mail,
        chain.caps.corpus,
        sends_as,
        now,
    )?;
    Ok((bound(listed, cards), prior))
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
    events
        .iter()
        .filter(|event| {
            matches!(event, TodoEvent::Reopened(_))
                && event.todo() == todo
                && !untrusted.actors().contains(event.actor())
        })
        .map(TodoEvent::at)
        .fold(created, std::cmp::max)
}

/// The round's user turn, loading messages through the `show` verb so there is no second reader.
fn user_turn(
    deployment: &Deployment,
    settables: &Settables,
    chains: &[Bound<'_>],
    chain: &str,
    id: &ConversationId,
    gathered: &Bounded,
) -> String {
    use std::fmt::Write as _;

    let mut out = String::from(ASK_HEADER);
    out.push_str("\n\n## Every open todo\n\n");
    for (todo, shown) in gathered.todos() {
        out.push_str(&line(chain, todo, shown));
    }
    out.push_str("\n## With later mail\n\n");
    for Listed { todo, mail } in gathered.with_mail() {
        let body = withheld(todo.body.as_str());
        let _ = match &todo.subject {
            Subject::Todo(_) => write!(
                out,
                "### todo:{chain}/{}\nopen since: {}\n\n{body}\n\n",
                todo.id.as_str(),
                iso(instant_of(todo.since)),
            ),
            Subject::Situation { level } => write!(
                out,
                "### situation:{}\nlevel {level}, last written {}\n\n{body}\n\n",
                todo.id.as_str(),
                iso(instant_of(todo.since)),
            ),
        };
        for candidate in mail {
            out.push_str(&loaded(deployment, settables, chains, id, candidate));
        }
    }
    if !gathered.cards.is_empty() {
        out.push_str(CARDS_HEADER);
    }
    for card in &gathered.cards {
        let _ = write!(
            out,
            "### {}\nfiled {}\n\n{}\n\n",
            card.reference,
            iso(instant_of(card.filed)),
            withheld(card.said.as_str()),
        );
        for candidate in &card.mail {
            out.push_str(&loaded(deployment, settables, chains, id, candidate));
        }
    }
    out
}

/// One later mail as the round reads it.
fn loaded(
    deployment: &Deployment,
    settables: &Settables,
    chains: &[Bound<'_>],
    id: &ConversationId,
    candidate: &Candidate,
) -> String {
    let mut args = Map::new();
    args.insert("id".to_owned(), Value::from(candidate.message.as_str()));
    let (text, refused) = match super::call(deployment, settables, chains, id, Show::NAME, &args) {
        Ok(super::verb_answer::VerbAnswer { value, .. }) => (clip(&readable(&value)), false),
        Err(refusal) => (refusal.message().to_owned(), true),
    };
    format!(
        "- candidate mail:{} at {} ({}{}):\n{text}\n\n",
        candidate.message.as_str(),
        iso(instant_of(candidate.at)),
        match_word(&candidate.matched),
        if refused { ", show refused" } else { "" },
    )
}

/// One todo as a line of the list, named as `sources` would name it.
fn line(chain: &str, todo: &OpenTodo, shown: &Shown) -> String {
    use std::fmt::Write as _;

    let Shown { made, over, apart } = shown;
    let mut out = format!("- todo:{chain}/{} (made {made}", todo.id.as_str());
    if let Some(source) = &todo.source {
        let _ = write!(
            out,
            "; from {}, \"{}\"",
            withheld(source.sender.as_str()),
            withheld(source.subject.as_str())
        );
    }
    if let Some(day) = over {
        let _ = write!(out, "; the last day it names, {day}, is past");
    }
    for other in apart {
        let _ = write!(
            out,
            "; the owner was asked already whether it is the same as todo:{chain}/{}",
            other.as_str()
        );
    }
    let words = todo
        .body
        .as_str()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    // Before the cut, so that a number across it is found whole.
    let words = withheld(&words);
    let (words, cut) = suzatary_base::spelling::clip(&words, LINE_CHARS);
    let _ = writeln!(out, "): {words}{}", if cut { " …" } else { "" });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sweep_allows_reads_propose_changes_and_card_settled() {
        for &verb in SecretaryVerb::ALL {
            let expected = match verb.class().powers().effect {
                Effect::Reads => true,
                Effect::Proposes => verb.name() == "propose_changes",
                Effect::Settles => verb.name() == "card_settled",
                Effect::Binds(_) | Effect::Syncs | Effect::Pulls | Effect::Watches => false,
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
