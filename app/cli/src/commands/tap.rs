//! `suzatary tap`: the operator's tap on a card, a signed `Tapped` object in a letter to the
//! Inbox, refused at its door on every card that sends mail (`suzatary_inbox::secretary::sending`),
//! because sending stays the owner's tap. A value is sealed to the card's one-time key first.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use prodrome_dag::sign::{PublicKey, Secret};
use prodrome_data::event::{Actor, Hash};
use prodrome_data::instant::instant_of;
use prodrome_data::literal::Datetime;
use prosopon::kept::Device;
use prosopon_store::proof::{Keys, Signed, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{Says, Server, Stored, server};
use prosopon_store::shelf::{Folded as _, Shelf};
use suzatary_api::wire::{DrawnAnswer, DrawnList};
use suzatary_base::capability::Entropy;
use suzatary_base::reference::ProposalRef;
use suzatary_inbox::secretary::inbox::{Fold, ProposalId};
use suzatary_inbox::secretary::inbox_event::InboxVocabulary;
use suzatary_inbox::secretary::sealed_value::CardPublic;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_io_local::texts::SystemEntropy;
use suzatary_taps::{Stand, Tap, Taps};
use suzatary_topics::wire::topics::ProposalRow;
use viewtree::replica::{Heads, Needs, Over, Store as _};
use viewtree::state::Said;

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
    println!("{}", serde_json::to_string(&tapped.card)?);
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
    pub request: Hash,
    /// The card as the box draws it after the tap.
    pub card: ProposalRow,
}

/// How long the executor is waited for to answer a tap.
const ANSWER: Duration = Duration::from_secs(15);

/// The Inbox as one device holds it, to tap a card in it: a page of the shared state with no screen.
pub struct Page(Shelf<Taps, Signed, Server>);

impl Page {
    /// The page of the device that signs as `key`, from what the box says at [`LETTERS`] to one that has nothing.
    ///
    /// # Errors
    /// The box's words are of no Inbox.
    pub fn opens(
        said: &Stored,
        actor: Actor,
        key: &Secret,
        root: PublicKey,
        entropy: &dyn Entropy,
    ) -> Result<Self, String> {
        let mut run = [0; 32];
        entropy.fill(&mut run)?;
        let writer = Writer {
            run: Run::from(run),
            actor,
            // The device is its own root: it reads its own taps before the box knows its key.
            key: Keys {
                key: key.public(),
                root: key.public(),
                roots: BTreeSet::from([root]),
            },
            epoch: 0,
        };
        let none = Device::Clearable { things: Vec::new() };
        Shelf::open(&InboxVocabulary, writer, said, &none).map(Self)
    }

    /// How each card stands, by its id.
    ///
    /// # Errors
    /// What the page holds has no honest reading.
    pub fn stands(&self) -> Result<BTreeMap<String, Stand>, String> {
        Taps::read(&self.0.read())
    }

    /// The cards that the page holds.
    ///
    /// # Errors
    /// What the page holds has no honest reading.
    pub fn inbox(&self) -> Result<Fold, String> {
        let nodes = self.0.read().dag().nodes().map_err(|e| e.to_string())?;
        Ok(Fold::of(&nodes))
    }

    /// Writes `tap` at `at` over the names that its card was drawn from, signed with `key`.
    ///
    /// # Errors
    /// The page lacks one of the names.
    pub fn taps(
        &mut self,
        tap: &Tap,
        at: Datetime,
        over: &[String],
        key: &Secret,
    ) -> Result<(), String> {
        let ms = u64::try_from(instant_of(at).and_utc().timestamp_millis())
            .map_err(|e| e.to_string())?;
        let over = Heads::from([(String::new(), over.to_vec())]);
        self.0.seal(tap, ms, Over::Named(&over))?;
        self.0.sign(key)
    }

    /// What the page posts to [`LETTERS`]: what it holds, and its taps that the box has not.
    ///
    /// # Errors
    /// What the page holds has no honest reading.
    pub fn letter(&self) -> Result<serde_json::Value, String> {
        let letters = self.0.letters()?;
        Ok(serde_json::json!({ "letter": letters.get(&server()), "needs": Needs::everything() }))
    }

    /// Takes the box's answer to a letter.
    ///
    /// # Errors
    /// The answer is of another store.
    pub fn hears(&mut self, answer: Stored) -> Result<(), String> {
        self.0.join(&server(), &Says::Server(answer)).map(drop)
    }

    /// What the box has said of each tap of the page.
    ///
    /// # Errors
    /// What the page holds has no honest reading.
    pub fn told(&self) -> Result<Vec<Said>, String> {
        let own = self.0.own()?.into_iter();
        Ok(own
            .flat_map(|own| own.standing.others.into_values())
            .collect())
    }
}

/// Where the box and a page exchange letters about the Inbox.
pub const LETTERS: &str = "/api/stores/inbox/letters";

/// The tap `given` on `card`, posted in a letter to the Inbox, and the card once the box has written of the card
/// again, or after `ANSWER`.
pub fn tap(
    operator: &Operator,
    card: &ProposalRef,
    note: &str,
    given: &Given,
) -> anyhow::Result<Tapped> {
    let row = drawn(operator, card)?;
    let id = row.proposal.clone();
    let note = note.to_owned();
    let answer = match given {
        Given::Plain { always } => TapAnswer::Perform {
            note,
            always: *always,
        },
        Given::Value(value) => TapAnswer::Value {
            note,
            sealed: card_key(operator, card)?
                .seal(&id, value, &SystemEntropy)
                .map_err(anyhow::Error::msg)?,
        },
    };
    // Read after the card was drawn, so the page holds everything that the drawing was made from.
    let said = operator.request(Method::Get, LETTERS, b"")?;
    let mut page = Page::opens(
        &serde_json::from_slice(&said.body).context("the Inbox")?,
        operator.actor().clone(),
        operator.key(),
        operator.key().public(),
        &SystemEntropy,
    )
    .map_err(anyhow::Error::msg)?;
    let at = suzatary_base::capability::Clock::now(&suzatary_io_local::clock::SystemClock);
    let tap = Tap {
        proposal: id.clone(),
        answer,
    };
    page.taps(&tap, at, &row.over, operator.key())
        .map_err(anyhow::Error::msg)?;
    let request = exchanges(operator, &mut page)?;
    let told = page.told().map_err(anyhow::Error::msg)?;
    for said in told {
        match said {
            Said::Refused { words } => bail!("403 the box refused the tap: {words}"),
            Said::Waits | Said::NotYet => {
                bail!("403 the box took no tap: it does not trust the key of this terminal")
            }
            Said::Has => {}
        }
    }
    let began = Instant::now();
    while began.elapsed() < ANSWER && still(&page, &id, &row.over)? {
        std::thread::sleep(Duration::from_millis(100));
        exchanges(operator, &mut page)?;
    }
    Ok(Tapped {
        card: drawn(operator, card)?,
        request,
    })
}

/// The card as the box draws it now.
fn drawn(operator: &Operator, card: &ProposalRef) -> anyhow::Result<ProposalRow> {
    let read = operator.request(
        Method::Get,
        &format!(
            "/api/secretary/drawn?of={}:{}",
            card.conversation, card.index
        ),
        b"",
    )?;
    let read: DrawnList = serde_json::from_slice(&read.body).context("the drawn card")?;
    match read.answers.into_iter().next().context("no drawn card")? {
        DrawnAnswer::Drawn { cards } => {
            let card = cards.proposals.into_iter().next().context("no card")?;
            Ok(card.row)
        }
        DrawnAnswer::Refused { status, message } => bail!("{status} drawing the card: {message}"),
    }
}

/// Whether the box has written nothing of the card since it was drawn from `over`.
fn still(page: &Page, id: &ProposalId, over: &[String]) -> anyhow::Result<bool> {
    let stands = page.stands().map_err(anyhow::Error::msg)?;
    Ok(stands
        .get(id.as_str())
        .is_some_and(|stand| stand.drew(over)))
}

/// One letter to the box and its answer, and the name of the request that carried it.
fn exchanges(operator: &Operator, page: &mut Page) -> anyhow::Result<Hash> {
    let letter = serde_json::to_vec(&page.letter().map_err(anyhow::Error::msg)?)?;
    let answered = operator.request(Method::Post, LETTERS, &letter)?;
    page.hears(serde_json::from_slice(&answered.body).context("the box's letter")?)
        .map_err(anyhow::Error::msg)?;
    Ok(answered.request)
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
