//! The secretary's stores as replicas a tab holds. Who writes each is its row's (`Kind::writer`):
//! the box alone, or a tab too, each object signed by its device and taken by the store's rule.

use crate::server::Server;
use axum::Json;
use axum::response::{IntoResponse as _, Response};
use suzatary_api::wire::{StoreName, WrittenName};
use suzatary_api::{query, routes, wire};
use suzatary_base::refusal::Refusal;
use suzatary_lines::parts::part;
use suzatary_lines::secretary::lines_rule::SlotKeys;
use suzatary_lines::wire::lines::ReceiptPayload;
use suzatary_store::admission::Beside;
use suzatary_store::store::{Prodrome, StoreError};
use suzatary_stores::asks::AskEvent;

use super::Chained;
use super::call::Call;
use super::chain::Literals;
use super::guard::{Poster, Reader};
use super::params::{Asked, Params};
use super::reply::Immutable;
use prodrome_data::event;
use prodrome_data::event::Hash;
use prodrome_data::schema::Schema;
use suzatary_base::refusal;
use suzatary_lines::secretary::line_event;
use suzatary_lines::secretary::sent_files::sent_by;

/// # Errors
/// [`Refusal::not_found`] for a name that is no store's.
pub(crate) fn named(segment: &str) -> Result<StoreName, Refusal> {
    if let Some(store) = StoreName::ALL
        .into_iter()
        .find(|store| store.kind().name() == segment)
    {
        return Ok(store);
    }
    Err(Refusal::not_found(format!(
        "a tab holds the inbox, the lines, the topics, the topic aliases and the asks, not {}",
        refusal::shown(segment)
    )))
}

/// What the box asks of every store alike, whatever its schema.
trait Replica {
    fn tips(&self) -> Result<Vec<Hash>, StoreError>;
    fn sizes(&self, names: &[Hash]) -> Result<Vec<Option<usize>>, StoreError>;
}

impl<E: Schema> Replica for &dyn Prodrome<E> {
    fn tips(&self) -> Result<Vec<Hash>, StoreError> {
        (**self).tips()
    }

    fn sizes(&self, names: &[Hash]) -> Result<Vec<Option<usize>>, StoreError> {
        (**self).sizes(names)
    }
}

fn at<'a>(
    store: StoreName,
    caps: &Server<'a>,
    asks: &'a dyn Prodrome<AskEvent>,
) -> Box<dyn Replica + 'a> {
    match store {
        StoreName::Inbox => Box::new(caps.secretary.inbox),
        StoreName::Lines => Box::new(caps.secretary.conversations.lines),
        StoreName::Topics => Box::new(caps.secretary.topics.memberships),
        StoreName::TopicAliases => Box::new(caps.secretary.topics.aliases),
        StoreName::Asks => Box::new(asks),
    }
}

/// A store's heads, sorted.
pub(crate) fn heads(
    store: StoreName,
    caps: &Server<'_>,
    asks: &dyn Prodrome<AskEvent>,
) -> Result<Vec<String>, StoreError> {
    let tips = at(store, caps, asks).tips()?;
    let mut heads: Vec<String> = tips.iter().map(|h| h.to_hex()).collect();
    heads.sort();
    Ok(heads)
}

/// Whether some store holds each of `names`, in their order. A store that cannot be read holds
/// none, as a chain that cannot: its own reads say why.
pub(crate) fn hold(names: &[Hash], caps: &Server<'_>, asks: &dyn Prodrome<AskEvent>) -> Vec<bool> {
    let mut held = vec![false; names.len()];
    for store in StoreName::ALL {
        if let Ok(sizes) = at(store, caps, asks).sizes(names) {
            for (held, size) in held.iter_mut().zip(sizes) {
                *held |= size.is_some();
            }
        }
    }
    held
}

/// A store a replica pulls whole, by its objects: every one but the lines and the inbox, pulled by
/// skeleton.
enum Pulled {
    Topics,
    TopicAliases,
    Asks,
}

pub(crate) struct Since {
    store: Pulled,
    since: prodrome_store::store::frontier::Since,
}

impl Params for Since {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        let store = match named(asked.segment("store")?)? {
            StoreName::Topics => Pulled::Topics,
            StoreName::TopicAliases => Pulled::TopicAliases,
            StoreName::Asks => Pulled::Asks,
            StoreName::Inbox | StoreName::Lines => {
                return Err(Refusal::not_found(
                    "the inbox and the lines are pulled by their skeleton: GET /api/stores/<store>/skeleton",
                ));
            }
        };
        Ok(Self {
            store,
            since: query::since(asked.query("since"))?,
        })
    }
}

/// `GET /api/stores/<store>/objects?since=<frontier>`: a piece of what that frontier lacks.
pub(crate) fn objects(call: &Call<Reader, Since, ()>) -> Result<Json<wire::StorePayload>, Refusal> {
    let caps = call.state.first.caps;
    let Since { store, since } = &call.params;
    let (books, now) = (call.state.books(), caps.secretary.clock.now());
    let cut = routes::Cut::piece();
    match store {
        Pulled::Topics => {
            routes::store_objects_since(caps.secretary.topics.memberships, since, books, now, cut)
        }
        Pulled::TopicAliases => {
            routes::store_objects_since(caps.secretary.topics.aliases, since, books, now, cut)
        }
        Pulled::Asks => routes::store_objects_since(&*call.state.asks, since, books, now, cut),
    }
    .map(Json)
}

/// A store a tab writes, as its row says (`Kind::writer`).
pub(crate) struct Written(WrittenName);

impl Params for Written {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        // A page posts only to a store its build writes: one this box does not keep is another
        // build's, and the page posts it again once they agree.
        let store = named(asked.segment("store")?).map_err(|refused| {
            if refused.status() == refusal::Status::NotFound {
                Refusal::other_build(format!(
                    "this box runs another build: {}; it goes again once the box and this page agree",
                    refused.message()
                ))
            } else {
                refused
            }
        })?;
        WrittenName::named(store.kind().name())
            .map(Self)
            .ok_or_else(|| {
                Refusal::method_not_allowed(format!(
                    "the box alone writes the {}",
                    store.kind().name()
                ))
            })
    }
}

/// A post's own fault is answered 422, never 400: a 400 is what a box of another build answers a
/// body it does not read, so the page holds those lines for later and refuses for good only on
/// this build's word.
fn beside<B: Beside>(literals: &Literals) -> Result<B, Refusal> {
    B::parse(&literals.keys).map_err(Refusal::unprocessable)
}

/// The taps of `posted`, each to the door of the Inbox.
pub(super) fn take_taps(
    state: &super::State,
    writer: routes::Writer<'_>,
    posted: &routes::Posted<'_>,
) -> Result<ReceiptPayload, Refusal> {
    let secretary = &state.first.caps.secretary;
    let seats = routes::Beside {
        posted: &(),
        keep: &|_: &[Hash]| Ok(()),
        world: writer.root,
    };
    let recording = routes::Recording {
        asks: &*state.asks,
        at: secretary.clock.now(),
    };
    let receipt = routes::receive_changes(
        secretary.inbox,
        posted,
        &seats,
        state.books(),
        writer,
        recording,
    )?;
    state.tapped();
    Ok(receipt)
}

/// `POST /api/stores/<store>/objects`: each change taken only beside a trusted signature and where
/// the rule its row names takes it; the lines keep a taken line's keys before they take the line,
/// and no key of a line they refuse.
pub(crate) fn take(
    call: &Call<Poster, Written, Literals>,
) -> Result<Json<ReceiptPayload>, Refusal> {
    let caps = call.state.first.caps;
    let topics = caps.secretary.topics;
    let chains = call.state.keeping();
    let (posted, books) = (&call.body.posted(), call.state.books());
    let writer = routes::Writer {
        actor: &call.guard.0,
        chains: &chains,
        root: &call.chain.policy.root,
    };
    let recording = routes::Recording {
        asks: &*call.state.asks,
        at: caps.secretary.clock.now(),
    };
    let keyless = || beside::<()>(&call.body);
    let nothing = |_: &[Hash]| Ok(());
    match call.params.0 {
        WrittenName::Inbox => {
            keyless()?;
            take_taps(&call.state, writer, posted)
        }
        WrittenName::Lines => take_lines(call, books, writer, recording),
        WrittenName::Topics => {
            let shared = routes::Beside {
                posted: &keyless()?,
                keep: &nothing,
                world: &(),
            };
            let memberships = topics.memberships;
            routes::receive_changes(memberships, posted, &shared, books, writer, recording)
        }
        WrittenName::TopicAliases => {
            let shared = routes::Beside {
                posted: &keyless()?,
                keep: &nothing,
                world: &(),
            };
            let aliases = topics.aliases;
            routes::receive_changes(aliases, posted, &shared, books, writer, recording)
        }
        WrittenName::Asks => {
            let seats = routes::Beside {
                posted: &keyless()?,
                keep: &nothing,
                world: &(),
            };
            let receipt = routes::receive_changes(
                &*call.state.asks,
                posted,
                &seats,
                books,
                writer,
                recording,
            )?;
            call.state.tapped();
            Ok(receipt)
        }
    }
    .map(Json)
}

/// A post to the lines: the keys beside it and the marks of the files it sends are kept for the
/// lines taken alone, and what a taken erasure or question starts is started.
fn take_lines(
    call: &Call<Poster, Written, Literals>,
    books: routes::Books<'_>,
    writer: routes::Writer<'_>,
    recording: routes::Recording<'_>,
) -> Result<ReceiptPayload, Refusal> {
    let caps = call.state.first.caps;
    let conversations = caps.secretary.conversations;
    let keys = beside::<SlotKeys>(&call.body)?;
    // Keys travel beside the post's lines and nothing else: the rule opens a line's slots
    // with them, and only a taken line's are kept.
    let lines = posted_lines(&call.body.objects);
    if let Some(stray) = keys.names().find(|name| !lines.contains(*name)) {
        return Err(Refusal::unprocessable(format!(
            "keys are posted beside {stray}, which is no line of this post"
        )));
    }
    let keep = |taken: &[Hash]| -> Result<(), Refusal> {
        for name in taken.iter().filter(|name| lines.contains(*name)) {
            for key in keys.of(name) {
                conversations.keys.set(&key.name(), key)?;
            }
        }
        for (_, line) in lines_of(&call.body.objects).filter(|(name, _)| taken.contains(name)) {
            for file in sent_by(&line) {
                conversations.uploads.sent(file)?;
            }
        }
        Ok(())
    };
    let world: &dyn suzatary_lines::secretary::lines_rule::World = &Beyond {
        root: call.chain.policy.root.clone(),
        uploads: call.state.uploads.clone(),
        now: caps.secretary.clock.now(),
        release: caps.secretary.configuration.release(),
    };
    let beside = routes::Beside {
        posted: &keys,
        keep: &keep,
        world,
    };
    let lines = conversations.lines;
    let receipt = routes::receive_changes(
        lines,
        &call.body.posted(),
        &beside,
        books,
        writer,
        recording,
    )?;
    erased(&call.state, &call.body.objects, &receipt);
    woken(&call.state, &call.body.objects, &receipt);
    Ok(receipt)
}

/// What the lines' rule reads beyond the lines: the deployment's root key, whose lines are the
/// operator's, the uploads a person's turn names, and the release whose templates a set-up line
/// may name.
struct Beyond {
    root: prodrome_data::sign::PublicKey,
    uploads: Option<std::sync::Arc<super::Uploads>>,
    now: prodrome_data::literal::Datetime,
    release: suzatary_services::plugin::Release,
}

impl suzatary_lines::secretary::lines_rule::World for Beyond {
    fn now(&self) -> prodrome_data::literal::Datetime {
        self.now
    }

    fn release(&self) -> &suzatary_services::plugin::Release {
        &self.release
    }

    fn seat(
        &self,
        signer: &prodrome_data::sign::PublicKey,
    ) -> suzatary_signatures::signatures::Seat {
        suzatary_signatures::signatures::Seat::of_signer(signer, &self.root)
    }

    fn upload(
        &self,
        id: &suzatary_held::attachment::AttachmentId,
    ) -> Result<Option<suzatary_lines::secretary::lines_rule::Upload>, String> {
        use suzatary_io_local::attachments::Stored;
        use suzatary_lines::secretary::lines_rule::Upload;
        let Some(uploads) = &self.uploads else {
            return Ok(None);
        };
        Ok(uploads
            .store
            .attachment(id)
            .map_err(|failed| failed.to_string())?
            .map(|stored| match stored {
                Stored::Here { attachment, .. } => Upload::Here(attachment),
                Stored::Private { attachment, .. } => Upload::Private(attachment),
            }))
    }
}

/// The name of every line `posted` holds, a `Change` of the lines; never a signature.
fn posted_lines(posted: &[String]) -> std::collections::BTreeSet<Hash> {
    posted
        .iter()
        .filter_map(|literal| {
            let envelope = event::parse_envelope::<line_event::LineEvent>(
                &line_event::LineVocabulary,
                literal,
            )
            .ok()?;
            matches!(envelope, event::Envelope::Change(_)).then(|| event::seal_hash(&envelope))
        })
        .collect()
}

/// The lines among `posted`, each beside its name; a signature and a line that does not read are
/// passed over, the rule having judged both.
fn lines_of(posted: &[String]) -> impl Iterator<Item = (Hash, line_event::LineEvent)> {
    let vocabulary = line_event::LineVocabulary;
    posted.iter().filter_map(move |literal| {
        let envelope = event::parse_envelope::<line_event::LineEvent>(&vocabulary, literal).ok()?;
        let name = event::seal_hash(&envelope);
        Some((name, envelope.event()?.clone()))
    })
}

/// Each conversation a taken line is in told to its worker, so what the line starts is written;
/// and for a taken stop, each round the stop's line ended told to stop.
fn woken(state: &super::State, posted: &[String], receipt: &ReceiptPayload) {
    let mut conversations = std::collections::BTreeSet::new();
    for (name, line) in lines_of(posted) {
        if !receipt.adopted.iter().any(|n| *n == name.to_hex()) {
            continue;
        }
        if let suzatary_lines::secretary::line_shape::LineShape::Stopped { .. } = line.shape() {
            super::conversation_worker::Workers::stopped(
                std::sync::Arc::new(state.clone()),
                line.conversation(),
                name,
                line.actor().clone(),
            );
        }
        conversations.insert(line.conversation().clone());
    }
    for id in &conversations {
        state.heard(id);
    }
}

/// What the box does once it holds an erasure of words, whether the post adopted it or found it
/// held: the round running in its conversation stops, the keys of the erased words are destroyed,
/// and the copies that read them go (the summaries and the upload index). Each step reads the lines
/// the box holds and removes what they say is dead, so a post repeated, or made again after a crash
/// between the line and the deletion, finds nothing left to do.
fn erased(state: &super::State, posted: &[String], receipt: &ReceiptPayload) {
    use suzatary_lines::secretary::line_shape::LineShape;
    let held = |name: &Hash| {
        receipt
            .adopted
            .iter()
            .chain(&receipt.already)
            .any(|n| *n == name.to_hex())
    };
    let mut erasures = lines_of(posted)
        .filter(|(name, line)| held(name) && matches!(line.shape(), LineShape::Erased { .. }))
        .peekable();
    if erasures.peek().is_none() {
        return;
    }
    let caps = state.first.caps;
    for (_, line) in erasures {
        state
            .workers
            .halt_round(line.conversation(), line.actor().clone());
    }
    if let Err(failed) = suzatary_lines::secretary::transcript::sweep(caps.secretary.conversations)
    {
        tracing::warn!("secretary: the sweep after an erasure left something: {failed}");
    }
    caps.secretary.memories.sweep_after_write();
    if let Err(failed) = suzatary_secretary::secretary::file_search::reindex(
        caps.secretary.conversations,
        caps.secretary.upload_index,
    ) {
        tracing::warn!(
            "secretary: reindexing the uploads after an erasure: {}",
            failed.message()
        );
    }
}

pub(crate) struct SkeletonSince(prodrome_store::store::frontier::Since);

impl Params for SkeletonSince {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        query::since(asked.query("since")).map(Self)
    }
}

/// `GET /api/stores/lines/skeleton?since=<frontier>`: what the replica lacks, without literals.
pub(crate) fn skeleton(
    call: &Call<Reader, SkeletonSince, ()>,
) -> Result<Json<suzatary_lines::wire::lines::SkeletonPayload>, Refusal> {
    let caps = call.state.first.caps;
    routes::lines_skeleton(
        caps.secretary.conversations,
        &call.params.0,
        call.state.books(),
        caps.secretary.clock.now(),
        routes::Cut::piece(),
    )
    .map(Json)
}

/// `GET /api/stores/inbox/skeleton?since=<frontier>`: what the replica lacks, without literals.
pub(crate) fn inbox_skeleton(
    call: &Call<Reader, SkeletonSince, ()>,
) -> Result<Json<suzatary_inbox::wire::skeleton::InboxSkeleton>, Refusal> {
    let caps = call.state.first.caps;
    routes::inbox_skeleton(
        caps.secretary.inbox,
        &call.params.0,
        call.state.books(),
        caps.secretary.clock.now(),
        routes::Cut::piece(),
    )
    .map(Json)
}

pub(crate) struct Wanted {
    store: StoreName,
    hashes: query::Hashes,
}

impl Params for Wanted {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        Ok(Self {
            store: named(asked.segment("store")?)?,
            hashes: query::Hashes::parse(asked.query("hashes"))?,
        })
    }
}

/// `GET /api/stores/<store>/content?hashes=<hashes>`: those objects' literals, kept for good but
/// the lines', since a kept line would hold its dead words on the device after its key retires.
pub(crate) fn content(call: &Call<Reader, Wanted, ()>) -> Result<Response, Refusal> {
    let caps = call.state.first.caps;
    let Wanted { store, hashes } = &call.params;
    let kept = |answer: wire::ContentPayload| Immutable(Json(answer)).into_response();
    match store {
        StoreName::Inbox => routes::content(caps.secretary.inbox, hashes).map(kept),
        StoreName::Lines => routes::lines_content(caps.secretary.conversations, hashes)
            .map(|answer| Json(answer).into_response()),
        StoreName::Topics => routes::content(caps.secretary.topics.memberships, hashes).map(kept),
        StoreName::TopicAliases => routes::content(caps.secretary.topics.aliases, hashes).map(kept),
        StoreName::Asks => routes::content(&*call.state.asks, hashes).map(kept),
    }
}

/// `GET /api/waiting`: the Inbox badge's count, without pulling the conversations.
pub(crate) fn waiting(call: &Call<Reader, (), ()>) -> Result<Json<wire::WaitingPayload>, Refusal> {
    let caps = call.state.first.caps;
    let inbox = part("inbox", || {
        suzatary_inbox::secretary::inbox::fold(caps.secretary.inbox)
    })?;
    let read = part("read", || call.state.chains_read());
    let set = part("set", || read.set(caps.secretary.clock.now()));
    let chains: Vec<_> = call
        .state
        .chains
        .values()
        .map(|chained| chained.policy.name.clone())
        .collect();
    routes::waiting(&inbox, caps.secretary.conversations.reads(), &set, &chains).map(Json)
}
