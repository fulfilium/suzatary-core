use crate::agent::Agent;
use crate::secretary::briefings::Briefings;
use suzatary_base::capability::{Clock, Manuals};
use suzatary_connect::secrets::Secrets;
use suzatary_conversations::secretary::model::Model;
use suzatary_google::calendar::effect::Calendar;
use suzatary_held::attachment::AttachmentId;
use suzatary_mail::mail::mail_sync::MailSync;
use suzatary_mail::mail::mailbox::Mailbox;
use suzatary_record::record::ChainEvent;
use suzatary_services::drive::Drive;
use suzatary_services::repositories::Repositories;
use suzatary_services::repository::Repository;
use suzatary_services::weather::Weather;
use suzatary_services::web::Web;
use suzatary_store::store::Gets;
use suzatary_store::store::Prodrome;
use suzatary_todo::decisions::Decisions;
use suzatary_todo::render::Render;
use suzatary_triage::mail::corpus::Corpus;
use suzatary_triage::mail::junk_folder::Junk;
use suzatary_triage::mail::older_mail::OlderMail;

/// What the secretary may use: the agent's effects over the chain itself, plus a model,
/// its conversations and memory, and the owner's world read-only. Nothing here sends: its
/// only outward act is filing a proposal in the inbox, which a person taps.
///
/// ```compile_fail,E0609
/// fn push(secretary: suzatary_secretary::secretary::Secretary<'_>) { let _ = secretary.notify; }
/// ```
/// ```compile_fail,E0609
/// fn peer(secretary: suzatary_secretary::secretary::Secretary<'_>) { let _ = secretary.whois; }
/// ```
///
/// Its Drive reads and never writes: the record's port is a read port, and writing is
/// `drive::WritePort`, held by the vault alone.
///
/// ```compile_fail,E0599
/// use suzatary_services::drive::WritePort as _;
/// fn upload(secretary: suzatary_secretary::secretary::Secretary<'_>, at: &suzatary_base::drive_path::DrivePath) {
///     let _ = secretary.drive.port().upload(at, "x", b"x");
/// }
/// ```
/// ```compile_fail,E0599
/// use suzatary_services::drive::WritePort as _;
/// fn keep(secretary: suzatary_secretary::secretary::Secretary<'_>, at: &suzatary_base::drive_path::DrivePath) {
///     let _ = secretary.drive.port().keep(at, "x", b"x");
/// }
/// ```
/// ```compile_fail,E0599
/// use suzatary_services::drive::WritePort as _;
/// fn behind(secretary: suzatary_secretary::secretary::Secretary<'_>, at: &suzatary_base::drive_path::DrivePath) {
///     let _ = secretary.drive.fenced().create_folder(at, "x");
/// }
/// ```
#[derive(Clone, Copy)]
pub struct Secretary<'a> {
    /// The chain it writes to as a trusted actor.
    pub chain: &'a dyn Prodrome<ChainEvent>,
    /// The triage queue.
    pub corpus: &'a dyn Corpus,
    /// The mail index, read-only.
    pub mail: &'a dyn Mailbox,
    /// The repository's gates.
    pub repository: &'a dyn Repository,
    pub manuals: &'a dyn Manuals,
    /// Typst, for confirmed markup.
    pub render: &'a dyn Render,
    /// The instant every write is stamped with.
    pub clock: &'a dyn Clock,
    pub model: &'a dyn Model,
    /// Where each call to the model is written down, by its counts alone.
    pub journal: &'a dyn suzatary_base::call_log::Journal,
    pub conversations: suzatary_lines::secretary::conversations::Conversations<'a>,
    /// Where a proposal is filed for a person to tap.
    pub inbox: &'a dyn suzatary_store::store::Prodrome<suzatary_inbox::secretary::inbox_event::InboxEvent>,
    /// Its memory, shared by every conversation; the agent has none, so an injection
    /// cannot become durable.
    pub memories: suzatary_digest::secretary::memories::Memories<'a>,
    /// The recorded decisions: a verb reads them; only the owner's tap on a proposal writes.
    pub decisions: Decisions<'a>,
    /// The topics on its rounds and notes, box-local: the topic verbs write its suggestions.
    pub topics: suzatary_topics::secretary::topics::stores::TopicStores<'a>,
    pub briefings: &'a dyn Briefings,
    pub weather: &'a dyn Weather,
    /// The owner's calendars, read-only, in the box's clock: what a plugin learned, whose
    /// titles are other people's words. Meetings are never todos.
    pub calendar: &'a dyn Calendar,
    /// Whether each declared secret resolves, never a value.
    pub secrets: &'a dyn Secrets,
    /// The web, within the allow rules.
    pub web: &'a dyn Web,
    /// The owner's repositories, read-only.
    pub repositories: &'a dyn Repositories,
    /// The owner's Drive, within the allowed folders.
    pub drive: &'a dyn Drive,
    /// The Microsoft accounts' Junk folders, read-only.
    pub junk: &'a dyn Junk,
    /// The timer's own mail sync, started early; it reaches nothing the timer does not.
    pub sync: &'a dyn MailSync,
    /// Every source's health: mail syncs, plugin runs and links, calendars and Drive probes.
    pub health: &'a dyn suzatary_health::health::Register<suzatary_health::health::SourceKey>,
    /// The mail servers, searched for mail older than the routine sync's window.
    pub older: &'a dyn OlderMail,
    /// The owner's uploaded photos and PDFs, read-only.
    pub uploads: &'a dyn Gets<AttachmentId, suzatary_held::upload::Upload>,
    pub upload_index: &'a dyn suzatary_held::upload_index::UploadIndex,
    /// The files a verb keeps for the model.
    pub kept: &'a dyn suzatary_store::store::Doc<AttachmentId, Vec<u8>>,
    /// A PDF's text layer, which a held file's numbers are read back from.
    pub pdf: &'a dyn suzatary_held::pdf_text::PdfText,
    /// A page as a PDF file.
    pub print: &'a dyn suzatary_todo::printing::Print,
    /// The files the owner tapped Read on outside the allowed folders, as each tap read it.
    pub tapped: &'a dyn Gets<suzatary_held::held_value::HeldFile, suzatary_held::secretary::attached::Attached>,
    /// The tables the instance file declares, read-only: what a Connect card is checked against.
    pub configuration: &'a dyn suzatary_connect::settings::Configuration,
    /// The watches on mail the owner expects; a watch's only act is the sync's push.
    pub watches: &'a suzatary_triage::mail::watch::Watches,
}

impl<'a> Secretary<'a> {
    /// The agent's share of these effects.
    #[must_use]
    pub fn agent(&self) -> Agent<'a> {
        Agent {
            chain: self.chain,
            corpus: self.corpus,
            mail: self.mail,
            repository: self.repository,
            manuals: self.manuals,
            render: self.render,
            clock: self.clock,
            memory: suzatary_digest::secretary::recollection::Recollection::of(
                self.memories.reads(),
                suzatary_digest::secretary::digest_view::VIEW_BYTES,
            ),
        }
    }
}

impl<'a> Secretary<'a> {
    /// What recording a tapped decision reads and writes: the decisions, the clock, the renderer.
    #[must_use]
    pub fn decides(&self) -> (&Decisions<'a>, &'a dyn Clock, &'a dyn Render) {
        (&self.decisions, self.clock, self.render)
    }

    /// Where a card a tap asks for is filed.
    #[must_use]
    pub fn files_into(&self) -> suzatary_cards::secretary::connections::Filer<'a> {
        (self.conversations, self.inbox, self.clock)
    }
}
