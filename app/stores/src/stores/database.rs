use std::collections::BTreeMap;

use prodrome_declared::Declared;

use super::{Kind, Store};
use crate::asks::AskEvent;
use suzatary_base::chains::ChainName;
use suzatary_digest::secretary::digest_event::DigestEvent;
use suzatary_digest::secretary::digest_line::Line;
use suzatary_health::health::plugin::PluginName;
use suzatary_held::attachment::AttachmentId;
use suzatary_held::upload::Upload;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_memory::secretary::locked_text::{KeyName, TextKey};
use suzatary_memory::secretary::memory::Fact;
use suzatary_memory::secretary::memory_event::MemoryEvent;
use suzatary_memory::secretary::salted_text::{Text, TextName};
use suzatary_record::record::ChainEvent;
use suzatary_signatures::devices::Device;
use suzatary_store::store::{Doc, Gets, Lists, Log, Prodrome};
use suzatary_todo::decisions::DecisionEvent;
use suzatary_topics::secretary::topics::reading::{AliasEvent, MembershipEvent};
use suzatary_triage::mail::local_state::LocalState;
use suzatary_triage::mail::state::TriageState;

/// The whole store, as one value: every chain, and the box's own stores.
#[derive(Clone)]
pub struct Database<'a> {
    /// Each chain by name, in the instance file's order of meaning.
    pub chains: BTreeMap<ChainName, &'a dyn Prodrome<ChainEvent>>,
    /// The proposals a person taps.
    pub inbox: &'a dyn Prodrome<InboxEvent>,
    /// The secretary's conversations, one prodrome keyed by conversation, every word locked.
    pub conversations: &'a dyn Prodrome<LineEvent>,
    /// The key of each slot of the conversations' words not erased: box-local and swept.
    pub line_keys: &'a dyn Doc<KeyName, TextKey>,
    /// The secretary's memory: which facts were remembered and forgotten, by id.
    pub memory: &'a dyn Prodrome<MemoryEvent>,
    /// Each standing fact's words, by the name its remembering gives them; forgetting deletes.
    pub memory_texts: &'a dyn Lists<TextName, Text<Fact>>,
    /// The digest: what was said of each node of the conversations' summary tree, by node.
    pub digests: &'a dyn Prodrome<DigestEvent>,
    /// Each summary's words, by the name its event gives them; the sweep deletes the dead.
    pub digest_texts: &'a dyn Lists<TextName, Text<Line>>,
    /// The recorded decisions: designs and plans as items, keyed by decision.
    pub decisions: &'a dyn Prodrome<DecisionEvent>,
    /// The topics on the secretary's rounds and notes.
    pub topics: &'a dyn Prodrome<MembershipEvent>,
    pub topic_aliases: &'a dyn Prodrome<AliasEvent>,
    /// The box's refusals of what a tab posted.
    pub asks: &'a dyn Prodrome<AskEvent>,
    /// What each plugin learned, by its name: a cache-tier replica rebuilt by syncing.
    pub plugins: BTreeMap<PluginName, &'a dyn Prodrome<Declared>>,
    /// The triage's dedup authority, pushed: decisions under keyed names.
    pub triage: &'a dyn Doc<(), TriageState>,
    /// What the box keeps of its mail beside the decisions, box-local and never pushed.
    pub triage_local: &'a dyn Doc<(), LocalState>,
    /// Each actor's phones.
    pub devices: &'a dyn Log<String, Device>,
    pub uploads: &'a dyn Gets<AttachmentId, Upload>,
    /// The files a verb kept for the model.
    pub kept: &'a dyn Doc<AttachmentId, Vec<u8>>,
}

/// One store's fsck: its findings, and how many of its objects this build printed again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub store: String,
    pub reprinted: usize,
    pub findings: Vec<String>,
}

impl Database<'_> {
    /// Every prodrome's fsck findings, each under its store's name. An object this build prints as
    /// another object is a finding: a device's replica rebuilds its store from the prints and
    /// refuses every write to it.
    #[must_use]
    pub fn verify(&self) -> Vec<Checked> {
        self.chains
            .iter()
            .map(|(name, chain)| {
                checked(
                    format!("{name} {}", Kind::Chain.name()),
                    *chain,
                    chain.verify(),
                )
            })
            .chain([
                found(
                    self.inbox,
                    suzatary_inbox::secretary::inbox::findings(self.inbox),
                ),
                found(
                    self.conversations,
                    suzatary_lines::secretary::transcript::findings(self.conversations, self.inbox),
                ),
                found(self.memory, self.memory.verify()),
                found(self.digests, self.digests.verify()),
                found(self.decisions, self.decisions.verify()),
                found(self.topics, self.topics.verify()),
                found(self.topic_aliases, self.topic_aliases.verify()),
                found(self.asks, self.asks.verify()),
            ])
            .chain(self.plugins.iter().map(|(name, store)| {
                checked(
                    format!("{} {name}", Kind::Plugin.name()),
                    *store,
                    store.verify(),
                )
            }))
            .collect()
    }
}

/// `findings` under the name of `store`'s kind.
fn found<E: Store>(store: &dyn Prodrome<E>, findings: Vec<String>) -> Checked {
    checked(E::KIND.name().to_owned(), store, findings)
}

/// `findings` of `store`, with each whole object of its history that this build prints as
/// another object. A husk is not printed again: its print is not its whole. Nor is a legacy
/// `Sealed` or `Woven`, which nothing writes and the Prodrome reads: its reader sorts a `Woven`'s
/// parents, so a stored one with unsorted parents prints as another object, a finding of the
/// library and not of this build.
fn checked<E: prodrome_data::schema::Schema>(
    name: String,
    store: &dyn Prodrome<E>,
    mut findings: Vec<String>,
) -> Checked {
    let reprinted = match store.graph() {
        Ok(graph) => {
            let dag = graph.dag();
            let wholes: Vec<_> = dag
                .objects()
                .iter()
                .filter(|(name, object)| {
                    !dag.husks().contains(name)
                        && !matches!(
                            object,
                            prodrome_data::event::Envelope::Sealed { .. }
                                | prodrome_data::event::Envelope::Woven { .. }
                        )
                })
                .collect();
            findings.extend(
                wholes
                    .iter()
                    .filter(|(name, object)| prodrome_data::event::seal_hash(*object) != **name)
                    .map(|(name, _)| format!("object {name} prints as another object")),
            );
            wholes.len()
        }
        Err(unread) => {
            findings.push(unread.to_string());
            0
        }
    };
    Checked {
        store: name,
        reprinted,
        findings,
    }
}
