//! `suzatary coding`: a coding session's two effects on this box.
//!
//! The fire is reached only by the owner's tap (`Coder` is in no effect record); the
//! poll reads `claude/` branches for a fired session's link and never merges, builds or
//! promotes one.

use crate::commands::secretary::ActingConversations;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use suzatary_base::repo_ids::RepoName;
use suzatary_io_local::clock::SystemClock;
use suzatary_io_sources::repos::Mirrors;
use suzatary_server::serve::Workers;

use suzatary_base::capability::Clock as _;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::effect_name::EffectName;
use suzatary_connect::connect::RoutineId;
use suzatary_held::leak::Matcher;
use suzatary_inbox::coding::cleared::{Cleared, Withheld};
use suzatary_inbox::coding::{Fired, Link, Task};
use suzatary_services::repos::Visibility;

use crate::commands::door::Lists;
use suzatary_inbox::secretary::responded::{Done, Performed, Tried};
use suzatary_io_access::routine::{Endpoint, FireError};
use suzatary_io_access::secrets::Resolves;
use suzatary_io_chains::conversations::ConversationStores;
use suzatary_topics::secretary::coding::Advanced;

use crate::instance::Instance;

/// How often the server polls while any session is fired or reported.
pub const EVERY: Duration = Duration::from_mins(10);

/// `suzatary coding`.
#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(subcommand)]
    command: Verb,
}

#[derive(Debug, clap::Subcommand)]
enum Verb {
    /// Read the `claude/` branches once and move every session a link or merge speaks for.
    Poll {
        /// Move nothing: print each waiting session with its link, each branch seen, and how
        /// the poll reads each session.
        #[arg(long)]
        explain: bool,
    },
}

pub enum Firing {
    /// The instance declares no `[coding]`: a tap is refused in words.
    Undeclared,
    /// The routine's fire endpoint at `base`, its token resolved through `secrets` at each
    /// fire; a test points `base` at a loopback server.
    Endpoint {
        base: String,
        routine: RoutineId,
        /// Where the token is read from: secretspec.
        secrets: Arc<dyn Resolves + Send + Sync>,
        audience: Audience,
    },
}

/// A value read afresh at each call; `Err` says why it could not be read.
pub type Reading<T> = Arc<dyn Fn() -> Result<T, String> + Send + Sync>;

/// The repository a session pushes to, and how each fire reads who can read it and what the
/// deployment keeps private.
pub struct Audience {
    pub repo: RepoName,
    /// Its visibility, as the secretary's repositories read it.
    pub visibility: Reading<Visibility>,
    /// The leak guard's matcher over the deployment's term lists, as door 1 reads them.
    pub terms: Reading<Matcher>,
}

impl Audience {
    fn of(instance: &Instance, repo: &RepoName) -> Self {
        let (mirrors, named) = (crate::interpreters::mirrors(instance), repo.clone());
        let lists = Lists::of(&instance.local, instance.code(), &instance.path);
        Audience {
            repo: repo.clone(),
            visibility: Arc::new(move || {
                mirrors
                    .visibility(&named)
                    .map_err(|failed| failed.to_string())
            }),
            terms: Arc::new(move || lists.matcher()),
        }
    }

    fn clear(&self, task: &Task) -> Result<Cleared, Withheld> {
        Cleared::of(&self.repo, task, (self.visibility)(), || (self.terms)())
    }
}

impl Firing {
    #[must_use]
    pub fn of(instance: &Instance) -> Self {
        instance
            .deployment
            .coding
            .as_ref()
            .map_or(Self::Undeclared, |coding| Self::Endpoint {
                base: suzatary_io_access::routine::API.to_owned(),
                routine: coding.routine.clone(),
                secrets: Arc::new(instance.secrets()),
                audience: Audience::of(instance, &coding.repo),
            })
    }

    fn fire(&self, task: &Task, effect: &EffectName) -> Result<Fired, Performed> {
        match self {
            Self::Undeclared => Err(Performed::Tried(Tried::NotSent {
                reason: "this deployment declares no [coding] routine; nothing was started"
                    .to_owned(),
            })),
            Self::Endpoint {
                base,
                routine,
                secrets,
                audience,
            } => {
                let cleared = audience.clear(task).map_err(|withheld| {
                    Performed::Tried(Tried::NotSent {
                        reason: withheld.to_string(),
                    })
                })?;
                let link = Link::of(effect);
                Endpoint::resolve_over(
                    base.clone(),
                    routine.clone(),
                    secrets.as_ref(),
                    suzatary_io_access::http::Ureq::new(),
                )
                .and_then(|endpoint| endpoint.fire(&cleared, link))
                .map_err(|failed| failed_fire(&failed))
            }
        }
    }
}

/// Classify a failed fire by whether a session may still have started: a 4xx-shaped
/// refusal started none, while a lost connection, a 5xx or an unreadable 2xx may have.
fn failed_fire(failed: &FireError) -> Performed {
    let reason = failed.to_string();
    match failed {
        FireError::NoToken
        | FireError::Locked(_)
        | FireError::Unauthorized(_)
        | FireError::Throttled(_)
        | FireError::Refused { status: ..500, .. } => Performed::Tried(Tried::NotSent { reason }),
        FireError::Unreachable(_) | FireError::Refused { .. } | FireError::Malformed(_) => {
            Performed::Tried(Tried::NotSent {
                reason: format!("a session may have started: {reason}"),
            })
        }
    }
}

pub struct Coder {
    pub firing: Firing,
    /// The conversations a session's lines are written into: the server's own handle.
    pub conversations: ActingConversations,
}

impl Coder {
    /// Fire the routine with `task` and nothing else, write the session's first line,
    /// and answer the outcome the tap records; a refusal is an outcome in words.
    #[must_use]
    pub fn start(
        &self,
        (id, index): (&ConversationId, usize),
        effect: &EffectName,
        task: &Task,
    ) -> Performed {
        let fired = match self.firing.fire(task, effect) {
            Ok(fired) => fired,
            Err(failed) => return failed,
        };
        let link = fired.link.clone();
        match suzatary_topics::secretary::coding::fired(
            self.conversations.conversations(),
            id,
            index,
            fired,
            SystemClock.now(),
        ) {
            Ok(_) => Performed::Done(Done::Acted {
                what: format!("started a coding session; its branch carries the link {link}"),
            }),
            // The session is running either way, so the outcome still names it.
            Err(refused) => Performed::Done(Done::Acted {
                what: format!(
                    "started a coding session; its branch carries the link {link}, but its line \
                     was not written: {}",
                    refused.message()
                ),
            }),
        }
    }
}

/// One poll: nothing is fetched while no session waits; otherwise the `claude/`
/// branches are read once and every session they speak for moves.
pub fn poll(
    conversations: &ConversationStores,
    mirrors: &Mirrors,
    repo: &RepoName,
) -> anyhow::Result<Vec<Advanced>> {
    let waiting = waiting(conversations)?;
    if waiting.is_empty() {
        tracing::debug!("coding poll: no session waits, so nothing is fetched");
        return Ok(Vec::new());
    }
    let seen = seen(mirrors, repo)?;
    for line in suzatary_topics::secretary::coding::explained(&waiting, &seen) {
        tracing::debug!("coding poll: {line}");
    }
    suzatary_topics::secretary::coding::advance(
        conversations.conversations(),
        &seen,
        SystemClock.now(),
    )
    .map_err(|refused| anyhow::anyhow!("{}", refused.message()))
}

fn waiting(conversations: &ConversationStores) -> anyhow::Result<Vec<Advanced>> {
    suzatary_topics::secretary::coding::waiting(conversations.conversations())
        .map_err(|refused| anyhow::anyhow!("{}", refused.message()))
}

/// Every `claude/` branch of `repo`, as the mirror holds it after a fetch.
fn seen(mirrors: &Mirrors, repo: &RepoName) -> anyhow::Result<Vec<suzatary_inbox::coding::Seen>> {
    mirrors
        .seen(repo)
        .map_err(|failed| anyhow::anyhow!("reading {repo}: {failed}"))
}

/// What `suzatary coding poll --explain` prints. It moves nothing; it fetches the mirror as a
/// poll would, and reads the branches even while no session waits.
pub fn explain(
    conversations: &ConversationStores,
    mirrors: &Mirrors,
    repo: &RepoName,
) -> anyhow::Result<Vec<String>> {
    Ok(suzatary_topics::secretary::coding::explained(
        &waiting(conversations)?,
        &seen(mirrors, repo)?,
    ))
}

/// The server's poll, every [`EVERY`], one [`poll_once`] a tick.
pub async fn polling(
    conversations: ActingConversations,
    mirrors: Arc<Mirrors>,
    repo: RepoName,
    workers: Arc<Workers>,
) {
    let mut every = tokio::time::interval(EVERY);
    loop {
        every.tick().await;
        poll_once(conversations, &mirrors, &repo, &workers).await;
    }
}

/// One tick of the server's poll, off the async threads: each session moved wakes its
/// conversation's page, and a poll that fails or panics is logged and answers how many
/// sessions moved (none), so the server and the next tick go on.
pub async fn poll_once(
    conversations: ActingConversations,
    mirrors: &Arc<Mirrors>,
    repo: &RepoName,
    workers: &Workers,
) -> usize {
    let (mirrors, repo) = (Arc::clone(mirrors), repo.clone());
    match tokio::task::spawn_blocking(move || poll(conversations, &mirrors, &repo)).await {
        Ok(Ok(moved)) => {
            for advanced in &moved {
                tracing::info!(
                    conversation = %advanced.proposal.conversation,
                    proposal = advanced.proposal.index,
                    state = advanced.session.word(),
                    "coding session moved"
                );
                workers.announce(&advanced.proposal.conversation);
            }
            moved.len()
        }
        Ok(Err(failed)) => {
            tracing::warn!(
                "coding poll: {}",
                suzatary_held::excerpt::Excerpt::of(&format!("{failed:#}"))
            );
            0
        }
        Err(panicked) => {
            tracing::warn!("coding poll: {panicked}");
            0
        }
    }
}

/// Spawn the server's poll when `[coding]` names a routine, reading the server's own `conversations`.
pub(crate) fn spawn_polling(
    instance: &Instance,
    conversations: ActingConversations,
    workers: &Arc<Workers>,
) {
    if let Some(coding) = &instance.deployment.coding {
        tokio::spawn(polling(
            conversations,
            crate::interpreters::mirrors(instance),
            coding.repo.clone(),
            Arc::clone(workers),
        ));
    }
}

pub fn run(path: &Path, args: &Args) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    let Verb::Poll {
        explain: explaining,
    } = args.command;
    let coding =
        instance.deployment.coding.clone().ok_or_else(|| {
            anyhow::anyhow!("{}: no [coding] routine is declared", path.display())
        })?;
    let (conversations, mirrors) = (
        instance.conversation_stores(),
        crate::interpreters::mirrors(&instance),
    );
    if explaining {
        for line in explain(&conversations, &mirrors, &coding.repo)? {
            println!("{line}");
        }
        return Ok(());
    }
    let moved = poll(&conversations, &mirrors, &coding.repo)?;
    if moved.is_empty() {
        println!("no session moved; `suzatary coding poll --explain` says why");
    }
    for advanced in moved {
        println!(
            "{} proposal {}: {}",
            advanced.proposal.conversation,
            advanced.proposal.index,
            advanced.session.word()
        );
    }
    Ok(())
}
