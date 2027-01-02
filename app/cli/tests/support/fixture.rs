//! `suzatary-dev fixture-chain`: the end-to-end suite's small chain and `instance.toml`, served
//! by the real `suzatary serve`.
//!
//! A browser on this box is always loopback, which may not write, so the suite's writes rest
//! on `--whois-fixture`; both exist only under the `fixture` cargo feature, never deployed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use suzatary_inbox::secretary::addition::{Addition, Provenance};
use suzatary_services::plugin::{Does, Pin, Release, Whence};

use anyhow::Context as _;
use chrono::{Duration, Timelike};
use prodrome_data::event::{Actor, Hash, TodoId};
use prodrome_term::fpl::{self, PRIORITY_POWER, mk_decay, mk_flat};
use prodrome_todo::event::{mk_completed, mk_created};
use prodrome_todo::group::{Edge, Group};
use suzatary_base::capability::{Clock, Datetime};
use suzatary_connect::cast::{self, CAST};
use suzatary_connect::settings::Configuration as _;
use suzatary_io_local::clock::SystemClock;
use suzatary_record::record::{chain_vocabulary, mk_authored, mk_source, mk_subtodo};
use suzatary_store::store::{append_to, linearised};

use suzatary_base::capability::Login;
use suzatary_base::chains::ChainName;
use suzatary_digest::model_name::ModelName;
use suzatary_mail::mail::account::{MailAccount, Proton, Roster, Sync};
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_mail::mail::mail_sync::{MailSync, SyncFailure, Synced};
use suzatary_mail::mail::sync_report::{AccountSync, SyncReport};
use suzatary_mail::outcome::Outcome;

#[path = "fixture_plan.rs"]
mod plan;

use self::plan::Plan;
use crate::instance::{Chain, File, Mail, Secretary, Serving, Web};
use suzatary_conversations::secretary::model::pulled;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::proposer;
use suzatary_lines::secretary::conversations;
use suzatary_lines::secretary::transcript;

/// Loopback, the one plain-http origin browsers treat as secure, which `crypto.subtle` needs.
pub const HOST: &str = "127.0.0.1";

/// The deployment's own writer login: the default `--login`, and the only one
/// `web.act_as` maps to an actor.
pub const WRITER_LOGIN: &str = "e2e-writer@example.invalid";

const WRITER_ACTOR: &str = CAST.owner.actor;

/// A login this deployment has never heard of, so every write is refused for the real reason.
const READER_LOGIN: &str = "e2e-reader@example.invalid";

/// The fixture's two signing seeds (SPEC law 42): test values, nobody's keys.
/// `scripts/web-e2e.sh` exports them under `SUZATARY_BOX_KEY` and `SUZATARY_AGENT_KEY`, so every
/// server and the suite resolve them as secretspec would; a guard test pins the two agree.
pub const BOX_SEED: &str = "e2e0000000000000000000000000000000000000000000000000000000000b0c";
pub const AGENT_SEED: &str = "e2e0000000000000000000000000000000000000000000000000000000000a9e";

/// The fixture's root key, the public half of [`BOX_SEED`].
pub(super) fn fixture_root() -> prodrome_data::sign::PublicKey {
    prodrome_dag::sign::Secret::new(BOX_SEED)
        .expect("the fixture's seed is a seed")
        .public()
}

/// The fixture's keys, as a box's first writer holds them: the root's, the box's and the agent's.
pub(super) fn fixture_signers() -> anyhow::Result<suzatary_signatures::signatures::Signers> {
    Ok(suzatary_signatures::signatures::Signers::Held(
        suzatary_signatures::signatures::BoxKeys::of(
            &fixture_root(),
            &suzatary_base::capability::Secret::new(BOX_SEED),
            &suzatary_base::capability::Secret::new(AGENT_SEED),
        )?,
    ))
}

/// The name of the secret the fixture's standing secret card asks for: the coding routine's
/// token, which the writing server's `[coding]` declares.
pub const SECRET_ASK_KEY: &str = suzatary_connect::connect::ROUTINE_TOKEN;
/// The one calendar link `--settings` declares, on the `ics` plugin, which nothing stores.
pub const SETTINGS_CALENDAR_LINK: &str = "PLUGIN_ICS_WORK";
/// The `[[plugins]]` table `--settings` appends, as an operator adds one by hand: `File` never
/// writes a plugin back. It is pinned to the fixture's release (`fixture_bundles`).
fn settings_calendar() -> String {
    let pin = calendar_pin();
    format!(
        "\n[[plugins]]\nname = \"ics\"\n{}\
         origins = [\"https://calendar.example.test\"]\ncredentials = [\"PLUGIN_ICS_WORK\"]\n",
        spelled(&pin)
    )
}

/// The `fcm` sink's table `--settings` appends, so that Settings offers the Firebase sender.
fn settings_fcm() -> String {
    format!(
        "\n[[plugins]]\nname = \"fcm\"\n{}origins = [\"https://fcm.example.test\"]\n",
        spelled(&fcm_pin())
    )
}

fn fcm() -> suzatary_health::health::plugin::PluginName {
    suzatary_health::health::plugin::PluginName::known("fcm")
}

fn pager_pin() -> Pin {
    Pin::of_nothing(Whence::parse("data:plugins/pager").expect("a bundle in the data repository"))
}

fn fcm_pin() -> Pin {
    Pin::of_nothing(Whence::parse("data:plugins/fcm").expect("a bundle in the data repository"))
}

fn adding_pin() -> Pin {
    Pin::of_nothing(Whence::parse("data:plugins/adding").expect("a bundle in the data repository"))
}

fn ics() -> suzatary_health::health::plugin::PluginName {
    suzatary_health::health::plugin::PluginName::known("ics")
}

fn gmail() -> suzatary_health::health::plugin::PluginName {
    suzatary_health::health::plugin::PluginName::known("gmail")
}

/// A bundle whose setup declares an authorization-code client, as the Google bundle does.
const GMAIL_BUNDLE: &str = r#"
name = "gmail"
component = "gmail.wasm"
schema = "gmail.schema"

[setup]
group = "mail"
title = "a Gmail account"
origins = ["https://api.example.test"]
params = [{ name = "address", kind = "address" }]
steps = [
  { consent = "PLUGIN_GMAIL_ACCOUNT", flow = { kind = "auth-code", authorize = "https://auth.example.test/authorize", token = "https://auth.example.test/token", client-id = "PLUGIN_GMAIL_CLIENT_ID", client-secret = "PLUGIN_GMAIL_CLIENT_SECRET", parts = [{ name = "mail", sentence = "its mail", scopes = ["https://api.example.test/mail"] }] }, purpose = ["read", "send"], parts = ["mail"], origin = "https://api.example.test", paths = ["/mail/v1/"], label = "sign in", text = "Sign in." },
  { oauth-client = "PLUGIN_GMAIL_ACCOUNT", label = "the Gmail OAuth client", text = "In the provider's console, make a web client and paste its id and its secret into the two cards." },
]
"#;

/// The two Gmail tables `--connected gmail` appends: one named as its bundle and one named
/// otherwise, both signing in as the bundle's one client.
fn gmail_tables() -> String {
    let pin = Pin::of_nothing(Whence::Release(gmail()));
    ["gmail", "gmail2"]
        .map(|name| {
            format!(
                "\n[[plugins]]\nname = \"{name}\"\n{}\
                 origins = [\"https://api.example.test\"]\n{}",
                spelled(&pin),
                gmail_grant(name)
            )
        })
        .concat()
}

/// The grant of the table `name`, signed in as the Gmail bundle's client.
fn gmail_grant(name: &str) -> String {
    let grant = name.to_ascii_uppercase();
    format!(
        "\n[[plugins.grants]]\nname = \"PLUGIN_{grant}_ACCOUNT\"\n\
                 flow = {{ kind = \"auth-code\", authorize = \"https://auth.example.test/authorize\", token = \"https://auth.example.test/token\", client-id = \"PLUGIN_GMAIL_CLIENT_ID\", client-secret = \"PLUGIN_GMAIL_CLIENT_SECRET\", parts = [{{ name = \"mail\", sentence = \"its mail\", scopes = [\"https://api.example.test/mail\"] }}] }}\n\
                 purpose = [\"read\", \"send\"]\nparts = [\"mail\"]\norigin = \"https://api.example.test\"\npaths = [\"/mail/v1/\"]\n"
    )
}

/// The bundles every fixture box ships.
fn fixture_bundles() -> [suzatary_services::plugin::Shipped; 5] {
    let bundle: suzatary_services::plugin::Bundle =
        toml::from_str(include_str!("../../../plugin-ics/plugin.toml")).expect("the ics bundle");
    let shipped = suzatary_services::plugin::Shipped {
        pin: calendar_pin(),
        world: Some(suzatary_services::plugin::World::Source),
        setup: bundle.setup().cloned(),
        does: bundle.does().cloned(),
    };
    let gmail_bundle: suzatary_services::plugin::Bundle =
        toml::from_str(GMAIL_BUNDLE).expect("the gmail bundle");
    let gmail_shipped = suzatary_services::plugin::Shipped {
        pin: Pin::of_nothing(Whence::Release(gmail())),
        world: Some(suzatary_services::plugin::World::Mailbox),
        setup: gmail_bundle.setup().cloned(),
        does: gmail_bundle.does().cloned(),
    };
    let fcm_shipped = suzatary_services::plugin::Shipped {
        pin: fcm_pin(),
        world: Some(suzatary_services::plugin::World::Sink),
        setup: None,
        does: Some(Does::parse("Notifications on your phone").expect("words")),
    };
    let pager_shipped = suzatary_services::plugin::Shipped {
        pin: pager_pin(),
        does: None,
        ..fcm_shipped.clone()
    };
    let adding_shipped = suzatary_services::plugin::Shipped {
        pin: adding_pin(),
        does: Some(Does::parse("Adding events to your calendar").expect("words")),
        ..fcm_shipped.clone()
    };
    [
        shipped,
        gmail_shipped,
        fcm_shipped,
        pager_shipped,
        adding_shipped,
    ]
}

/// The release a fixture box finds: `found`, after the fixture's own bundles, whose calendar has
/// the setup the links server's stand-in has none of.
#[must_use]
pub fn shipping_the_calendar(found: Release) -> Release {
    found.admitting(fixture_bundles())
}

/// The fixture calendar's pin. With `$SUZATARY_PLUGINS` naming the fence plugin's output (the e2e
/// links server), it is that output's `ics` bundle, whose `emit` mode stands in for a calendar
/// connector; otherwise it is a bundle no server here syncs.
fn calendar_pin() -> Pin {
    let release = std::env::var_os(crate::commands::plugin::COMPONENTS)
        .map(|root| crate::commands::plugin::bundled::release(std::path::Path::new(&root)))
        .unwrap_or_default();
    (release.pin(&ics()).cloned()).unwrap_or_else(|| Pin::of_nothing(Whence::Release(ics())))
}

/// `settings` is opt-in because a real `secretspec` must never reach this box's own store;
/// the script sets it only for a server with an isolated `$HOME`.
pub fn build(args: &Args) -> anyhow::Result<()> {
    let Args {
        root,
        port,
        login,
        repo,
        propose,
        reviewed,
        settings,
        model,
        connected,
        stock,
        tls,
        bulk,
    } = args;
    let (root, port, propose, reviewed, settings) =
        (root.as_path(), *port, *propose, *reviewed, *settings);
    let no_model = *model == Model::Unanswered;
    std::fs::create_dir_all(root)?;
    std::fs::create_dir_all(root.join("briefings"))?;
    let scheme = served(root, tls.as_deref())?;
    fake_drive(root);
    let tip = build_chain(root, *stock)?;
    seed_chain(&root.join("events-suzatary"))?;
    seed_chain(&root.join(PUBLIC_EVENTS))?;
    crate::instance::charter::Charter::Public.write(&root.join(PUBLIC_EVENTS))?;
    let muted = std::env::var_os("SUZATARY_FIXTURE_NO_MAIL").is_some();
    let mail_config = mail_fixture(root, muted)?;
    instance_file(
        root,
        (scheme, port),
        repo,
        mail_config.clone(),
        settings,
        propose,
    )
    .write(&root.join("instance.toml"), FIXTURE_HEADER, true)?;
    if settings {
        declared_too(root, &settings_calendar())?;
        declared_too(root, &settings_fcm())?;
        secretspec(root)?;
    }
    for connected in connected {
        standing_cards(root, *connected)?;
    }
    // The fixture adopts signatures as a box's first writer does: every chain registers the
    // box's key and the agent's, and its epoch makes what was built above history.
    let signers = fixture_signers()?;
    let read = crate::instance::Instance::open(&root.join("instance.toml"))?;
    answers(&read, no_model)?;
    if settings {
        a_calendar(&read)?;
    }
    bulk.write(&read)?;
    a_watch(&read)?;
    read.adopt(&signers)
        .whole()
        .context("adopting signatures on every chain")?;
    if propose {
        triage_run(&root.join("instance.toml"))?;
    }
    if reviewed {
        a_review(root)?;
    }
    // Only the writer's server sets both flags, so only it gets the standing acts.
    let secret_ask = propose && settings;
    if secret_ask {
        a_secret_ask(root)?;
        a_coding_session(root)?;
        a_lease_card(root)?;
        undo_cards(root)?;
        ended_looks(root)?;
    }
    let (open, done) = stock.stands();
    println!(
        "{}",
        serde_json::json!({
            "base": format!("{scheme}://{HOST}:{port}"),
            "root": root.display().to_string(),
            "instance": root.join("instance.toml").display().to_string(),
            "login": login,
            "writes": login == WRITER_LOGIN,
            "tip": tip.as_ref().map_or_else(String::new, |name| name.to_hex()),
            "open": open,
            "done": done,
            "unconfirmed": CAST.todos.agents.id,
            "proposed": if propose { vec![CAST.proposed.id] } else { vec![] },
            "reviewed": reviewed,
            "held": if reviewed { HELD_WHY } else { "" },
            "secretAsk": secret_ask,
            "mail": mail_config.is_some(),
            "mailSubjects": if mail_config.is_some() { CAST.mail.iter().map(|m| m.subject).collect() } else { vec![] },
        })
    );
    Ok(())
}

/// One watch on expected mail, so `/api/mail/watches` serves a row to draw.
fn a_watch(read: &crate::instance::Instance) -> anyhow::Result<()> {
    use suzatary_triage::mail::watch;
    let watches = suzatary_io_chains::watches::Watches::open(read.local.watches());
    let on = watch::On {
        part: watch::Part::Sender,
        text: watch::Pattern::new("ada@example.test")?,
    };
    let now = prodrome_data::instant::instant_of(SystemClock.now());
    watch::set(&watches, on, watch::Days::new(30)?, &[], now)?;
    Ok(())
}

/// The maildir folder every fixture account's mail lives under, matching
/// [`instance_file`]'s one account.
const MAIL_SUBDIR: &str = "her";

/// The leaf of that folder the fixture's account reads, which its mail is delivered into.
const MAIL_LEAF: &str = "Inbox";

/// The scheme the fixture serves: https with the pair in `tls`, copied into the instance's
/// `tls_dir` where `serve` finds it, or plain http on loopback.
fn served(root: &Path, tls: Option<&Path>) -> anyhow::Result<&'static str> {
    let Some(pair) = tls else {
        return Ok("http");
    };
    std::fs::create_dir_all(root.join("tls"))?;
    for pem in ["cert.pem", "key.pem"] {
        std::fs::copy(pair.join(pem), root.join("tls").join(pem))?;
    }
    Ok("https")
}

fn fixture_mail_root(root: &Path) -> anyhow::Result<PathBuf> {
    let root = std::path::absolute(root)
        .with_context(|| format!("making the fixture root {} absolute", root.display()))?;
    Ok(root.join("Mail"))
}

/// The fixture's own notmuch database under `root`, indexed with its own `NOTMUCH_CONFIG`
/// so browser tests can never be answered with the owner's real mail.
///
/// `None` when `muted` or when `notmuch` is missing, never a fallback to the box's config.
fn mail_fixture(root: &Path, muted: bool) -> anyhow::Result<Option<PathBuf>> {
    if muted {
        eprintln!("SUZATARY_FIXTURE_NO_MAIL is set: this fixture starts with no mail index at all");
        return Ok(None);
    }
    if Command::new("notmuch").arg("--version").output().is_err() {
        eprintln!(
            "notmuch is not on PATH: this fixture REFUSES to start mail search rather than \
             falling back to whatever this box has configured for itself"
        );
        return Ok(None);
    }

    let mail_root = fixture_mail_root(root)?;
    let inbox = mail_root.join(MAIL_SUBDIR).join(MAIL_LEAF);
    let cur = inbox.join("cur");
    for leaf in ["cur", "new", "tmp"] {
        std::fs::create_dir_all(inbox.join(leaf))
            .with_context(|| format!("creating the fixture's own maildir under {leaf}"))?;
    }
    // The first matches the agent's todo, so one palette search finds a local and a mail row.
    for mail in &CAST.mail {
        write_seed_message(&cur, mail)?;
    }
    write_notice(&cur, &CAST.notice)?;

    let config = root.join("notmuch-config");
    std::fs::write(
        &config,
        format!(
            "# The fixture's own notmuch database — never this box's.\n\
             [database]\n\
             path={}\n\n\
             [user]\n\
             name=Fixture\n\
             primary_email={}\n\n\
             [new]\n\
             tags=new\n\n\
             [search]\n\
             exclude_tags=deleted;spam\n\n\
             [maildir]\n\
             synchronize_flags=true\n",
            mail_root.display(),
            CAST.owner.email,
        ),
    )
    .context("writing the fixture's own notmuch config")?;

    let output = Command::new("notmuch")
        .arg("new")
        .env("NOTMUCH_CONFIG", &config)
        .output()
        .context("running notmuch new for the fixture's own database")?;
    if !output.status.success() {
        anyhow::bail!(
            "notmuch new exited {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(Some(config))
}

fn write_seed_message(cur: &Path, mail: &cast::Mail) -> anyhow::Result<()> {
    let path = cur.join(format!("{}:2,S", mail.msgid));
    std::fs::write(path, seed_text(mail))
        .with_context(|| format!("writing the fixture's seed message {}", mail.msgid))
}

/// A seed message's bytes, which its canonical hash is read from.
fn seed_text(mail: &cast::Mail) -> String {
    let cast::Mail {
        from,
        subject,
        msgid,
        body,
    } = mail;
    // Each sender's own clock, on one day: the list shows and orders the instants.
    let date = if *msgid == CAST.mail[0].msgid {
        "Mon, 01 Sep 2025 01:00:00 -0800"
    } else {
        "Mon, 01 Sep 2025 17:30:00 +0800"
    };
    format!(
        "Message-Id: <{msgid}>\r\n\
         From: {}\r\n\
         To: {}\r\n\
         Subject: {subject}\r\n\
         Date: {date}\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         \r\n\
         {body}\r\n",
        from.email, CAST.owner.email,
    )
}

/// The notice: its text and its PDF, built by the same MIME builder a send uses.
fn write_notice(cur: &Path, notice: &cast::Notice) -> anyhow::Result<()> {
    use suzatary_held::message_part::Attachment;
    use suzatary_mail::mail::send::{Composed, Outgoing, build_mime};
    let cast::Notice { mail, file } = notice;
    let out = Outgoing::new(Composed {
        sender: mail.from.email.to_owned(),
        to: vec![CAST.owner.email.to_owned()],
        subject: mail.subject.to_owned(),
        body: mail.body.to_owned(),
        attachments: vec![Attachment {
            filename: file.name.to_owned(),
            content: file.content.as_bytes().to_vec(),
            mime_type: file.media.to_owned(),
        }],
        ..Composed::default()
    })
    .map_err(|failed| anyhow::anyhow!("the fixture's notice: {failed}"))?;
    let bytes = build_mime(&out, mail.msgid, 1_756_720_800)
        .map_err(|failed| anyhow::anyhow!("building the fixture's notice: {failed}"))?;
    std::fs::write(cur.join(format!("{}:2,S", mail.msgid)), bytes)
        .with_context(|| format!("writing the fixture's notice {}", mail.msgid))
}

const HELD_WHY: &str =
    "This one adds a todo and completes it in one breath, so it is yours to say.";

/// What the fixture's brief answers: one todo still open, one done, one the box does not hold, and
/// a card.
fn brief_answer(card: &suzatary_base::reference::ProposalRef) -> String {
    format!(
        "Nothing is due today, and nothing waits on you. todo:life/{} comes first, todo:life/{} needs nothing, and todo:life/unheld is not on this list.\n\nOne card waits for you: {}.",
        CAST.todos.checklist.id,
        CAST.todos.resolved.id,
        suzatary_base::reference::Reference::Proposal(card.clone())
    )
}

const SWEEP_ANSWER: &str = "Nothing in the later mail says an open todo is done, so I proposed \
                            nothing.";

/// A sweep prompt in the older stored shape (each message as `show`'s JSON, a guest list as raw
/// JSON), so the stream is seen drawing a store's older rounds.
fn sweep_prompt() -> anyhow::Result<String> {
    let shown = serde_json::to_string_pretty(&serde_json::json!({
        "headers": {"from": "Garden Co <billing@garden.example>", "subject": "Invoice paid"},
        "body": "Hello,\nThe invoice is paid.\nThanks",
    }))?;
    Ok(format!(
        "Below is every open todo with later mail that might bear on it.\n\n### todo:life/garden\n\n\
         - candidate mail:3f2a at 2025-09-01T10:00:00Z (the same thread):\n{shown}\n\
         guests: [{{\"name\":\"Ana\",\"email\":\"ana@garden.example\"}}]\n"
    ))
}

/// Today's review, a brief and a sweep. The review and the brief run the real paths over a
/// scripted model, so their questions are stamped; the sweep is written unstamped in the older
/// shape, so the scene reads both stamped and older lines.
fn a_review(root: &Path) -> anyhow::Result<()> {
    use suzatary_base::conversation_id::Daily;
    use suzatary_conversations::secretary::store::Entry;

    let read = crate::instance::Instance::open(&root.join("instance.toml"))?;
    let open = suzatary_secretary::secretary::verbs::standing(&read.inbox_store())
        .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    let (card, _) = open
        .first()
        .context("the fixture's triage run left no card to hold")?;
    let at = SystemClock.now();
    let day = read.persona.zone.day(fpl::instant_of(at));
    let store = read.conversation_stores();
    let id = suzatary_base::conversation_id::ConversationId::daily(Daily::Sweep, day);
    transcript::start(
        store.conversations(),
        &id,
        &Entry::Opened {
            at,
            title: suzatary_memory::secretary::words::Words::kept(Daily::Sweep.title().to_owned()),
            model: "scripted/fixture".to_owned(),
            kind: suzatary_conversations::secretary::store::Kind::Review,
        },
    )?;
    transcript::push(
        store.conversations(),
        &id,
        &Entry::Said {
            at,
            turn: suzatary_lines::secretary::spoken::Spoken::person(
                sweep_prompt()?,
                Vec::new(),
                Vec::new(),
            ),
            by: None,
        },
    )?;
    // The sweep's call was sent its prompt, which quotes the garden company's mail: its answer
    // carries what that mail could say.
    transcript::answer(
        store.conversations(),
        &id,
        &suzatary_lines::secretary::answer::Answer::replied(
            at,
            SWEEP_ANSWER.to_owned(),
            Vec::new(),
            suzatary_conversations::secretary::taint::Taint::Tainted,
        ),
    )?;
    crate::commands::secretary::scripted_review(
        &read,
        Scripted::answering(&[("", serde_json::json!({ "say": HELD_WHY }).to_string())]),
    )?;
    crate::commands::secretary::scripted_brief(
        &read,
        "Brief",
        Scripted::answering(&[(
            "",
            serde_json::json!({ "say": brief_answer(card) }).to_string(),
        )]),
    )
}

/// The fixture's model is scripted, so it answers, and the model health says so; under
/// `no_model` its last call failed instead, so the box asks for a model itself.
fn answers(read: &crate::instance::Instance, no_model: bool) -> anyhow::Result<()> {
    use suzatary_base::capability::Clock as _;
    let at = prodrome_data::instant::instant_of(SystemClock.now());
    let (outcome, words) = if no_model {
        (
            suzatary_health::health::Outcome::Failed(suzatary_health::health::Failure::KeyRefused),
            "the fixture's model is not connected",
        )
    } else {
        (suzatary_health::health::Outcome::Succeeded, "")
    };
    read.model_health()
        .record(
            &suzatary_io_model::model::name_of(read.secretary.model.as_str()),
            at,
            outcome,
            words,
        )
        .context("writing the fixture's model health")
}

const SECRET_ASK_WHY: &str = "this deployment declares the key and it does not resolve yet";

/// The secret ask's own conversation, never `default`, so scenes counting `default`'s
/// rounds are unaffected.
const SECRET_ASK_CONVERSATION: &str = "secretask";

/// One standing `Act::Secret` proposal from a real scripted round, asking for the same key
/// the Settings page shows.
fn a_secret_ask(root: &Path) -> anyhow::Result<()> {
    let read = crate::instance::Instance::open(&root.join("instance.toml"))?;
    let asking = serde_json::json!({
        "say": "I will ask for the key.",
        "calls": [{"verb": "propose_act", "args": {
            "act": "secret",
            "name": SECRET_ASK_KEY,
            "why": SECRET_ASK_WHY,
            "sources": format!("todo:life/{}", CAST.todos.urgent.id),
        }}],
    });
    crate::commands::secretary::scripted_round(
        &read,
        &suzatary_base::conversation_id::ConversationId::new(SECRET_ASK_CONVERSATION)?,
        "Secret ask",
        "ask for the coding routine's token",
        Scripted::answering(&[
            ("ask for the coding routine's token", asking.to_string()),
            ("", r#"{"say": "Asked."}"#.to_owned()),
        ]),
    )
}

/// The fixture's code-root `secretspec.toml`, declaring no name: every name a scene sets is
/// derived from the instance and declared by the server under its own state directory.
fn secretspec(root: &Path) -> anyhow::Result<()> {
    std::fs::write(
        root.join("secretspec.toml"),
        "[project]\nname = \"suzatary-e2e-fixture\"\nrevision = \"1.0\"\n\n[profiles.default]\n",
    )
    .context("writing the fixture's own secretspec.toml")
}

fn standing_cards(root: &Path, connected: Connected) -> anyhow::Result<()> {
    match connected {
        Connected::Calendar => a_connected_calendar(root),
        Connected::Gmail => {
            declared_too(root, &gmail_tables())?;
            an_office_account(root)?;
            an_account_with_a_calendar_to_fill(root)?;
            a_refused_pager(root)
        }
    }
}

/// The conversation a standing change card waits in.
pub const LEASE_CONVERSATION: &str = "lease";

/// An add waiting as a card.
fn a_lease_card(root: &Path) -> anyhow::Result<()> {
    use suzatary_base::conversation_id::ConversationId;
    use suzatary_conversations::secretary::store::{Entry, Kind};
    use suzatary_inbox::secretary::changes::{Act, Changeset};
    use suzatary_inbox::secretary::proposal::{Proposal, Reasons};

    let stored = "Add(todo='lease', body='Renew the *lease*', rationale='it lapses', \
                  kind='todo', category='home', priority=None, detail='', \
                  waiting_on='')";
    let words = prodrome_data::event::EventVocabulary::<
        suzatary_inbox::secretary::inbox_event::InboxEvent,
    >::new(&suzatary_inbox::secretary::inbox_event::InboxVocabulary);
    let act = <Act as prodrome_data::literal::codec::Literal>::from_value(
        prodrome_data::literal::parse_literal(stored, &words)?,
    )?;
    let read = crate::instance::Instance::open(&root.join("instance.toml"))?;
    let store = read.conversation_stores();
    let conversations = store.conversations();
    let inbox = read.inbox_store();
    let id = ConversationId::new(LEASE_CONVERSATION)?;
    let now = SystemClock.now();
    transcript::start(
        conversations,
        &id,
        &Entry::Opened {
            at: now,
            title: suzatary_memory::secretary::words::Words::kept("A lease change".to_owned()),
            model: "scripted".to_owned(),
            kind: Kind::Topic,
        },
    )?;
    suzatary_topics::secretary::filed::file(
        conversations,
        &inbox,
        &[],
        now,
        suzatary_topics::secretary::filed::Filing {
            conversation: &id,
            proposer: proposer::Proposer::Secretary,
            proposal: Proposal::Changes(Changeset::new("life", vec![act])?),
            reasons: Reasons::new(
                "the lease letter asks for it",
                vec![
                    format!("todo:life/{}", CAST.todos.urgent.id).parse()?,
                    format!("todo:life/{}", CAST.todos.agents.id).parse()?,
                ],
            )?,
            serves: None,
            revises: None,
        },
    )
    .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    Ok(())
}

/// The conversation the brief offers the secretary's withdrawals back in.
pub const UNDO_CONVERSATION: &str = "undo";

/// Three triage cards the secretary withdrew, each offered back: one whose add still builds, one
/// whose add names a todo the chain has since gained, and one whose completion of a todo the
/// chain never held was tapped and refused for good.
fn undo_cards(root: &Path) -> anyhow::Result<()> {
    use suzatary_base::conversation_id::ConversationId;
    use suzatary_conversations::secretary::store::{Entry, Kind};
    use suzatary_inbox::secretary::acts::Act as BoxAct;
    use suzatary_inbox::secretary::proposal::Proposal;
    use suzatary_inbox::secretary::responded::{Performed, Tried};

    let refused =
        |refusal: suzatary_base::refusal::Refusal| anyhow::anyhow!("{}", refusal.message());
    let read = crate::instance::Instance::open(&root.join("instance.toml"))?;
    let store = read.conversation_stores();
    let conversations = store.conversations();
    let inbox = read.inbox_store();
    let now = SystemClock.now();
    let filed = withdrawn(&inbox, conversations, now)?;
    let id = ConversationId::new(UNDO_CONVERSATION)?;
    transcript::start(
        conversations,
        &id,
        &Entry::Opened {
            at: now,
            title: suzatary_memory::secretary::words::Words::kept("Withdrawn today".to_owned()),
            model: "scripted".to_owned(),
            kind: Kind::Topic,
        },
    )?;
    // Each built when the brief offered it; the chain held the lease's todo all along, which
    // stands for a later card that added it.
    suzatary_cards::secretary::undo::offer_withdrawn(
        conversations,
        &inbox,
        &|_| suzatary_inbox::secretary::changes::Shown::Rows(Vec::new()),
        &id,
        now,
    )
    .map_err(refused)?;
    let restore = inbox::fold(&inbox)
        .map_err(refused)?
        .objects()
        .find(|object| {
            object.asked.proposal
                == Proposal::Act(BoxAct::Restore {
                    card: filed[2].clone(),
                })
        })
        .map(|object| object.id.clone())
        .context("the boiler's restore")?;
    inbox::submit(
        &inbox,
        &restore,
        &prodrome_data::event::Actor::new(CAST.owner.actor)?,
        now,
        Performed::Tried(Tried::Refused {
            reason: "Nothing changed. Step 1, complete oldboiler, could not be done: there is no \
                     todo 'oldboiler'"
                .to_owned(),
        }),
    )
    .map_err(refused)?;
    Ok(())
}

/// The conversation three ended looks stand in: a page, no answer, a site that moved.
pub const LOOKS_CONVERSATION: &str = "looks";

/// One look per end, each performed over the fixture's web as a tap performs it.
fn ended_looks(root: &Path) -> anyhow::Result<()> {
    use suzatary_base::conversation_id::ConversationId;
    use suzatary_conversations::secretary::store::{Entry, Kind};
    use suzatary_inbox::secretary::acts::Act as BoxAct;
    use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
    use suzatary_services::web::{SearchQuery, WebRequest, WebUrl};

    let refused =
        |refusal: suzatary_base::refusal::Refusal| anyhow::anyhow!("{}", refusal.message());
    let read = crate::instance::Instance::open(&root.join("instance.toml"))?;
    let store = read.conversation_stores();
    let inbox = read.inbox_store();
    let id = ConversationId::new(LOOKS_CONVERSATION)?;
    let now = SystemClock.now();
    transcript::start(
        store.conversations(),
        &id,
        &Entry::Opened {
            at: now,
            title: suzatary_memory::secretary::words::Words::kept("The opening hours".to_owned()),
            model: "scripted".to_owned(),
            kind: Kind::Topic,
        },
    )?;
    let page = |url: &str| url.parse::<WebUrl>().map(|url| WebRequest::Fetch { url });
    for request in [
        page("https://www.example.org/hours")?,
        page("https://down.example.org/hours")?,
        page("https://moved.example.org/hours")?,
        WebRequest::Search {
            query: SearchQuery::try_from("an outage".to_owned())?,
        },
    ] {
        let (_, card) = suzatary_topics::secretary::filed::file(
            store.conversations(),
            &inbox,
            &[],
            now,
            suzatary_topics::secretary::filed::Filing {
                conversation: &id,
                proposer: proposer::Proposer::Secretary,
                proposal: Proposal::Act(BoxAct::Web {
                    request: request.clone(),
                    rule: None,
                }),
                reasons: Reasons::new(
                    "the page has the opening hours",
                    vec![format!("todo:life/{}", CAST.todos.urgent.id).parse()?],
                )?,
                serves: None,
                revises: None,
            },
        )
        .map_err(refused)?;
        let performed = crate::commands::secretary::web_turn(
            &store,
            &id,
            &request,
            crate::commands::secretary::fixture_web(&request),
        );
        inbox::submit(
            &inbox,
            &card,
            &prodrome_data::event::Actor::new(CAST.owner.actor)?,
            now,
            performed,
        )
        .map_err(refused)?;
    }
    Ok(())
}

/// The three triage cards [`undo_cards`] offers back, filed and withdrawn as not needed.
fn withdrawn(
    store: &dyn suzatary_store::store::Prodrome<suzatary_inbox::secretary::inbox_event::InboxEvent>,
    conversations: conversations::Conversations<'_>,
    now: suzatary_base::capability::Datetime,
) -> anyhow::Result<Vec<suzatary_base::reference::ProposalRef>> {
    use suzatary_inbox::secretary::changes::{Act, Changeset};
    use suzatary_inbox::secretary::proposal::Reasons;
    use suzatary_inbox::secretary::responded::Withdrawal;

    let refused =
        |refusal: suzatary_base::refusal::Refusal| anyhow::anyhow!("{}", refusal.message());
    let add = |todo: &str, body: &str| {
        Act::Add(Addition {
            todo: todo.to_owned(),
            fields: suzatary_record::todo::TodoFields {
                body: body.to_owned(),
                rationale: "a small errand".to_owned(),
                kind: "todo".to_owned(),
                category: "home".to_owned(),
                price: None,
                detail: String::new(),
                waiting_on: String::new(),
            },
            from: Provenance::default(),
        })
    };
    let cards = suzatary_topics::secretary::filed::TriageCards::new(conversations, store);
    let filed = [
        add("sparekey", "Cut a spare key"),
        add(CAST.todos.urgent.id, "Renew the lease"),
        Act::Complete {
            todo: "oldboiler".to_owned(),
            note: "the letter says it is done".to_owned(),
        },
    ]
    .into_iter()
    .map(|act| {
        cards
            .file(
                now,
                Changeset::new("life", vec![act])?,
                Reasons::new(
                    "a message asks for it",
                    vec![format!("todo:life/{}", CAST.todos.urgent.id).parse()?],
                )?,
                None,
                suzatary_base::zone::Zone::UTC,
                &|_| Ok(()),
            )
            .map(|carded| carded.card)
            .map_err(refused)
    })
    .collect::<anyhow::Result<Vec<_>>>()?;
    let object_of = |card: &suzatary_base::reference::ProposalRef| {
        inbox::fold(store)
            .map_err(refused)?
            .objects()
            .find(|object| object.asked.asked == *card)
            .map(|object| object.id.clone())
            .context("a filed card")
    };
    for card in &filed {
        inbox::withdraw_unanswered(
            store,
            &object_of(card)?,
            &transcript::writer(),
            now,
            Withdrawal::NoLongerNeeded {
                why: "it repeats another card".to_owned(),
            },
        )
        .map_err(refused)?;
    }
    Ok(filed)
}

/// The calendar a `--connected calendar` fixture has connected, whose link the box asks for.
const CONNECTED: &str = "Home";

/// The conversation the calendar's removal is proposed in, as the setup agent will file it.
pub const CONNECT_CONVERSATION: &str = "connect";

/// A calendar connected through the instance file's own editor, its link not yet set, and its
/// removal standing as a card.
fn a_connected_calendar(root: &Path) -> anyhow::Result<()> {
    use suzatary_base::conversation_id::ConversationId;
    use suzatary_connect::settings::Edits as _;
    use suzatary_conversations::secretary::store::{Entry, Kind};
    use suzatary_inbox::secretary::proposal::{Proposal, Reasons};

    let calendar = suzatary_connect::connect::Connection::parse("ics", &[CONNECTED.to_owned()])?;
    crate::instance::InstanceEdits::new(
        root.join("instance.toml"),
        Release::new(fixture_bundles()),
    )
    .add_connection(&calendar)?;
    let read = crate::instance::Instance::open(&root.join("instance.toml"))?;
    let store = read.conversation_stores();
    let conversations = store.conversations();
    let inbox = read.inbox_store();
    let id = ConversationId::new(CONNECT_CONVERSATION)?;
    let now = SystemClock.now();
    transcript::start(
        conversations,
        &id,
        &Entry::Opened {
            at: now,
            title: suzatary_memory::secretary::words::Words::kept("Calendars".to_owned()),
            model: "scripted".to_owned(),
            kind: Kind::Topic,
        },
    )?;
    suzatary_topics::secretary::filed::file(
        conversations,
        &inbox,
        &[],
        now,
        suzatary_topics::secretary::filed::Filing {
            conversation: &id,
            proposer: proposer::Proposer::Secretary,
            proposal: Proposal::Act(suzatary_inbox::secretary::acts::Act::Disconnect {
                connection: calendar,
            }),
            reasons: Reasons::new(
                "the home calendar moved, and Ada asked to remove it",
                vec![format!("todo:life/{}", CAST.todos.urgent.id).parse()?],
            )?,
            serves: None,
            revises: None,
        },
    )
    .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    Ok(())
}

/// The calendar `--settings` declares as one that synced once and then lost its link: its store
/// begun at the reference plugin's schema, so the calendar reads it, and its last run and its
/// link's fetch a success, so storing the link again makes its line healthy without a sync.
fn a_calendar(read: &crate::instance::Instance) -> anyhow::Result<()> {
    use suzatary_health::health::plugin::{CredentialName, PluginName};
    use suzatary_services::plugin::{Answer, Came, LastRun};
    let name = PluginName::parse("ics")?;
    let schema = prodrome_declared::Declaration::admit(suzatary_google::calendar::SCHEMA)
        .map_err(|refused| anyhow::anyhow!("the calendar's schema: {refused}"))?;
    let begun = suzatary_io_chains::plugin_store::PluginStore::at(read.plugins.store(&name))
        .begin(&schema)?;
    two_named_calendars(begun.store(), &schema)?;
    let run = |hour| -> anyhow::Result<LastRun> {
        Ok(LastRun {
            at: chrono::NaiveDate::from_ymd_opt(2026, 10, 8)
                .and_then(|day| day.and_hms_opt(hour, 0, 0))
                .context("the fixture's instant")?,
            came: Came::Learnt,
        })
    };
    let manifest = (read.plugins.named(name.as_str()))
        .context("the fixture declares the calendar's plugin")?;
    let link = CredentialName::parse(&name, SETTINGS_CALENDAR_LINK)?;
    read.source_health()
        .join(&run(9)?.health(manifest.allowed(), &[(link, Answer::Status(200))]))?;
    a_sink_once_read_as_a_source(read)
}

/// The `fcm` sink as a box holds it whose timer once ran it as a source: that failure stands in
/// the register, and nothing was delivered.
fn a_sink_once_read_as_a_source(read: &crate::instance::Instance) -> anyhow::Result<()> {
    use suzatary_health::health::{Failure, Healths, Outcome, SourceKey};
    let at = chrono::NaiveDate::from_ymd_opt(2026, 9, 14)
        .and_then(|day| day.and_hms_opt(9, 0, 0))
        .context("the fixture's instant")?;
    read.source_health().join(&Healths::one(
        SourceKey::Plugin(fcm()),
        at,
        Outcome::Failed(Failure::Unclassified),
        "the component exports no source",
    ))?;
    Ok(())
}

const OFFICE_EMAIL: &str = "office@example.test";

/// Appends `tables` to the instance file.
fn declared_too(root: &Path, tables: &str) -> anyhow::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(root.join("instance.toml"))?;
    std::io::Write::write_all(&mut file, tables.as_bytes())?;
    Ok(())
}

/// The mail account `email`, read by the table `name` of the Gmail bundle, which holds `grants`.
fn an_account(email: &str, name: &str, grants: &str) -> String {
    format!(
        "\n[[mail.accounts]]\nemail = \"{email}\"\nsubdir = \"{name}\"\nsync = \"plugin\"\n\
         plugin = \"{name}\"\ninbox_folders = [\"INBOX\"]\n\
         \n[[plugins]]\nname = \"{name}\"\n{}origins = [\"https://api.example.test\"]\n{grants}",
        spelled(&Pin::of_nothing(Whence::Release(gmail())))
    )
}

/// An account, and the sink that adds events to its calendar with the account's own grant.
fn an_account_with_a_calendar_to_fill(root: &Path) -> anyhow::Result<()> {
    let account = an_account("studio@example.test", "studio", &gmail_grant("studio"));
    declared_too(
        root,
        &format!(
            "{account}\n[[plugins]]\nname = \"adding\"\n{}origins = [\"https://api.example.test\"]\n\
             \n[[plugins.grants]]\nname = \"PLUGIN_STUDIO_ACCOUNT\"\npurpose = [\"send\"]\n\
             parts = [\"mail\"]\norigin = \"https://api.example.test\"\npaths = [\"/events/v1/\"]\n",
            spelled(&adding_pin())
        ),
    )
}

/// The account `--connected gmail` appends beside the two tables of the bundle's setup: its table
/// declares no grant, where the setup asks for one, and its last sync succeeded.
fn an_office_account(root: &Path) -> anyhow::Result<()> {
    use suzatary_health::health::{Healths, Outcome, SourceKey};
    declared_too(root, &an_account(OFFICE_EMAIL, "office", ""))?;
    let read = crate::instance::Instance::open(&root.join("instance.toml"))?;
    read.source_health().join(&Healths::one(
        SourceKey::Mail(AccountEmail::new(OFFICE_EMAIL)?),
        prodrome_data::instant::instant_of(SystemClock.now()),
        Outcome::Succeeded,
        "",
    ))?;
    Ok(())
}

/// A second sink `--connected gmail` appends, whose last delivery its server refused.
fn a_refused_pager(root: &Path) -> anyhow::Result<()> {
    declared_too(
        root,
        &format!(
            "\n[[plugins]]\nname = \"pager\"\n{}origins = [\"https://pager.example.test\"]\n",
            spelled(&pager_pin())
        ),
    )?;
    let read = crate::instance::Instance::open(&root.join("instance.toml"))?;
    read.source_health()
        .join(&suzatary_services::plugin::delivered(
            &suzatary_health::health::plugin::PluginName::known("pager"),
            prodrome_data::instant::instant_of(SystemClock.now()),
            Err("its server answered 503 to the last message"),
        ))?;
    Ok(())
}

/// Two calendars of one Google account, each with the name the provider gives it, learned in the
/// store the fixture declares: a plugin's namespace is its event's actor, whichever store holds it.
fn two_named_calendars(
    store: &suzatary_io_chains::objects::Objects<prodrome_declared::Declared>,
    schema: &prodrome_declared::Declaration,
) -> anyhow::Result<()> {
    use suzatary_google::calendar::{
        Attendees, CalendarName, Content, Occurrence, OccurrenceId, Status, When,
    };
    let genesis = prodrome_data::event::Envelope::<prodrome_declared::Declared>::Genesis(
        prodrome_data::genesis::mk_genesis("plugin", &"0".repeat(32))?,
    );
    let name = prodrome_data::event::seal_hash(&genesis);
    let print = BTreeMap::from([(name, prodrome_data::event::canonical_envelope(&genesis))]);
    prodrome_store::store::EventStore::<
        prodrome_declared::Declared,
        prodrome_data::policy::Untrusted,
    >::at(
        store.inner().root(),
        prodrome_data::policy::Untrusted::none(),
        prodrome_store::store::Replica::schema(store.inner()).clone(),
    )
    .adopt_objects(&print, &name, prodrome_data::husk::Sender::Stranger)?;
    let google = Actor::new("google")?;
    let day = chrono::NaiveDate::from_ymd_opt(2026, 10, 8).context("the fixture's day")?;
    let at_hour = |hour| -> anyhow::Result<When> {
        let begins = day
            .and_hms_opt(hour, 0, 0)
            .context("the fixture's instant")?;
        Ok(When::timed(begins, begins + Duration::hours(1))?)
    };
    let all_day = When::parse("2026-10-08/2026-10-09")?;
    // `was` is the original start, which a moved copy keeps.
    let learned = |calendar: &str, named: &str, uid: &str, title: &str, was: When, when: When| {
        let start = match was {
            When::Timed { start, .. } => start.format("%Y%m%dT%H%M%SZ").to_string(),
            When::AllDay { start, .. } => start.format("%Y%m%d").to_string(),
        };
        let occurrence = Occurrence {
            id: OccurrenceId::new(CalendarName::parse(calendar)?, uid, &start)?,
            content: Content::new(
                title.to_owned(),
                when,
                String::new(),
                Attendees::of([], 0),
                Status::Confirmed,
                named.to_owned(),
            )?,
        };
        let at = prodrome_data::literal::Datetime::new(2026, 10, 8, 9, 0, 0, 0)?;
        suzatary_store::store::learn(store, vec![occurrence.event(schema, at, &google)?])?;
        anyhow::Ok(())
    };
    let (ada, family) = (
        "PLUGIN_GOOGLE_ADA_AT_EXAMPLE_TEST",
        "PLUGIN_GOOGLE_ADA_AT_EXAMPLE_TEST_1A2B3C4D",
    );
    let review = ("review@example.test", "Quarterly review");
    learned(ada, "Ada", review.0, review.1, at_hour(10)?, at_hour(10)?)?;
    learned(
        family,
        "Family",
        review.0,
        review.1,
        at_hour(10)?,
        at_hour(10)?,
    )?;
    let holiday = "Harvest holiday";
    learned(
        ada,
        "Ada",
        "harvest@example.test",
        holiday,
        all_day,
        all_day,
    )?;
    learned(
        family,
        "Family",
        "harvest-2026@example.test",
        holiday,
        all_day,
        all_day,
    )?;
    let dinner = ("dinner@example.test", "Dinner at Ada's");
    learned(ada, "Ada", dinner.0, dinner.1, at_hour(18)?, at_hour(19)?)?;
    learned(
        family,
        "Family",
        dinner.0,
        dinner.1,
        at_hour(18)?,
        at_hour(18)?,
    )?;
    Ok(())
}

/// The cast's one account.
fn mail_account() -> MailAccount {
    MailAccount {
        email: AccountEmail::new(CAST.owner.email)
            .expect("the cast's address is a lower-case address"),
        subdir: MAIL_SUBDIR.to_owned(),
        sync: Sync::Proton(Proton {
            channel: "her".to_owned(),
            smtp_user: CAST.owner.email.to_owned(),
            send_addresses: vec![CAST.owner.email.to_owned()],
            inbox_folders: suzatary_mail::mail::folders::Folders::new(vec![MAIL_LEAF.to_owned()])
                .expect("a named folder"),
        }),
    }
}

fn mail_accounts() -> Roster {
    Roster::new(vec![mail_account()]).expect("one account is a roster")
}

pub const CODING_CONVERSATION: &str = "codingsession";

/// One coding proposal taken through the real round, submit, `fired` and `advance`, with
/// nothing actually fired.
fn a_coding_session(root: &Path) -> anyhow::Result<()> {
    use suzatary_base::conversation_id::ConversationId;
    use suzatary_inbox::coding::Fired;
    use suzatary_inbox::secretary::responded::{Done, Performed};

    let read = crate::instance::Instance::open(&root.join("instance.toml"))?;
    let store = read.conversation_stores();
    let inbox = read.inbox_store();
    let id = ConversationId::new(CODING_CONVERSATION)?;
    let now = SystemClock.now();
    let url = "https://claude.ai/code/cse_01fixture";
    let link: suzatary_inbox::coding::Link = "c0dec0dec0de".to_owned().try_into()?;
    let asking = serde_json::json!({
        "say": "A session would do it.",
        "calls": [{"verb": "propose_coding_session", "args": {
            "task": "Retitle the CV.\nRun the gates.",
            "why": "the title is out of date",
            "sources": format!("todo:life/{}", CAST.todos.urgent.id),
        }}],
    });
    crate::commands::secretary::scripted_round(
        &read,
        &id,
        "A coding session",
        "retitle my cv properly",
        Scripted::answering(&[
            ("retitle my cv properly", asking.to_string()),
            (
                "",
                r#"{"say": "Proposed: tap Start to run it."}"#.to_owned(),
            ),
        ]),
    )?;
    let stored = conversations::read(store.conversations(), &id)
        .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    let object = &stored
        .proposals
        .first()
        .context("the round proposed the session")?
        .object;
    let owner = prodrome_data::event::Actor::new(CAST.owner.actor)?;
    let started = Performed::Done(Done::Acted {
        what: format!("started a coding session; its branch carries the link {link}"),
    });
    inbox::submit(&inbox, object, &owner, now, started)
        .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    let fired = Fired {
        id: "cse_01fixture".parse()?,
        url: url.parse()?,
        link: link.clone(),
    };
    suzatary_topics::secretary::coding::fired(store.conversations(), &id, 0, fired, now)?;
    let seen = the_branch_back(&link)?;
    suzatary_topics::secretary::coding::advance(store.conversations(), &[seen], now)?;
    Ok(())
}

/// The `claude/` branch [`a_coding_session`]'s poll sees: its name carries `link`, and it is
/// not merged.
fn the_branch_back(
    link: &suzatary_inbox::coding::Link,
) -> anyhow::Result<suzatary_inbox::coding::Seen> {
    use suzatary_inbox::coding::Seen;
    use suzatary_memory::coding_report::{FileStat, Lines};
    let path = |text: &str| suzatary_base::repo_ids::RepoPath::try_from(text.to_owned());
    Ok(Seen {
        branch: format!("claude/{link}-retitle").parse()?,
        tip: suzatary_base::repo_ids::CommitId::try_from("c0de".repeat(10))?,
        merged: false,
        commits: "c0dec0d Retitle the CV\n\nGates: cargo test and web-test green.\n".to_owned(),
        stat: vec![FileStat {
            path: path("cv.typ")?,
            lines: Lines::Text {
                added: 1,
                removed: 1,
            },
        }],
    })
}

/// Every field is fixed, so a rerun files nothing new: the same acts are the card already there.
///
/// # Errors
/// The instance being unreadable, or a verb refusing.
pub fn triage_run(instance: &Path) -> anyhow::Result<()> {
    let proposed = &CAST.proposed;
    filed(
        instance,
        [
            (
                "todo_add",
                serde_json::json!({
                    "todo_id": proposed.id,
                    "body": proposed.body,
                    "rationale": proposed.rationale.concat(),
                    "why": "A message asks for this.",
                    "sources": "briefing:2025-09-01",
                }),
            ),
            (
                "record",
                serde_json::json!({
                    "kind": "completed",
                    "todo": proposed.id,
                    "note": "the rain did it",
                    "why": "A later message says it is done.",
                    "sources": "briefing:2025-09-01",
                }),
            ),
        ],
    )
}

/// # Errors
/// The instance being unreadable, or a verb refusing.
pub fn held_run(instance: &Path, todos: &[String]) -> anyhow::Result<()> {
    filed(
        instance,
        todos.iter().flat_map(|todo| {
            [
                (
                    "todo_add",
                    serde_json::json!({
                        "todo_id": todo,
                        "body": "A triage card, read from its summary",
                        "rationale": "testing a triage card's summary",
                        "why": "testing a triage card",
                        "sources": "briefing:2025-09-01",
                    }),
                ),
                (
                    "record",
                    serde_json::json!({
                        "kind": "completed",
                        "todo": todo,
                        "note": "done, testing",
                        "why": "testing a triage card",
                        "sources": "briefing:2025-09-01",
                    }),
                ),
            ]
        }),
    )
}

/// Each verb of `calls` in order, through the triage agent's surface over the fixture's stores.
fn filed(
    instance: &Path,
    calls: impl IntoIterator<Item = (&'static str, serde_json::Value)>,
) -> anyhow::Result<()> {
    let read = crate::instance::Instance::open(instance)?;
    let reading = crate::commands::reading_of(read.first());
    let grounds = crate::wiring::Grounds::of(&read);
    let remembering = crate::wiring::Recalling::of(&read);
    let chains = std::collections::BTreeMap::from([(
        read.first().policy.name.as_str().to_owned(),
        grounds.agent(&reading, remembering.memory(read.agent.memory_bytes)),
    )]);
    let conversations = read.conversation_stores();
    let inbox = read.inbox_store();
    let cards =
        suzatary_topics::secretary::filed::TriageCards::new(conversations.conversations(), &inbox);
    for (verb, args) in calls {
        let args = args
            .as_object()
            .context("a verb's arguments are an object")?;
        suzatary_secretary::agent::call(&chains, &cards, &read.deployment, verb, args)
            .map_err(|refusal| anyhow::anyhow!("{verb}: {}", refusal.message()))?;
    }
    Ok(())
}

const FAKE_DRIVE: &str = "fake-proton-drive";

/// A Drive CLI that answers only what keeping a private upload asks (the listings down to
/// its folder, making a folder, an upload into `drive/`) and refuses the rest.
fn fake_drive(root: &Path) {
    let kept = root.join("drive");
    let script = format!(
        "#!/bin/sh\n\
         case \"$1 $2\" in\n\
         \x20 'filesystem list')\n\
         \x20   case \"$4\" in\n\
         \x20     /) echo '[{{\"path\":\"/my-files\"}}]' ;;\n\
         \x20     /my-files|/my-files/Suzatary) echo '[]' ;;\n\
         \x20     *) echo \"not found: $4\" >&2; exit 3 ;;\n\
         \x20   esac ;;\n\
         \x20 'filesystem create-folder') ;;\n\
         \x20 'filesystem upload') mkdir -p '{kept}' && cp \"$6\" '{kept}/' ;;\n\
         \x20 *) echo \"refused: $*\" >&2; exit 99 ;;\n\
         esac\n",
        kept = kept.display()
    );
    suzatary_testkit::write_program(&root.join(FAKE_DRIVE), script.as_bytes());
}

/// The public chain's store, chartered `public = true`: it holds no key, so the door asks it
/// nothing, and every tapping scene runs beside it.
const PUBLIC_EVENTS: &str = "events-roadmap";

/// The second chain, and the public one: one resolved todo, so each has a head but no open work,
/// since a replica cannot write an empty chain's first object.
fn seed_chain(events: &Path) -> anyhow::Result<()> {
    let now = fpl::instant_of(SystemClock.now())
        .with_nanosecond(0)
        .expect("zero is always a valid nanosecond");
    let untrusted = prodrome_data::policy::Untrusted::of([Actor::new("triage")?]);
    let store = suzatary_record::record::open(events, untrusted);
    append_to(
        &store,
        suzatary_record::record::GENESIS,
        suzatary_record::record::stored(mk_created(
            "seedmarker",
            fpl::datetime_of(now - Duration::days(30))?,
            CAST.owner.actor,
            "the seed the operator lays by hand",
            "",
        )?),
    )?;
    append_to(
        &store,
        suzatary_record::record::GENESIS,
        suzatary_record::record::stored(mk_completed(
            "seedmarker",
            fpl::datetime_of(now - Duration::days(29))?,
            CAST.owner.actor,
            "",
        )?),
    )?;
    Ok(())
}

/// Dates are relative to now so a Decay prices the same each morning.
fn build_chain(root: &Path, stock: Stock) -> anyhow::Result<Option<Hash>> {
    let now = fpl::instant_of(SystemClock.now())
        .with_nanosecond(0)
        .expect("zero is always a valid nanosecond");
    let born = now - Duration::days(30);
    let made = now - Duration::days(20);
    let born_at = fpl::datetime_of(born)?;
    let made_at = fpl::datetime_of(made)?;
    let owner = CAST.owner.actor;
    let todos = &CAST.todos;

    let untrusted = prodrome_data::policy::Untrusted::of([Actor::new("triage")?]);
    let store = suzatary_record::record::open(root.join("events"), untrusted);
    let write = |event| {
        append_to(
            &store,
            suzatary_record::record::GENESIS,
            suzatary_record::record::stored(event),
        )
    };

    let authored = |todo: &cast::Todo, spec, detail: &str| -> anyhow::Result<()> {
        write(mk_authored(
            todo.id,
            made_at,
            owner,
            "todo",
            made_at,
            suzatary_record::record::MarkupSource::from_chain(todo.body),
            spec,
            todo.rationale.iter().map(|&line| line.to_owned()).collect(),
            "",
            suzatary_record::record::MarkupSource::from_chain(detail),
            None,
            todo.subtodos
                .iter()
                .map(|sub| mk_subtodo(sub.text, sub.done))
                .collect::<Result<_, _>>()?,
            Vec::new(),
            "",
        )?)?;
        Ok(())
    };

    if let Some(plan) = stock.plan() {
        plan.write(&write, now, born_at, made_at)?;
    }
    for todo in stock.kept(todos) {
        write(mk_created(todo.id, born_at, owner, todo.created, "")?)?;
        match todo.id {
            id if id == todos.urgent.id => authored(
                todo,
                mk_decay(
                    0.6,
                    0.05,
                    now + Duration::days(2),
                    Duration::days(14),
                    Some(now - Duration::days(12)),
                )?,
                todo.detail,
            )?,
            id if id == todos.flat.id => authored(todo, mk_flat(0.55)?, todo.detail)?,
            id if id == todos.checklist.id => authored(
                todo,
                mk_flat(0.72)?,
                &format!(
                    "{} Weights: #link(\"https://example.invalid/baggage\")[the airline's page].",
                    todo.detail
                ),
            )?,
            id if id == todos.resolved.id => {
                authored(todo, mk_flat(0.4)?, todo.detail)?;
                write(mk_completed(
                    todo.id,
                    fpl::datetime_of(made + Duration::days(1))?,
                    owner,
                    "",
                )?)?;
            }
            id if id == todos.high.id => authored(todo, mk_flat(0.88)?, todo.detail)?,
            id if id == CAST.unpriced.id => authored(todo, fpl::mk_absent(), todo.detail)?,
            _ => {
                write(agents_todo(made_at, made)?)?;
            }
        }
    }
    write_cast_groups(&write, stock, born_at, made_at)?;
    if matches!(stock, Stock::Apart) {
        changed_apart(root, &store, made)?;
    }
    Ok(linearised(&store)?.pop().map(|(name, _)| name))
}

/// The one todo of the apart stock, changed in its words and its number by two writers, neither of
/// whom held the other's change: one record appended to the store, and one to a copy of it taken
/// before, which the store then adopts.
fn changed_apart(
    root: &Path,
    store: &suzatary_record::record::EventStore,
    made: fpl::Instant,
) -> anyhow::Result<()> {
    let todo = &CAST.todos.flat;
    let untrusted = prodrome_data::policy::Untrusted::of([Actor::new("triage")?]);
    let apart = root.join("events-apart");
    super::fixture_live::copy_tree(&root.join("events"), &apart, Path::new(""))?;
    let replica = suzatary_record::record::open(apart, untrusted);
    let write = |held: &suzatary_record::record::EventStore, days, actor, body, level| {
        let at = fpl::datetime_of(made + Duration::days(days))?;
        let record = mk_authored(
            todo.id,
            at,
            actor,
            "todo",
            at,
            suzatary_record::record::MarkupSource::from_chain(body),
            mk_flat(level)?,
            vec!["the fare changed".to_owned()],
            "",
            suzatary_record::record::MarkupSource::empty(),
            None,
            Vec::new(),
            Vec::new(),
            "",
        )?;
        anyhow::Ok(append_to(
            held,
            suzatary_record::record::GENESIS,
            suzatary_record::record::stored(record),
        )?)
    };
    let owner = CAST.owner.actor;
    write(store, 5, owner, "Book the morning flight to Oslo", 0.45)?;
    let theirs = write(
        &replica,
        6,
        "assistant",
        "Book the flight to Oslo, with one bag",
        0.65,
    )?;
    store.adopt(&replica, &theirs, prodrome_data::husk::Sender::Stranger)?;
    Ok(())
}

/// One group for each group the cast names, so the list draws sections, and one group over them,
/// so the store has one top and is ranked.
fn write_cast_groups<E: std::error::Error + Send + std::marker::Sync + 'static>(
    write: &impl Fn(suzatary_record::record::TodoEvent) -> Result<Hash, E>,
    stock: Stock,
    born_at: prodrome_data::literal::Datetime,
    made_at: prodrome_data::literal::Datetime,
) -> anyhow::Result<()> {
    let todos = &CAST.todos;
    let owner = CAST.owner.actor;
    let mut members: BTreeMap<&str, Vec<TodoId>> = BTreeMap::new();
    for todo in stock
        .kept(todos)
        .into_iter()
        .filter(|todo| todo.id != todos.resolved.id)
    {
        members
            .entry(todo.group)
            .or_default()
            .push(TodoId::new(todo.id)?);
    }
    if members.len() < 2 {
        return Ok(());
    }
    let edges = |ids: Vec<TodoId>| ids.into_iter().map(Edge::to).collect::<Vec<_>>();
    let mut groups = Vec::new();
    for (at, (name, ids)) in members.into_iter().enumerate() {
        let mut edges = edges(ids);
        if let (Stock::Weighted, 0, Some(first)) = (stock, at, edges.first_mut()) {
            first.offset = 0.3;
        }
        let body = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
        let id = TodoId::new(name)?;
        write_group(&write, id.as_str(), &body, born_at, made_at, owner, edges)?;
        groups.push(id);
    }
    write_group(
        &write,
        "everything",
        "Everything",
        born_at,
        made_at,
        owner,
        edges(groups),
    )?;
    Ok(())
}

/// A group todo: a mean over its members at the strictness every group takes.
fn write_group<E: std::error::Error + Send + std::marker::Sync + 'static>(
    write: &impl Fn(suzatary_record::record::TodoEvent) -> Result<Hash, E>,
    id: &str,
    body: &str,
    born_at: prodrome_data::literal::Datetime,
    made_at: prodrome_data::literal::Datetime,
    owner: &str,
    edges: Vec<Edge>,
) -> anyhow::Result<()> {
    write(mk_created(id, born_at, owner, "", "")?)?;
    let spec = Group::new(PRIORITY_POWER, edges)?.term().clone();
    write(mk_authored(
        id,
        made_at,
        owner,
        "todo",
        made_at,
        suzatary_record::record::MarkupSource::from_chain(body),
        spec,
        vec!["a group of the cast's".to_owned()],
        "",
        suzatary_record::record::MarkupSource::empty(),
        None,
        Vec::new(),
        Vec::new(),
        "",
    )?)?;
    Ok(())
}

/// The agent's untrusted todo, served as typst source rather than HTML; its body holds
/// markup on purpose so the page must show the asterisks.
fn agents_todo(
    made_at: prodrome_data::literal::Datetime,
    made: fpl::Instant,
) -> anyhow::Result<suzatary_record::record::TodoEvent> {
    let todo = &CAST.todos.agents;
    let mail = &CAST.mail[0];
    Ok(mk_authored(
        todo.id,
        fpl::datetime_of(made + Duration::days(2))?,
        "triage",
        "todo",
        made_at,
        suzatary_record::record::MarkupSource::from_chain(todo.body),
        mk_flat(0.66)?,
        Vec::new(),
        "",
        suzatary_record::record::MarkupSource::empty(),
        Some(mk_source(
            mail.from.email,
            mail.subject,
            made_at,
            &suzatary_io_mail::mailbox::dedup::canonical_hash(seed_text(mail).as_bytes()),
            "",
            "",
        )),
        Vec::new(),
        Vec::new(),
        "",
    )?)
}

const FIXTURE_HEADER: &str = "\
# GENERATED by `suzatary-dev fixture-chain`. A fixture deployment: every path
# below is under a temp directory that goes away with the run.
#
# TWO PRIVATE CHAINS, like the real deployment (§10.2). The first is the
# cast's fixture every existing scene reads; the second is EMPTY, which is the
# interesting one — the browser suite's evidence that switching to a chain
# with no objects shows an empty list rather than the other chain's todos,
# and that a todo added there lands in `events-suzatary/` and nowhere else.
#
# AND ONE PUBLIC CHAIN, `roadmap`, as a deployment mounts its public store:
# its charter says `public = true`, so it holds no key, and every tap a scene
# makes is proven by the private chains alone.
#
# BOTH LOGINS ARE VIEWERS; only the writer is in `act_as`. That is the whole
# difference between a READING fixture server and the writing one, and it is
# the production rule rather than a test one: reading is `viewers`, writing
# is the strictly narrower door, and a login absent from it gets the real 403.
#
# No certificate: the binary refuses to run the fixture with one, so a
# fixture behind a real certificate is a fixture somebody could reach on
# purpose.
#
# THE SECRETARY (§10.3): `model` is a NAME nothing runs — the fixture server
# is handed `--model-fixture`, whose scripted arm answers instead. Naming it
# anyway keeps this file the same shape as the real one.
#
# A STATE FILE THAT DOES NOT EXIST. `state.json` is dedup metadata this
# fixture has never needed to write, so the disposition badge and every
# `suzatary mail new` path answer their ordinary absence.
#
# THE MAILDIR IS THE FIXTURE'S OWN (`fixturemailisolation`): `mail_fixture`
# seeds it and names its own notmuch config, so a search here can never
# answer with this box's real mail — and when it could not (no `notmuch` on
# `$PATH`, or `SUZATARY_FIXTURE_NO_MAIL=1`), `mail.notmuch_config` is simply
# absent below and the corpus refuses every search on purpose.
";

/// The fixture server's whole deployment with every path inside `root`, so a fixture can
/// never touch the live chains or the box's mail.
fn instance_file(
    root: &Path,
    (scheme, port): (&str, u16),
    repo: &Path,
    mail_config: Option<PathBuf>,
    settings: bool,
    propose: bool,
) -> File {
    let actor = |name: &str| Actor::new(name).expect("the fixture's actors are actors");
    let roster = || {
        ["assistant", "backfill", CAST.owner.actor, "triage"]
            .map(actor)
            .to_vec()
    };
    let chain = |name: &str, events: &str| Chain {
        name: ChainName::new(name).expect("a slug"),
        events: PathBuf::from(events),
        untrusted: vec![actor("triage")],
        actors: roster(),
        owner: actor(CAST.owner.actor),
        public_names: std::collections::BTreeMap::new(),
    };
    let web = Web {
        viewers: vec![
            Login::from_whois(WRITER_LOGIN),
            Login::from_whois(READER_LOGIN),
        ],
        app_url: format!("{scheme}://{HOST}:{port}"),
        act_as: BTreeMap::from([(Login::from_whois(WRITER_LOGIN), actor(WRITER_ACTOR))]),
        serving: Serving {
            host: HOST.to_owned(),
            port,
            tls_dir: root.join("tls"),
            dist: repo.join("web/dist"),
            briefings: root.join("briefings"),
        },
    };
    let mail = Mail {
        root: root.join("Mail"),
        state: root.join("state.json"),
        notmuch: PathBuf::from("notmuch"),
        notmuch_config: mail_config,
        mbsyncrc: root.join("mbsyncrc"),
        heartbeat: root.join("triage-heartbeat"),
        accounts: mail_accounts(),
        junk: suzatary_triage::mail::junk::ChurnList::default(),
    };
    File {
        repo: root.to_path_buf(),
        data: root.to_path_buf(),
        chains: vec![
            chain("life", "events"),
            chain("suzatary", "events-suzatary"),
            chain("roadmap", PUBLIC_EVENTS),
        ],
        follows: Vec::new(),
        measures: Vec::new(),
        web,
        mail,
        secretary: Secretary {
            conversations: root.join("secretary"),
            renders: root.join("secretary-render"),
            inbox: root.join("inbox"),
            memory: root.join("memory"),
            model: ModelName::parse("scripted").expect("a model name"),
            drive_cli: Some(root.join(FAKE_DRIVE)),
            ..Secretary::default()
        },
        agent: crate::instance::Triage::default(),
        persona: suzatary_base::persona::Persona::default(),
        notify: None,
        coding: (settings && propose).then(|| suzatary_connect::connect::Coding {
            routine: "trig01fixture".parse().expect("a routine id"),
            repo: "bmabsout/fixture".parse().expect("a repository"),
        }),
        upkeep: Some(crate::instance::Upkeep {
            chain: ChainName::new("suzatary").expect("a slug"),
        }),
        github: None,
        cache: None,
        plugins: Vec::new(),
        signatures: crate::instance::Signatures {
            root: fixture_root(),
        },
    }
}

/// What `suzatary-dev fixture-chain` was told.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The temp directory to build in.
    #[arg(long)]
    root: PathBuf,
    /// The port the fixture server will bind.
    #[arg(long)]
    port: u16,
    /// The Tailscale login the fixture whois answers with; the default
    /// may write.
    #[arg(long, default_value_t = WRITER_LOGIN.to_owned())]
    login: String,
    /// The checkout `instance.toml`'s `dist` points into.
    #[arg(long)]
    repo: PathBuf,
    /// Leave one triage card waiting in the Inbox; off by default so a server can show
    /// the empty Inbox.
    #[arg(long)]
    propose: bool,
    /// Write today's review and sweep: each the box's prompt and the secretary's answer, and the
    /// open triage card held with a reason.
    #[arg(long, requires = "propose")]
    reviewed: bool,
    /// Declare a calendar and write the fixture's own `secretspec.toml`; the caller must isolate
    /// `$HOME` and `$SECRETSPEC_PROVIDER`.
    #[arg(long)]
    settings: bool,
    /// Whether the fixture's model answered its last call; `unanswered` makes the box file the
    /// card that connects a model.
    #[arg(long, value_enum, default_value_t = Model::Answers)]
    model: Model,
    /// What is connected beyond the fixture's own, comma-separated: `calendar` connects one whose
    /// link is not set and leaves its removal standing as a card.
    #[arg(long, value_enum, value_delimiter = ',', requires = "settings")]
    connected: Vec<Connected>,
    /// Which of the cast's todos the life chain holds.
    #[arg(long, value_enum, default_value_t = Stock::Cast)]
    stock: Stock,
    /// The generated stores, for measuring a tab that holds large ones.
    /// A directory holding `cert.pem` and `key.pem` for the fixture's address: copied into the
    /// instance's `tls_dir`, where `serve` finds them, so the fixture speaks https (and `h2`, as
    /// the deployment does), and its base and `app_url` name https.
    #[arg(long)]
    tls: Option<PathBuf>,
    #[command(flatten)]
    bulk: Bulk,
}

/// What `fixture-chain` generates beyond its own tables, so a tab holds stores of the live shape.
#[derive(Debug, clap::Args)]
pub struct Bulk {
    /// How many more lines to write to the conversations, generated, for measuring a tab that
    /// holds a large store: half in one conversation, the rest in smaller ones.
    #[arg(long, default_value_t = 0)]
    lines: usize,
    /// How many conversations the lines are spread over, the shape of a store a year old: the
    /// first holds up to 400 of them and the rest are shared evenly. Zero halves them instead.
    #[arg(long, default_value_t = 0, requires = "lines")]
    conversations: usize,
    /// Which rules the generated lines' words are sealed under: `unversioned` seals them as a
    /// store written before lines recorded their rules, unscrubbed, which `migrate-scrub` seals
    /// again.
    #[arg(long, value_enum, default_value_t = Sealed::Current, requires = "lines")]
    sealed: Sealed,
    /// How many more lines to write to one conversation, `heavy`, the store's newest, after every
    /// other: the box's shape, where the conversation the secretary page opens to holds most of the
    /// lines. With it, the reseals are shared in proportion to each conversation's lines, so it
    /// holds most of them too.
    #[arg(long, default_value_t = 0, requires = "lines")]
    heavy: usize,
    /// How many more conversations to open, one line each, so the store has that many heads: a
    /// tab holding it names its replica by a frontier no longer than it would name one head by.
    #[arg(long, default_value_t = 0)]
    wide: usize,
    /// How many slots of the generated lines are sealed again, as `migrate-scrub` seals a slot
    /// written under older rules: shared evenly over the conversations, from each one's first
    /// line, each a line of its own after the conversation's last.
    #[arg(long, default_value_t = 0, requires = "lines")]
    reseals: usize,
    /// How many times each resealed slot is sealed again, each seal from the one before, as a
    /// store reads after that many changes to the rules: a box whose sweep has run holds every
    /// seal but the last as a husk (`migrate-scrub --apply` sweeps and husks them).
    #[arg(long, default_value_t = 1, requires = "reseals")]
    depth: usize,
    /// How many of the generated rounds carry a topic, the newest first, one each from eight
    /// names in turn, so the stream reads a topic store of the live shape.
    #[arg(long, default_value_t = 0, requires = "lines")]
    topics: usize,
    /// How many more proposals to file, in conversations of their own, every one but each tenth
    /// dismissed, so the inbox holds as many objects as a store a year old; each serves one of the
    /// generated todos in turn, where there are any.
    #[arg(long, default_value_t = 0)]
    proposals: usize,
    /// How many conversations the proposals are filed in, ten to each in turn, one of the ten
    /// open: the Inbox asks for the cards of each conversation that has an open one.
    #[arg(long, default_value = "1", requires = "proposals")]
    proposing: std::num::NonZeroUsize,
    /// How many more todos to write to a chain, as `<chain>=<count>`, generated, so the folds of the
    /// todo chains read chains of the live shape; given once for each chain. The proposals serve
    /// those of `life`.
    #[arg(long)]
    todos: Vec<Generated>,
    /// How many cards the box filed and took back to write into one conversation, `taken-back`,
    /// each after the box's message about it, with one card that waits in the middle.
    #[arg(long, default_value_t = 0)]
    taken_back: usize,
}

/// How many todos to generate on a chain, as `--todos` spells it: `<chain>=<count>`, then optionally
/// `,depth=<rewrites>` for that many more rewrites of every todo, a history as deep as a todo of the
/// live store has, and `,why=<characters>` for a reason of that length on each write, as long as the
/// live store's records are.
#[derive(Debug, Clone)]
pub struct Generated {
    chain: String,
    count: usize,
    depth: usize,
    why: usize,
}

impl std::str::FromStr for Generated {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let spelling =
            || format!("{s:?} is not <chain>=<count>[,depth=<rewrites>][,why=<characters>]");
        let (chain, sizes) = s.split_once('=').ok_or_else(spelling)?;
        let mut sizes = sizes.split(',');
        let number = |n: &str| n.parse::<usize>().map_err(|e| format!("{n:?}: {e}"));
        let mut generated = Generated {
            chain: chain.to_owned(),
            count: number(sizes.next().ok_or_else(spelling)?)?,
            depth: 0,
            why: 0,
        };
        for size in sizes {
            match size.split_once('=').ok_or_else(spelling)? {
                ("depth", n) => generated.depth = number(n)?,
                ("why", n) => generated.why = number(n)?,
                _ => return Err(spelling()),
            }
        }
        Ok(generated)
    }
}

impl Bulk {
    /// How many generated todos the life chain holds: the ones the proposals serve.
    fn life_todos(&self) -> usize {
        self.todos
            .iter()
            .filter(|g| g.chain == "life")
            .map(|g| g.count)
            .sum()
    }

    /// The todos, the proposals that serve them, then the lines, then their topics: each filing
    /// reads a small store of conversations.
    pub fn write(&self, read: &crate::instance::Instance) -> anyhow::Result<()> {
        for generated in &self.todos {
            bulk_todos(read, generated)?;
        }
        bulk_proposals(read, self.proposals, self.proposing, self.life_todos())?;
        bulk_lines(
            read,
            &sizes(self.lines, self.conversations, self.heavy, self.wide),
            self.sealed,
            Resealing::of(self.reseals, self.heavy),
            self.depth,
        )?;
        bulk_topics(read, self.topics)?;
        taken_back(read, self.taken_back)
    }
}

/// The conversation [`taken_back`] writes.
pub const TAKEN_BACK_CONVERSATION: &str = "taken-back";

/// `count` cards of one rule of the box, each filed and taken back again two hours later, and one
/// that still waits, in the middle.
fn taken_back(read: &crate::instance::Instance, count: usize) -> anyhow::Result<()> {
    use suzatary_base::conversation_id::ConversationId;
    use suzatary_base::reference::{ProposalRef, Reference};
    use suzatary_conversations::secretary::store::{Entry, Kind};
    use suzatary_inbox::secretary::acts::Act as BoxAct;
    use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
    use suzatary_inbox::secretary::responded::Withdrawal;
    use suzatary_services::web::{WebRequest, WebUrl};

    if count == 0 {
        return Ok(());
    }
    let refused =
        |refusal: suzatary_base::refusal::Refusal| anyhow::anyhow!("{}", refusal.message());
    let store = read.conversation_stores();
    let conversations = store.conversations();
    let inbox = read.inbox_store();
    let id = ConversationId::new(TAKEN_BACK_CONVERSATION)?;
    let now = fpl::instant_of(SystemClock.now())
        .with_nanosecond(0)
        .expect("zero is always a valid nanosecond");
    let cards = count + 1;
    let filed_at = |card: usize| {
        let left = i64::try_from(cards - card).expect("a fixture's count is small");
        fpl::datetime_of(now - Duration::hours(6 * left))
    };
    transcript::start(
        conversations,
        &id,
        &Entry::Opened {
            at: filed_at(0)?,
            title: suzatary_memory::secretary::words::Words::kept("Opening hours".to_owned()),
            model: "scripted".to_owned(),
            kind: Kind::Review,
        },
    )?;
    for card in 0..cards {
        // The box never files one act twice, so each card asks for its own address.
        let url: WebUrl = format!("https://www.example.org/hours?asked={card}").parse()?;
        let waits = card == count / 2;
        let at = filed_at(card)?;
        let why = if waits {
            "Ada asked for the opening hours before Friday"
        } else {
            "the page may have new opening hours"
        };
        let this = Reference::Proposal(ProposalRef {
            conversation: id.clone(),
            index: card,
        });
        conversations::append(
            conversations,
            &id,
            &suzatary_lines::secretary::spoken::noted(at, why.to_owned(), vec![this.clone()]),
        )?;
        let (_, object) = suzatary_topics::secretary::filed::file(
            conversations,
            &inbox,
            &[],
            at,
            suzatary_topics::secretary::filed::Filing {
                conversation: &id,
                proposer: proposer::Proposer::Box,
                proposal: Proposal::Act(BoxAct::Web {
                    request: WebRequest::Fetch { url: url.clone() },
                    rule: None,
                }),
                reasons: Reasons::new(why, vec![this])?,
                serves: None,
                revises: None,
            },
        )
        .map_err(refused)?;
        if !waits {
            inbox::withdraw(
                &inbox,
                &object,
                &transcript::writer(),
                at,
                Withdrawal::NoLongerNeeded {
                    why: "the box no longer needs this".to_owned(),
                },
            )
            .map_err(refused)?;
        }
    }
    Ok(())
}

/// Each bulk conversation and how many lines it holds. With no `conversations`, half the `count`
/// lines in `bulk-0` and each next one half the size of the last; else up to 400 in `bulk-0` and
/// the rest shared evenly, at least two to a conversation (its opening and a question), so fewer
/// conversations where the lines do not stretch. Then `wide` of one line each, and last `heavy`
/// in one conversation, `heavy`, the newest.
fn sizes(count: usize, conversations: usize, heavy: usize, wide: usize) -> Vec<(String, usize)> {
    let mut sizes = Vec::new();
    if conversations == 0 {
        let mut left = count;
        while left > 0 {
            let size = (left / 2).max(left.min(20));
            sizes.push(size);
            left -= size;
        }
    } else {
        let first = count.min(400);
        sizes.push(first);
        let rest = count - first;
        let others = (conversations - 1).min(rest / 2);
        sizes.extend((0..others).map(|n| rest / others + usize::from(n < rest % others)));
    }
    let mut named: Vec<(String, usize)> = sizes
        .into_iter()
        .filter(|size| *size > 0)
        .enumerate()
        .map(|(n, size)| (format!("bulk-{n}"), size))
        .collect();
    // `bulk-0` begins the store, so a store of `wide` conversations alone opens it with one line.
    if named.is_empty() && wide > 0 {
        named.push(("bulk-0".to_owned(), 1));
    }
    named.extend((0..wide).map(|n| (format!("wide-{n}"), 1)));
    if heavy > 0 {
        named.push(("heavy".to_owned(), heavy));
    }
    named
}

#[derive(Clone, Copy)]
enum Resealing {
    /// This many, shared evenly, each conversation's share of what is left.
    Evenly(usize),
    /// This many, each conversation's share in proportion to its lines.
    BySize(usize),
}

impl Resealing {
    /// Evenly, as every scene's store, unless one conversation is `heavy`.
    fn of(reseals: usize, heavy: usize) -> Self {
        if heavy > 0 {
            Self::BySize(reseals)
        } else {
            Self::Evenly(reseals)
        }
    }

    fn share(self, sizes: &[(String, usize)], n: usize, left: usize) -> usize {
        match self {
            Self::Evenly(_) => left.div_ceil(sizes.len() - n),
            Self::BySize(_) => {
                let rest: usize = sizes[n..].iter().map(|(_, size)| size).sum();
                (left * sizes[n].1).div_ceil(rest.max(1))
            }
        }
    }

    fn total(self) -> usize {
        match self {
            Self::Evenly(n) | Self::BySize(n) => n,
        }
    }
}

/// The lines `sizes` names written to new conversations, each with its words locked under a key of its own
/// as the box locks them: a model's answer of about 6 kB in three blocks and a person's question,
/// alternating, in words outside ASCII and with digits, the text the scrub is slowest on;
/// `wide-0` onwards, if any, hold their opening line alone. Each is sealed as `sealed` says, and
/// `reseals` of their slots are sealed again, each `depth` times.
fn bulk_lines(
    read: &crate::instance::Instance,
    sizes: &[(String, usize)],
    sealed: Sealed,
    reseals: Resealing,
    depth: usize,
) -> anyhow::Result<()> {
    use prodrome_data::event::Actor;
    use suzatary_base::conversation_id::ConversationId;
    use suzatary_lines::secretary::line_event::LineEvent;
    use suzatary_memory::secretary::line_words::LineWords;

    let count: usize = sizes.iter().map(|(_, size)| size).sum();
    if count == 0 {
        return Ok(());
    }
    let stores = read.conversation_stores();
    let conversations = stores.conversations();
    // Through the store itself first, which begins it if nothing has.
    let start = fpl::instant_of(SystemClock.now())
        - Duration::seconds(i64::try_from(count + reseals.total() * depth)? + 60);
    transcript::start(
        conversations,
        &ConversationId::new("bulk-0")?,
        &bulk_opening(0, fpl::datetime_of(start)?),
    )?;
    let mut events: Vec<LineEvent> = Vec::new();
    let writer = Actor::new(suzatary_secretary::secretary::WRITES_AS.actor())?;
    let mut written = 0u32;
    let mut resealing = reseals.total();
    for (n, (id, size)) in sizes.iter().enumerate() {
        let id = ConversationId::new(id.clone())?;
        let mut share = reseals.share(sizes, n, resealing);
        let mut slots: Vec<(suzatary_memory::secretary::locked_text::TextKey, LineWords)> =
            Vec::new();
        for line in usize::from(n == 0)..*size {
            written += 1;
            let at = fpl::datetime_of(start + Duration::seconds(i64::from(written)))?;
            let entry = bulk_line(n, line, at);
            let held = u32::try_from(line)?;
            let (event, keys) = sealed.write(
                id.clone(),
                writer.clone(),
                held,
                &entry,
                conversations.entropy,
            )?;
            for key in &keys {
                conversations.keys.set(&key.name(), key)?;
            }
            if share > 0 {
                let words = suzatary_lines::secretary::line_shape::split(&entry.entry())
                    .1
                    .unwrap_or_default();
                let before = slots.len();
                slots.extend(keys.into_iter().zip(words).take(share));
                share -= slots.len() - before;
            }
            events.push(event);
        }
        let mut held = u32::try_from(*size)?;
        for (key, words) in slots {
            let words = suzatary_held::redact::Scrubbed::of(&words)?;
            let mut from = key.name();
            for _ in 0..depth {
                written += 1;
                let at = fpl::datetime_of(start + Duration::seconds(i64::from(written)))?;
                let (event, opens) = LineEvent::reseal(
                    id.clone(),
                    at,
                    writer.clone(),
                    held,
                    key.name(),
                    from,
                    &words,
                    conversations.entropy,
                )?;
                conversations.keys.set(&opens.name(), &opens)?;
                events.push(event);
                from = opens.name();
                held += 1;
            }
            resealing -= 1;
        }
    }
    appended(conversations.lines, events)
}

fn bulk_opening(
    n: usize,
    at: prodrome_data::literal::Datetime,
) -> suzatary_lines::secretary::spoken::Plain {
    use suzatary_conversations::secretary::store::{Entry, Kind};
    use suzatary_memory::secretary::words::Words;
    Entry::Opened {
        at,
        title: Words::kept(format!("Bulk conversation {n}")),
        model: "scripted/fixture".to_owned(),
        kind: Kind::Topic,
    }
}

/// Line `line` of the bulk conversation `n`, written at `at`: its opening, then a person's
/// question and a model's answer of about 6 kB in three blocks, alternating. A bulk conversation
/// holds the owner's stamped questions and the box's answers to them, and nothing from outside:
/// each answer's call was sent only those, so it carries clean.
fn bulk_line(
    n: usize,
    line: usize,
    at: prodrome_data::literal::Datetime,
) -> suzatary_lines::secretary::answer::BoxLine {
    use suzatary_conversations::secretary::store::Entry;
    use suzatary_conversations::secretary::taint::Taint;
    use suzatary_lines::secretary::answer::{Answer, BoxLine};
    use suzatary_lines::secretary::spoken::Spoken;
    if line == 0 {
        BoxLine::Plain(bulk_opening(n, at))
    } else if line % 2 == 1 {
        BoxLine::Plain(Entry::Said {
            at,
            turn: Spoken::person(
                format!(
                    "Question {line} sur le permis n° 4821, posée à nouveau — 確認してください。"
                ),
                Vec::new(),
                Vec::new(),
            ),
            by: Some("ada".into()),
        })
    } else {
        BoxLine::Answer(Answer::replied(
            at,
            [0, 1, 2]
                .map(|part| {
                    format!(
                        "Réponse {line}, partie {part} : le registre a le formulaire du 25/10. "
                    )
                    .repeat(30)
                })
                .join("\n\n"),
            Vec::new(),
            Taint::Clean,
        ))
    }
}

/// `events` appended to `store` in order, through a store in memory holding what `store`
/// holds, and the objects they made handed to `store` at once: one read of the store, where an
/// append each would read it again for every event.
fn appended<E: prodrome_data::schema::Schema<Vocabulary: Default>>(
    store: &dyn suzatary_store::store::Prodrome<E>,
    events: Vec<E>,
) -> anyhow::Result<()> {
    appended_at(store, E::Vocabulary::default(), events)
}

fn appended_at<E: prodrome_data::schema::Schema>(
    store: &dyn suzatary_store::store::Prodrome<E>,
    schema: E::Vocabulary,
    events: Vec<E>,
) -> anyhow::Result<()> {
    use prodrome_data::event::canonical_envelope;
    use prodrome_store::store::{MemoryStore, Replica as _};
    let held = store.objects()?;
    let memory: MemoryStore<E> = MemoryStore::at(schema);
    let prints: std::collections::BTreeMap<Hash, Vec<u8>> = held
        .iter()
        .map(|(name, object)| (*name, canonical_envelope(object).into_bytes()))
        .collect();
    // The store on disk is the copy's keeper of record: a husk it holds is taken as one.
    memory.receive(
        prints.keys().copied().collect(),
        &|name| prints.get(name).cloned(),
        prodrome_data::husk::Sender::Keeper,
    )?;
    for event in events {
        memory.append(event)?;
    }
    let new: Vec<(Hash, String)> = memory
        .held()?
        .dag
        .objects()
        .iter()
        .filter(|(name, _)| !prints.contains_key(*name))
        .map(|(name, object)| (*name, canonical_envelope(object)))
        .collect();
    store.accept(&new)?;
    Ok(())
}

fn bulk_todo(n: usize) -> String {
    format!("bulk-todo-{n}")
}

/// `count` todos on a chain: each created, written with a deadline one to sixty days away,
/// and written again a day later, then rewritten `depth` more times a minute apart, every fifth then
/// completed.
fn bulk_todos(read: &crate::instance::Instance, generated: &Generated) -> anyhow::Result<()> {
    let Generated {
        chain,
        count,
        depth,
        why,
    } = generated;
    let depth = i64::try_from(*depth)?;
    let count = *count;
    if count == 0 {
        return Ok(());
    }
    let now = fpl::instant_of(SystemClock.now());
    let owner = CAST.owner.actor;
    let born = fpl::datetime_of(now - Duration::days(30))?;
    let reason: String = "The office closes early. "
        .chars()
        .cycle()
        .take(*why)
        .collect();
    let rationale = Vec::from_iter((!reason.is_empty()).then_some(reason));
    let mut events = Vec::new();
    for n in 0..count {
        let id = bulk_todo(n);
        events.push(mk_created(
            &id,
            born,
            owner,
            &format!("Le dossier n° {n}"),
            "",
        )?);
        let due = now + Duration::days(i64::try_from(1 + n % 60)?);
        let rewrites = (0..depth).map(|k| (Duration::days(18) - Duration::minutes(k), 0.4));
        let writes = [(Duration::days(20), 0.6), (Duration::days(19), 0.5)]
            .into_iter()
            .chain(rewrites);
        for (ago, start) in writes {
            events.push(mk_authored(
                &id,
                fpl::datetime_of(now - ago)?,
                owner,
                "todo",
                born,
                suzatary_record::record::MarkupSource::from_chain(format!(
                    "Le dossier n° {n}, à rendre"
                )),
                mk_decay(start, 0.05, due, Duration::days(14), Some(now - ago))?,
                rationale.clone(),
                "",
                suzatary_record::record::MarkupSource::from_chain(""),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )?);
        }
        if n % 5 == 0 {
            events.push(mk_completed(
                &id,
                fpl::datetime_of(now - Duration::days(1))?,
                owner,
                "",
            )?);
        }
    }
    appended_at(
        &crate::commands::store_of(read.chain(Some(chain))?),
        chain_vocabulary(),
        events
            .into_iter()
            .map(suzatary_record::record::stored)
            .collect(),
    )
}

/// `count` proposals, ten at a time to each of `proposing` conversations in turn, each an email to
/// the counsel, every one but each tenth dismissed: the inbox's objects of a store a year old. Each
/// serves one of the `todos` generated todos in turn, where there are any.
fn bulk_proposals(
    read: &crate::instance::Instance,
    count: usize,
    proposing: std::num::NonZeroUsize,
    todos: usize,
) -> anyhow::Result<()> {
    use prodrome_data::event::Actor;
    use suzatary_base::conversation_id::ConversationId;
    use suzatary_conversations::secretary::store::{Entry, Kind};
    use suzatary_inbox::secretary::proposal::{Draft, Proposal, Reasons};
    const PER_OPEN: usize = 10;
    if count == 0 {
        return Ok(());
    }
    let store = read.conversation_stores();
    let conversations = store.conversations();
    let inbox = read.inbox_store();
    let now = SystemClock.now();
    let ids = (0..proposing.get())
        .map(|k| ConversationId::new(format!("bulk-proposals-{k}")))
        .collect::<Result<Vec<_>, _>>()?;
    for id in &ids {
        transcript::start(
            conversations,
            id,
            &Entry::Opened {
                at: now,
                title: suzatary_memory::secretary::words::Words::kept("Letters".to_owned()),
                model: "scripted/fixture".to_owned(),
                kind: Kind::Topic,
            },
        )?;
    }
    let owner = Actor::new(WRITER_ACTOR)?;
    for (n, id) in (0..count).zip(
        ids.iter()
            .flat_map(|id| std::iter::repeat_n(id, PER_OPEN))
            .cycle(),
    ) {
        let (_, object) = suzatary_topics::secretary::filed::file(
            conversations,
            &inbox,
            &[],
            now,
            suzatary_topics::secretary::filed::Filing {
                conversation: id,
                proposer: proposer::Proposer::Secretary,
                proposal: Proposal::Email(Draft {
                    account: CAST.owner.email.to_owned(),
                    to: vec![CAST.counsel.email.to_owned()],
                    cc: Vec::new(),
                    subject: format!("Le formulaire n° {n}"),
                    body: format!("Bonjour, voici le formulaire n° {n} du 25/10."),
                    attachments: Vec::new(),
                }),
                reasons: Reasons::new(
                    "the counsel asked for the form",
                    vec![format!("todo:life/{}", CAST.todos.urgent.id).parse()?],
                )?,
                serves: if todos == 0 {
                    None
                } else {
                    Some(format!("todo:life/{}", bulk_todo(n % todos)).parse()?)
                },
                revises: None,
            },
        )
        .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
        if n % PER_OPEN != 0 {
            inbox::dismiss(&inbox, &object, &owner, now, "sent by hand")
                .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
        }
    }
    Ok(())
}

fn bulk_topics(read: &crate::instance::Instance, count: usize) -> anyhow::Result<()> {
    use prodrome_data::event::Actor;
    use suzatary_lines::secretary::targets::rounds;
    use suzatary_topics::secretary::topics::topic::Topic;
    const NAMES: [&str; 8] = [
        "permits", "travel", "taxes", "garden", "health", "family", "school", "car",
    ];
    let listed = conversations::list(read.conversation_stores().conversations())
        .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    if count == 0 {
        return Ok(());
    }
    let topics = read.secretary.topics.open();
    topics.begin()?;
    let actor = Actor::new(suzatary_secretary::secretary::WRITES_AS.actor())?;
    let at = SystemClock.now();
    let names = NAMES.map(Topic::new);
    let mut events = Vec::new();
    let generated = listed
        .iter()
        .filter(|stored| stored.id.as_str().starts_with("bulk-"))
        .flat_map(rounds)
        .take(count);
    for round in generated {
        let topic = names[events.len() % NAMES.len()].clone()?;
        events.push(prodrome_tags::membership::added::<
            suzatary_topics::secretary::topics::reading::Topics,
        >(round.target(), topic, at, actor.clone()));
    }
    appended(&topics.memberships, events)
}

/// Which rules a fixture's generated lines are sealed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Sealed {
    /// The current rules, scrubbed, as the box writes every line: a model's turn with its carry.
    Current,
    /// No recorded rules and not scrubbed, as a line written before lines recorded them, and
    /// before a model's turn stored its carry.
    Unversioned,
}

impl Sealed {
    fn write(
        self,
        id: suzatary_base::conversation_id::ConversationId,
        writer: prodrome_data::event::Actor,
        held: u32,
        line: &suzatary_lines::secretary::answer::BoxLine,
        entropy: &dyn suzatary_base::capability::Entropy,
    ) -> Result<
        (
            suzatary_lines::secretary::line_event::LineEvent,
            Vec<suzatary_memory::secretary::locked_text::TextKey>,
        ),
        suzatary_lines::secretary::line_event::NotALine,
    > {
        use suzatary_lines::secretary::answer::BoxLine;
        use suzatary_lines::secretary::line_event::LineEvent;
        match (self, line) {
            (Sealed::Current, BoxLine::Answer(answer)) => {
                LineEvent::answered(id, writer, held, answer, entropy)
            }
            (Sealed::Current, BoxLine::Plain(entry)) => {
                LineEvent::write(id, writer, held, entry, entropy)
            }
            (Sealed::Unversioned, line) => LineEvent::written_under(
                &suzatary_memory::secretary::scrubbed_under::ScrubbedUnder::Unversioned,
                id,
                writer,
                held,
                &line.entry(),
                entropy,
            ),
        }
    }
}

/// What a fixture has connected beyond its own tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Connected {
    /// A calendar whose link is not set, and its removal standing.
    Calendar,
    /// Two Gmail tables of one bundle, whose one client the box asks for.
    Gmail,
}

/// Which of the cast's todos the life chain holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Stock {
    /// Every todo of the cast.
    Cast,
    /// Open todos priced at 0.5 or more, so nothing needs attention.
    Calm,
    /// One resolved todo and no open one.
    Settled,
    /// One open todo, so the page draws one group.
    Lone,
    /// No todo of the cast: a store of situations and the actions that move them, so the box
    /// prices each action under its root.
    Planned,
    /// The planned stock's situations and actions under no group, so no root and no price.
    Unrooted,
    /// A plan of sixty actions with long titles: deadlines ahead and missed, actions that wait on
    /// others, and one that serves two situations.
    Stall,
    /// The planned stock without its top group, so two groups stand at the top and no root.
    Split,
    /// Every todo of the cast, the first member of the first group counting little to it, so the
    /// list draws that group's note.
    Weighted,
    /// One open todo that two writers changed apart, so its page draws the notice of a conflict.
    Apart,
}

impl Stock {
    /// The todos this stock writes, in the order the chain appends them.
    fn kept(self, todos: &cast::Todos) -> Vec<&cast::Todo> {
        match self {
            Stock::Cast | Stock::Weighted => {
                todos.all().into_iter().chain([&CAST.unpriced]).collect()
            }
            Stock::Calm => vec![&todos.flat, &todos.checklist, &todos.high],
            Stock::Settled => vec![&todos.resolved],
            Stock::Lone | Stock::Apart => vec![&todos.flat],
            Stock::Planned | Stock::Unrooted | Stock::Split | Stock::Stall => Vec::new(),
        }
    }

    /// The plan it writes: situations, the groups over them and the actions that move them.
    fn plan(self) -> Option<Plan> {
        match self {
            Stock::Planned => Some(plan::planned()),
            Stock::Unrooted => Some(plan::unrooted()),
            Stock::Split => Some(plan::split()),
            Stock::Stall => Some(plan::stall()),
            Stock::Cast
            | Stock::Calm
            | Stock::Settled
            | Stock::Lone
            | Stock::Weighted
            | Stock::Apart => None,
        }
    }
}

impl Stock {
    /// The ids of the todos this stock leaves open, and of those it leaves done.
    fn stands(self) -> (Vec<String>, Vec<String>) {
        if let Some(plan) = self.plan() {
            return (plan.actions(), Vec::new());
        }
        let (done, open) = self
            .kept(&CAST.todos)
            .iter()
            .map(|todo| todo.id.to_owned())
            .partition(|id| *id == CAST.todos.resolved.id);
        (open, done)
    }
}

/// What the fixture's model health says of its scripted model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Model {
    /// It answers, as a scripted model does.
    Answers,
    /// Its last call failed: no model answers on this box.
    Unanswered,
}

pub fn run(args: &Args) -> anyhow::Result<()> {
    build(args)
}

/// What `suzatary-dev fixture-triage` was told.
#[derive(Debug, clap::Args)]
pub struct TriageArgs {
    /// The fixture deployment's instance file.
    #[arg(long)]
    instance: PathBuf,
    /// Instead, add and complete each of these todos at 40%, each filed as its own card.
    #[arg(long)]
    hold: Vec<String>,
}

/// `suzatary-dev fixture-triage`: run the agent's writer again, so a scene can check that the
/// same acts file no second card, or with `--hold` leave a card a writing login can tap.
///
/// # Errors
/// The instance being unreadable.
pub fn triage(args: &TriageArgs) -> anyhow::Result<()> {
    let ran = match args.hold.as_slice() {
        [] => triage_run(&args.instance),
        todos => held_run(&args.instance, todos),
    };
    match ran {
        Ok(()) => {
            println!("{}", serde_json::json!({ "ran": true, "refused": "" }));
            Ok(())
        }
        Err(refused) => {
            println!(
                "{}",
                serde_json::json!({ "ran": false, "refused": refused.to_string() })
            );
            Ok(())
        }
    }
}

/// A mail sync that read every account of the instance file, whole, at the moment it is asked.
pub struct ReadNow(crate::instance::InstanceEdits);

impl ReadNow {
    #[must_use]
    pub fn of(instance: &crate::instance::Instance) -> Self {
        Self(crate::instance::InstanceEdits::of(instance))
    }

    fn read(&self) -> Result<Synced, SyncFailure> {
        let declared = self
            .0
            .declared()
            .map_err(|failed| SyncFailure(failed.to_string()))?;
        let at = SystemClock.now();
        let began = prodrome_data::instant::instant_of(at);
        let accounts = || {
            declared
                .accounts
                .accounts()
                .iter()
                .map(|held| held.email.clone())
        };
        Ok(Synced {
            at,
            report: SyncReport {
                read: accounts().map(|account| (account, began)).collect(),
                synced: accounts()
                    .map(|account| AccountSync {
                        account,
                        outcome: Outcome::Succeeded,
                        tail: String::new(),
                    })
                    .collect(),
                notmuch: String::new(),
                unheld: None,
            },
        })
    }
}

impl MailSync for ReadNow {
    fn last(&self) -> Result<Option<Synced>, SyncFailure> {
        self.read().map(Some)
    }

    fn start(&self, _since: Datetime) -> Result<Option<Synced>, SyncFailure> {
        self.read().map(Some)
    }
}

/// A model that reads its answers off a script, for tests that cannot depend on a real
/// model; everything past the model is real.
///
/// Lines are matched, not consumed in order, so no scene depends on another: the first
/// whose `when` is a substring of the last turn answers, and an empty `when` is the fallback.
#[derive(Debug)]
pub struct Scripted {
    lines: Vec<Line>,
    name: String,
}

/// One scripted answer; the reply is raw text through the real `Reply::parse`, so a
/// malformed script fails as a malformed model answer would.
#[derive(Debug, serde::Deserialize)]
struct Line {
    #[serde(default)]
    when: String,
    reply: String,
    /// A file the model waits for, and deletes, before it answers; the round's own halt also ends
    /// the wait, so a scene's Stop always comes before the answer, which the box then drops.
    #[serde(default)]
    release: Option<PathBuf>,
    /// Whether the reply goes to `on_delta` a line at a time, a pause after each, so a page draws
    /// each fragment; else the model streams nothing.
    #[serde(default)]
    stream: bool,
}

impl Scripted {
    /// A script written in code: `(when, reply)`, matched as a file's are.
    #[must_use]
    pub fn answering(lines: &[(&str, String)]) -> Self {
        Self {
            lines: lines
                .iter()
                .map(|(when, reply)| Line {
                    when: (*when).to_owned(),
                    reply: reply.clone(),
                    release: None,
                    stream: false,
                })
                .collect(),
            name: "scripted/fixture".to_owned(),
        }
    }

    /// # Errors
    /// A file that is not there, or one that is not a list of `{when, reply}`.
    pub fn reading(path: &std::path::Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading the model script {}", path.display()))?;
        let lines: Vec<Line> = serde_json::from_str(&text)
            .with_context(|| format!("{} is a list of {{when, reply}}", path.display()))?;
        Ok(Self {
            lines,
            name: format!("scripted/{}", path.display()),
        })
    }

    /// What the last turn offers to match on: its text, or the verb that just answered.
    ///
    /// A refused call is cued by the verb and the words it refused with, so a script can answer a
    /// refusal as the model would.
    /// A question with a reference attached ends on the `reference` verb's answer, since
    /// the box loads it first, so such a scene's script needs a line for that.
    fn cue(conversation: &suzatary_conversations::secretary::model::Conversation) -> String {
        match conversation.turns.last() {
            Some(
                suzatary_conversations::secretary::model::Turn::Person { text, .. }
                | suzatary_conversations::secretary::model::Turn::Model { text, .. }
                | suzatary_conversations::secretary::model::Turn::Act { text, .. },
            ) => text.clone(),
            Some(suzatary_conversations::secretary::model::Turn::Tool {
                verb,
                answer,
                outcome,
                ..
            }) if outcome.refused() => format!("{verb} refused: {answer}"),
            Some(suzatary_conversations::secretary::model::Turn::Tool { verb, .. }) => {
                verb.to_string()
            }
            Some(suzatary_conversations::secretary::model::Turn::Erased { words, .. }) => {
                suzatary_conversations::secretary::turn_shape::prose(words)
            }
            None => String::new(),
        }
    }
}

impl suzatary_conversations::secretary::model::Model for Scripted {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn streamed(
        &self,
        conversation: &suzatary_conversations::secretary::model::Conversation,
        _tools: &serde_json::Value,
        on_delta: &dyn Fn(&str),
        _halt: &suzatary_conversations::secretary::model::Halt,
    ) -> Result<
        suzatary_conversations::secretary::model::Reply,
        suzatary_conversations::secretary::model::ModelError,
    > {
        let cue = Self::cue(conversation);
        let line = self
            .lines
            .iter()
            .find(|line| line.when.is_empty() || cue.contains(&line.when))
            .ok_or_else(|| {
                suzatary_conversations::secretary::model::ModelError::Failed(format!(
                    "the script has no line for {cue:?}"
                ))
            })?;
        if let Some(release) = &line.release {
            // Until the scene lets it answer, or a Stop pulls the round's halt, whose reply the box drops.
            while !pulled::halted() && std::fs::remove_file(release).is_err() {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        if line.stream {
            for fragment in line.reply.split_inclusive('\n') {
                on_delta(fragment);
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
        }
        Ok(suzatary_conversations::secretary::model::Reply::parse(
            &line.reply,
        ))
    }
}

/// `pin`'s keys as the lines of a `[[plugins]]` table.
fn spelled(pin: &Pin) -> String {
    pin.spelled()
        .iter()
        .map(|(key, value)| format!("{key} = \"{value}\"\n"))
        .collect::<Vec<_>>()
        .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = suzatary_testkit::this_test().join(format!("fixture-mail-{name}"));
        std::fs::create_dir_all(&dir).expect("a writable temp directory");
        dir
    }

    /// Whether a script line that waits for a release nobody writes, asked under `halt`, answered
    /// within five seconds; `pull_after` pulls `halt` that long after it is asked. A line still
    /// waiting is then released, so no test leaves it polling.
    fn line_answers(
        name: &str,
        halt: &suzatary_conversations::secretary::model::Halt,
        pull_after: Option<std::time::Duration>,
    ) -> bool {
        use suzatary_conversations::secretary::model::Model;
        let release = scratch(name).join("release");
        let script = Scripted {
            lines: vec![Line {
                when: String::new(),
                reply: r#"{"say": "stopped before it landed"}"#.to_owned(),
                release: Some(release.clone()),
                stream: false,
            }],
            name: "scripted/test".to_owned(),
        };
        let (answered, heard) = std::sync::mpsc::channel();
        let asking = halt.clone();
        std::thread::spawn(move || {
            let _asking = pulled::Asking::of(&asking);
            let asked = suzatary_conversations::secretary::model::Conversation {
                system: String::new(),
                context: suzatary_conversations::secretary::model::Context::default(),
                earlier: Vec::new(),
                turns: Vec::new(),
            };
            let _sent = answered.send(script.turn(&asked, &serde_json::json!([])).is_ok());
        });
        if let Some(after) = pull_after {
            std::thread::sleep(after);
            halt.stop(prodrome_data::event::Actor::new("ada").expect("an actor"));
        }
        let within = heard.recv_timeout(std::time::Duration::from_secs(5));
        if within.is_err() {
            std::fs::write(&release, "").expect("the release is written");
            let _ended = heard.recv();
        }
        within.unwrap_or(false)
    }

    #[test]
    fn a_waiting_script_line_ends_on_its_own_rounds_halt_whenever_it_is_pulled() {
        let ada = || prodrome_data::event::Actor::new("ada").expect("an actor");
        let before = suzatary_conversations::secretary::model::Halt::new();
        before.stop(ada());
        assert!(
            line_answers("halt-before", &before, None),
            "pulled before it was asked"
        );
        assert!(
            line_answers(
                "halt-during",
                &suzatary_conversations::secretary::model::Halt::new(),
                Some(std::time::Duration::from_millis(200))
            ),
            "pulled while it waits"
        );
        suzatary_conversations::secretary::model::Halt::new().stop(ada());
        assert!(
            !line_answers(
                "halt-other",
                &suzatary_conversations::secretary::model::Halt::new(),
                None
            ),
            "another round's halt, pulled, does not end it"
        );
    }

    #[test]
    fn suzatary_fixture_no_mail_skips_the_database_entirely() {
        let root = scratch("no-mail");
        let built = mail_fixture(&root, true);
        assert!(built.expect("no error, just no mail").is_none());
        assert!(!root.join("notmuch-config").exists());
        assert!(!root.join("Mail").exists());
    }

    #[test]
    fn a_relative_fixture_root_is_anchored_before_notmuch_sees_it() {
        let anchored = fixture_mail_root(Path::new("scratch/fixture")).expect("cwd is readable");
        assert!(anchored.is_absolute(), "{}", anchored.display());
        assert!(
            anchored.ends_with("scratch/fixture/Mail"),
            "{}",
            anchored.display()
        );
        let cwd = std::env::current_dir().expect("cwd is readable");
        assert!(
            anchored.starts_with(&cwd),
            "anchored to the working directory, never $HOME"
        );
    }

    #[test]
    fn a_configured_fixture_seeds_a_searchable_database() {
        let root = scratch("seeded");
        let config = mail_fixture(&root, false)
            .expect("notmuch is on PATH in the shell these tests run in")
            .expect("a config when notmuch is present and nothing muted it");
        assert!(config.exists());

        let output = Command::new("notmuch")
            .args([
                "search",
                "--format=json",
                "--output=messages",
                &CAST.counsel.name.to_lowercase(),
            ])
            .env("NOTMUCH_CONFIG", &config)
            .output()
            .expect("notmuch runs against the fixture's own config");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let ids: Vec<String> = serde_json::from_slice(&output.stdout).expect("notmuch's json");
        assert_eq!(
            ids.len(),
            1,
            "exactly the one seeded message from counsel, never this box's mail"
        );
    }

    /// Deleting an account's mail tells the index before the tap answers.
    #[test]
    fn forgotten_mail_reads_as_no_longer_stored_at_once() {
        use suzatary_held::mail_error::MailError;
        use suzatary_mail::mail::cache::Forget as _;
        use suzatary_mail::mail::mailbox::Mailbox as _;

        let root = scratch("forgotten");
        let config = mail_fixture(&root, false)
            .expect("notmuch is on PATH in the shell these tests run in")
            .expect("a config when notmuch is present and nothing muted it");
        let mail_root = fixture_mail_root(&root).expect("the mail root");
        let account = mail_account();
        let mailbox = suzatary_io_mail::mailbox::Notmuch::new(
            &mail_root,
            suzatary_io_local::state::Ledger::new(
                root.join("state.json"),
                root.join("local.json"),
                || {
                    suzatary_mail::mail::dedup_key::DedupKey::of(
                        &suzatary_base::capability::Secret::new("3c".repeat(32)),
                    )
                    .map_err(|refused| refused.to_string())
                },
            ),
            suzatary_io_mail::mailbox::located::Located::open(root.join("located")),
            Roster::new(vec![account.clone()]).expect("one account is a roster"),
        )
        .with_config(&config);
        let id = CAST.mail[0].msgid;
        let first = mailbox.message(id);
        assert!(first.is_ok(), "the seeded message reads first: {first:?}");

        let forgot = crate::mail_cache::MailCache::new(
            mail_root,
            PathBuf::from("notmuch"),
            Some(config),
            root.join("sync.lock"),
        )
        .forget(&account);
        assert!(
            matches!(forgot, suzatary_mail::mail::cache::Forgot::Deleted { .. }),
            "{forgot:?}"
        );

        let inbox = suzatary_api::routes::inbox(&mailbox, None, 50, None).expect("the inbox reads");
        assert!(inbox.messages.is_empty(), "{:?}", inbox.messages);
        assert!(
            matches!(mailbox.message(id), Err(MailError::Absent { .. })),
            "a message of it is absent, which the route says is no longer stored"
        );
    }
}
