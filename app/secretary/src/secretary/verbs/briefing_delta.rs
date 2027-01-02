use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use suzatary_base::capability::Datetime;
use suzatary_signatures::believed::ChainSides as _;

use crate::secretary::{Call, SecretarySurface};
use crate::verb::{Chained, Verb};
use prodrome_data::instant::instant_of;
use suzatary_base::refusal::Refusal;
use suzatary_health::health::Reading;
use suzatary_health::health::SourceKey;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::stamp::stamp;
use suzatary_record::record::{EventKind, TodoEvent};
use suzatary_triage::mail::heartbeat;

/// What moved since a day.
pub struct BriefingDelta;

#[derive(Deserialize, JsonSchema)]
pub struct BriefingDeltaArgs {
    since: Option<String>,
}

/// How far back it looks when asked for no day, so a Monday covers the weekend.
const DEFAULT_LOOKBACK_DAYS: i64 = 7;

fn before(zone: suzatary_base::zone::Zone, event: &TodoEvent, since: chrono::NaiveDate) -> bool {
    zone.day(instant_of(event.header.at)) < since
}

fn life_row(event: &TodoEvent, note: &str) -> Value {
    let header = &event.header;
    json!({
        "todo": header.todo.as_str(),
        "at": stamp(header.at),
        "by": header.actor.as_str(),
        "note": note,
    })
}

/// The proposals waiting, in one tagged shape: the Inbox's list and every chain that prices
/// nothing referring into it, or why the inbox did not read, while the rest of the delta stands.
fn waiting(call: &Call<'_>, at: Datetime) -> Value {
    match inbox::fold(call.caps.inbox) {
        Ok(fold) => {
            let read = crate::secretary::chains_read(call.chains);
            let set = read.set(at);
            json!({
                "ok": suzatary_topics::secretary::readings::waiting(&fold, &set),
                "unpriced_chains": set.failures().map(ToString::to_string).collect::<Vec<_>>(),
                "cannot_be_read": fold.findings(),
            })
        }
        Err(refused) => json!({ "unreadable": refused.message() }),
    }
}

/// What the model is told the delta is for.
const NOTE: &str = "This is what MOVED. The priced list is the app's job — say what changed, \
                     what became urgent, what is good news, and propose two or three moves. \
                     ALWAYS state triage_last_pass's age too, in one clause, even on an \
                     ordinary day — a quiet chain and a wrapper that has stopped committing \
                     look identical from the delta alone, and this number is the only thing \
                     that tells them apart. Name every account in mail_failing, with its words \
                     and since when, in one clause each; one failing more than a day already \
                     has a proposed todo in the Inbox, so do not propose another. \
                     proposals_waiting is the Inbox's own list, most urgent first, each \
                     priced by the todo it serves: name the first few that wait. Name each \
                     line of cannot_be_read once, as a problem with the inbox's store that \
                     `suzatary verify` reports and no tap can settle. When \
                     compactor_held is not null, say in one clause what holds the digest's \
                     summaries back and how many wait. Name every sender in senders_silenced: \
                     its mail no longer reaches triage.";

/// Each sender a tapped noise card left out of triage on a day from `since` on, with its card.
fn silenced(call: &Call<'_>, since: chrono::NaiveDate) -> Value {
    use suzatary_inbox::secretary::acts::Act;
    use suzatary_inbox::secretary::proposal::Proposal;
    use suzatary_inbox::secretary::responded::Responded;
    match inbox::fold(call.caps.inbox) {
        Ok(fold) => Value::from(
            fold.objects()
                .filter_map(|object| {
                    let Proposal::Act(Act::Noise { sender, .. }) = &object.asked.proposal else {
                        return None;
                    };
                    let answer = object.reading.shown()?;
                    let day = call.deployment.zone.day(instant_of(answer.at));
                    (matches!(answer.response, Responded::Done(_)) && day >= since).then(|| {
                        json!({
                            "sender": sender,
                            "card": object.asked.asked.to_string(),
                            "at": stamp(answer.at),
                        })
                    })
                })
                .collect::<Vec<_>>(),
        ),
        Err(refused) => json!({ "unreadable": refused.message() }),
    }
}

/// What holds the digest's summaries back now, in a sentence; null when nothing does.
fn compactor_held(call: &Call<'_>, at: Datetime) -> Value {
    match suzatary_digest::secretary::compaction::waiting(&call.caps.memories.digests, at) {
        Ok(held) => held.map_or(Value::Null, |held| json!(held.to_string())),
        Err(refused) => json!({ "unreadable": refused.message() }),
    }
}

impl Verb for BriefingDelta {
    type Surface = SecretarySurface;
    type Args = Chained<BriefingDeltaArgs>;
    type Answer = Value;
    const NAME: &'static str = "briefing_delta";
    const DESCRIPTION: &'static str = "WHAT CHANGED since a day (YYYY-MM-DD; default the last seven days): \
        todos authored, resolved, cancelled, reopened and repriced, and the \
        messages that produced them, and the proposals waiting in the Inbox in \
        its own order: `proposals_waiting` is `{ok: [...], unpriced_chains: \
        [...], cannot_be_read: [...]}` (a chain named there prices nothing that \
        refers into it; a proposal named in the last waits on nothing, since \
        nothing can act on it), or `{unreadable: why}`. This is what a briefing is made of — say what MOVED and \
        what to do next; the priced todo list is the app's, never yours to \
        repeat.";

    fn run(call: &Call<'_>, Chained(args): Chained<BriefingDeltaArgs>) -> Result<Value, Refusal> {
        let at = call.caps.clock.now();
        let now = instant_of(at);
        let since = match args.since.as_deref() {
            None => call.deployment.zone.day(now) - chrono::Duration::days(DEFAULT_LOOKBACK_DAYS),
            Some(day) => suzatary_base::day::parse_day(day)
                .map_err(|failed| Refusal::bad_request(format!("since {failed}")))?,
        };
        let sides = call.caps.chain.sides()?;
        let nodes = &sides.0;
        let events = suzatary_todo::view::events_of(nodes);

        // Todos that existed before the window, so a revision is not read as a new todo.
        let older: std::collections::BTreeSet<&str> = events
            .iter()
            .filter(|event| before(call.deployment.zone, event, since))
            .map(|event| event.header.todo.as_str())
            .collect();

        let mut authored = Vec::new();
        let mut revised = Vec::new();
        let mut completed = Vec::new();
        let mut cancelled = Vec::new();
        let mut reopened = Vec::new();
        let mut tended = Vec::new();
        let mut repriced = Vec::new();
        for event in events
            .iter()
            .filter(|event| !before(call.deployment.zone, event, since))
        {
            let header = &event.header;
            let todo = header.todo.as_str();
            match &event.kind {
                EventKind::Authored(record) => {
                    let row = json!({
                        "todo": todo,
                        "at": stamp(header.at),
                        "by": header.actor.as_str(),
                        "body": record.body.as_str(),
                        "source": record.source.as_ref().map(|source| json!({
                            "sender": source.sender.as_str(),
                            "subject": source.subject.as_str(),
                            "hash": source.hash.as_str(),
                        })),
                    });
                    if older.contains(todo) {
                        revised.push(row);
                    } else {
                        authored.push(row);
                    }
                }
                EventKind::Completed { note } => completed.push(life_row(event, note)),
                EventKind::Cancelled { note } => cancelled.push(life_row(event, note)),
                EventKind::Reopened { note } => reopened.push(life_row(event, note)),
                EventKind::Tended { note } => tended.push(life_row(event, note)),
                EventKind::SpecRevised { .. } | EventKind::GoalRead(_)
                    if suzatary_todo::work::bookkeeping(event) => {}
                EventKind::SpecRevised { .. } | EventKind::GoalRead(_) => repriced.push(json!({
                    "todo": todo,
                    "at": stamp(header.at),
                    "by": header.actor.as_str(),
                })),
                // A bare `Created`, a cost and an entry say nothing a briefing reader wants: an
                // entry reaches a model through `context`.
                EventKind::Created { .. }
                | EventKind::CostRevised(_)
                | EventKind::EntryRevised(_) => {}
            }
        }
        Ok(json!({
            "since": since.to_string(),
            "authored": authored,
            "revised": revised,
            "completed": completed,
            "cancelled": cancelled,
            "reopened": reopened,
            "tended": tended,
            "repriced": repriced,
            // Not from the chain, so it stays truthful when a failing wrapper silences the chain.
            "triage_last_pass": heartbeat::freshness(now, call.caps.corpus.last_triage_pass().as_deref()),
            "mail_failing": failing_mail(call)?,
            "proposals_waiting": waiting(call, at),
            "compactor_held": compactor_held(call, at),
            "senders_silenced": silenced(call, since),
            "note": NOTE,
        }))
    }
}

/// The register's reading now, not the window's: an account is failing or it is not.
fn failing_mail(call: &Call<'_>) -> Result<Vec<Value>, Refusal> {
    Ok(call
        .caps
        .health
        .healths()
        .map_err(|failed| Refusal::internal(format!("the sources' health register: {failed}")))?
        .readings()
        .filter_map(|(source, reading)| {
            let (
                SourceKey::Mail(account),
                Reading::Failing {
                    at, words, since, ..
                },
            ) = (source, reading)
            else {
                return None;
            };
            Some(json!({
                "account": account.as_str(),
                "words": words,
                "since": since.format("%Y-%m-%dT%H:%M:%S").to_string(),
                "last_tried": at.format("%Y-%m-%dT%H:%M:%S").to_string(),
            }))
        })
        .collect())
}
