//! `suzatary tap`: the operator's tap on a card, a signed `Tapped` object posted to the inbox,
//! refused at its door on every card that sends mail (`suzatary_inbox::secretary::sending`),
//! because sending stays the owner's tap. A value is sealed to the card's one-time key first.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use prodrome_data::event::{Actor, Envelope, Hash, canonical_envelope, seal_hash};
use prodrome_data::literal::Datetime;
use suzatary_base::reference::ProposalRef;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::sealed_value::CardPublic;
use suzatary_inbox::secretary::tap_answer::TapAnswer as Asked;

use super::call::Operator;
use crate::instance::Instance;
use suzatary_server::serve::route::Method;

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The card, in its reference form: `proposal:<conversation>/<n>`.
    card: ProposalRef,
    /// A line for the conversation.
    #[arg(long, default_value = "")]
    note: String,
    /// The card's wider yes ("Always allow").
    #[arg(long, conflicts_with = "value_from_stdin")]
    always: bool,
    /// Read the value a secret or code card asks for from stdin, never from the command line.
    #[arg(long)]
    value_from_stdin: bool,
}

pub fn run(path: &Path, args: &Args) -> anyhow::Result<()> {
    let given = match (args.always, args.value_from_stdin) {
        (true, _) => Given::Plain { always: true },
        (false, true) => {
            let mut value = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut value)
                .context("reading the value")?;
            Given::Value(suzatary_base::capability::Secret::new(
                value.trim_end_matches(['\r', '\n']),
            ))
        }
        (false, false) => Given::Plain { always: false },
    };
    let operator = Operator::of(&Instance::open(path)?)?;
    let tapped = tap(&operator, &args.card, &args.note, &given)?;
    println!("{}", tapped.conversation);
    eprintln!("request: {}", tapped.request.to_hex());
    Ok(())
}

/// What the operator gives for the card.
pub enum Given {
    Plain {
        always: bool,
    },
    /// The value a secret or code card asks for.
    Value(suzatary_base::capability::Secret),
}

#[derive(Debug)]
pub struct Tapped {
    /// The name the box keeps the tap's record under, which names the root key.
    pub request: prodrome_data::event::Hash,
    /// The conversation as the box answers after the tap.
    pub conversation: serde_json::Value,
}

/// How long the executor is waited for to answer a tap.
const ANSWER: Duration = Duration::from_secs(15);

/// The objects a tap posts: the change of `answer` on `proposal`, resting on the heads of that
/// proposal's nodes in `skeleton` (the inbox's skeleton as the box serves it), then the
/// signature of `key`.
///
/// # Errors
/// The skeleton names no genesis, or `proposal` is no proposal id.
pub fn tapped_objects(
    skeleton: &serde_json::Value,
    proposal: &str,
    answer: Asked,
    (at, actor): (Datetime, Actor),
    key: &prodrome_dag::sign::Secret,
) -> anyhow::Result<Vec<String>> {
    let genesis = Hash::new(
        skeleton["geneses"][0]
            .as_str()
            .context("the inbox began no genesis")?,
    )?;
    let nodes = nodes_of(skeleton, proposal, |_| true);
    let below: BTreeSet<&str> = nodes
        .iter()
        .flat_map(|node| node["parents"].as_array().into_iter().flatten())
        .filter_map(serde_json::Value::as_str)
        .collect();
    let deps = nodes
        .iter()
        .filter_map(|node| node["hash"].as_str())
        .filter(|hash| !below.contains(hash))
        .map(|hash| Hash::new(hash).map_err(Into::into))
        .collect::<anyhow::Result<Vec<Hash>>>()?;
    let change: Envelope<InboxEvent> = Envelope::Change(prodrome_data::change::mk_change(
        genesis,
        deps,
        InboxEvent {
            proposal: ProposalId::new(proposal).context("a proposal id")?,
            at,
            actor,
            said: Said::Tapped(answer),
        },
    )?);
    let signature: Envelope<InboxEvent> = Envelope::Signed(key.sign(&seal_hash(&change)));
    Ok(vec![
        canonical_envelope(&change),
        canonical_envelope(&signature),
    ])
}

fn nodes_of<'a>(
    skeleton: &'a serde_json::Value,
    proposal: &str,
    wanted: impl Fn(&str) -> bool,
) -> Vec<&'a serde_json::Value> {
    skeleton["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|node| {
            node["header"]["proposal"] == proposal
                && node["header"]["node"].as_str().is_some_and(&wanted)
        })
        .collect()
}

/// The names of the responses `skeleton` holds of `proposal`: what the executor has written.
#[must_use]
pub fn responses(skeleton: &serde_json::Value, proposal: &str) -> BTreeSet<String> {
    nodes_of(skeleton, proposal, |kind| kind == "responded")
        .into_iter()
        .filter_map(|node| node["hash"].as_str().map(str::to_owned))
        .collect()
}

/// The words of the first object a receipt says the door refused, if it refused one.
#[must_use]
pub fn refusal(receipt: &serde_json::Value) -> Option<String> {
    receipt["refused"]
        .as_array()?
        .first()
        .map(|refused| refused["reason"].as_str().unwrap_or("refused").to_owned())
}

/// The tap `given` on `card` as the operator's object, posted to the inbox, and the box's
/// receipt once the executor has written a response, or after `ANSWER`.
pub fn tap(
    operator: &Operator,
    card: &ProposalRef,
    note: &str,
    given: &Given,
) -> anyhow::Result<Tapped> {
    let drawn = operator.request(
        Method::Get,
        &format!(
            "/api/secretary/drawn?of={}:{}",
            card.conversation, card.index
        ),
        b"",
    )?;
    let drawn: serde_json::Value = serde_json::from_slice(&drawn.body).context("the drawn card")?;
    let answer = &drawn["answers"][0];
    if answer["type"] == "Refused" {
        bail!(
            "{} drawing the card: {}",
            answer["status"],
            answer["message"].as_str().unwrap_or("refused")
        );
    }
    let id = ProposalId::new(
        answer["cards"]["proposals"][0]["proposal"]
            .as_str()
            .context("the card names no proposal")?,
    )
    .context("a proposal id")?;
    let note = note.to_owned();
    let answer = match given {
        Given::Plain { always } => Asked::Perform {
            note,
            always: *always,
        },
        Given::Value(value) => Asked::Value {
            note,
            sealed: card_key(operator, card)?
                .seal(&id, value, &suzatary_io_local::texts::SystemEntropy)
                .map_err(anyhow::Error::msg)?,
        },
    };
    let skeleton = |operator: &Operator| -> anyhow::Result<serde_json::Value> {
        let read = operator.request(Method::Get, "/api/stores/inbox/skeleton", b"")?;
        serde_json::from_slice(&read.body).context("the inbox's skeleton")
    };
    let before = responses(&skeleton(operator)?, id.as_str());
    let at = suzatary_base::capability::Clock::now(&suzatary_io_local::clock::SystemClock);
    let objects = tapped_objects(
        &skeleton(operator)?,
        id.as_str(),
        answer,
        (at, operator.actor().clone()),
        operator.key(),
    )?;
    let posted = operator.request(
        Method::Post,
        "/api/stores/inbox/objects",
        &serde_json::to_vec(&serde_json::json!({ "objects": objects, "since": "", "keys": {} }))?,
    )?;
    let receipt: serde_json::Value =
        serde_json::from_slice(&posted.body).context("the tap's receipt")?;
    if let Some(why) = refusal(&receipt) {
        bail!("403 the box refused the tap: {why}");
    }
    let began = Instant::now();
    while began.elapsed() < ANSWER && responses(&skeleton(operator)?, id.as_str()) == before {
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(Tapped {
        conversation: receipt,
        request: posted.request,
    })
}

/// The public half of the key the box keeps for the card.
fn card_key(operator: &Operator, card: &ProposalRef) -> anyhow::Result<CardPublic> {
    let answered = operator.request(
        Method::Get,
        &format!(
            "/api/secretary/conversations/{}/proposals/{}/key",
            card.conversation, card.index
        ),
        b"",
    )?;
    let read: serde_json::Value =
        serde_json::from_slice(&answered.body).context("the card's key")?;
    CardPublic::parse(read["key"].as_str().context("the card's key")?).map_err(Into::into)
}
