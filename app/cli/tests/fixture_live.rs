//! `suzatary-dev fixture-live` over a deployment that names a certificate: the copy names none
//! and holds none, so the browser suite's server serves it as a loopback viewer, which `serve`
//! refuses to do beside a certificate. And the copy is read as it was copied: a server over it
//! with `--no-noticing` files none of the cards its missing secrets owe.

use std::io::BufRead as _;
use std::path::Path;
use std::process::{Command, Stdio};
use suzatary_inbox::secretary::calendar_insert::CalendarInsert;

fn fixture(root: &Path) -> Command {
    use suzatary_cli::commands::fixture::{AGENT_SEED, BOX_SEED};
    let mut command = crate::binary::fixture();
    command
        .env("XDG_STATE_HOME", root.join("state"))
        .env("SUZATARY_FIXTURE_NO_MAIL", "1")
        .env(suzatary_signatures::signatures::BOX_KEY, BOX_SEED)
        .env(suzatary_signatures::signatures::AGENT_KEY, AGENT_SEED);
    command
}

/// The fixture deployment at `root/box`, built with `flags`; its instance file.
fn built(root: &Path, flags: &[&str]) -> std::path::PathBuf {
    let made = fixture(root)
        .args(["fixture-chain", "--root"])
        .arg(root.join("box"))
        .args(["--port", "0", "--repo"])
        .arg(root)
        .args(flags)
        .output()
        .expect("the fixture runs");
    assert!(
        made.status.success(),
        "fixture-chain: {}",
        String::from_utf8_lossy(&made.stderr)
    );
    root.join("box/instance.toml")
}

/// A copy of `instance`'s data tree, named `name`.
fn copied(root: &Path, instance: &Path, name: &str) -> std::path::PathBuf {
    let made = fixture(root)
        .args(["fixture-live", "--from"])
        .arg(instance)
        .arg("--root")
        .arg(root.join(name))
        .args(["--port", "0", "--repo"])
        .arg(root)
        .output()
        .expect("fixture-live runs");
    assert!(
        made.status.success(),
        "fixture-live: {}",
        String::from_utf8_lossy(&made.stderr)
    );
    root.join(name)
}

#[test]
fn a_copy_of_a_deployment_with_a_certificate_names_none_and_serves_its_viewer() {
    let scratch = suzatary_testkit::scratch("fixture-live");
    let root = scratch.path();
    std::fs::create_dir_all(root.join("state")).expect("a directory");
    let instance = built(root, &[]);
    // The deployment's certificate, in its data tree, where `serve` finds one.
    std::fs::create_dir_all(root.join("box/tls")).expect("a directory");
    for pem in ["cert.pem", "key.pem"] {
        std::fs::write(root.join("box/tls").join(pem), "a pem\n").expect("writes");
    }
    copied(root, &instance, "copy");
    assert!(
        !root.join("copy/tls").exists(),
        "the certificate is not copied"
    );
    let text =
        std::fs::read_to_string(root.join("copy/instance.toml")).expect("the copy's instance");
    let doc: toml_edit::DocumentMut = text.parse().expect("an instance file");
    let named = doc["web"]["serving"]["tls_dir"]
        .as_str()
        .expect("a certificate directory");
    assert!(
        !Path::new(named).exists(),
        "the copy's certificate directory holds nothing: {named}"
    );

    let mut server = fixture(root)
        .arg("serve")
        .arg("--instance")
        .arg(root.join("copy/instance.toml"))
        .args([
            "--whois-fixture",
            suzatary_cli::commands::fixture_live::LIVE_LOGIN,
        ])
        .env("XDG_STATE_HOME", root.join("copy-state"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the server starts");
    let said = server.stdout.take().expect("piped");
    let listened = std::io::BufReader::new(said)
        .lines()
        .map_while(Result::ok)
        .any(|line| line.contains("serve: http"));
    let _ = server.kill();
    let ended = server.wait_with_output().expect("the server ends");
    assert!(
        listened,
        "the copy's server listened as a loopback viewer: {}",
        String::from_utf8_lossy(&ended.stderr)
    );
}

/// A fixture deployment that owes setup cards, its stores named by their place under the data
/// root as a deployment's instance file names them (`fixture-chain` writes absolute paths), so a
/// copy holds them.
fn owing_deployment(root: &Path) -> std::path::PathBuf {
    let instance = built(root, &["--settings", "--connected", "calendar"]);
    let text = std::fs::read_to_string(&instance).expect("the instance");
    let held = format!("\"{}/", root.join("box").display());
    std::fs::write(&instance, text.replace(&held, "\"")).expect("the instance is written");
    lapsed_calendar_card(&instance);
    instance
}

/// A waiting calendar card whose event ended long ago, as a deployment holds one: the patch sweep
/// closes it once a server runs.
fn lapsed_calendar_card(instance: &Path) {
    use chrono::NaiveDate;
    use suzatary_base::capability::Datetime;
    use suzatary_base::conversation_id::ConversationId;
    use suzatary_base::reference::ProposalRef;
    use suzatary_google::calendar::{NewEvent, Provider, When};
    use suzatary_inbox::secretary::acts::Act;
    use suzatary_inbox::secretary::inbox::{self, Asked, Price};
    use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
    use suzatary_inbox::secretary::proposer::Proposer;

    let day = |d| NaiveDate::from_ymd_opt(2026, 1, d).expect("a day");
    let when = When::timed(
        day(5).and_hms_opt(9, 0, 0).expect("a time"),
        day(5).and_hms_opt(10, 0, 0).expect("a time"),
    )
    .expect("an interval");
    let event = NewEvent::new("Dentist", when, "").expect("an event");
    let home = instance.parent().expect("a data root");
    let read = suzatary_cli::instance::Instance::read(
        instance,
        &suzatary_cli::paths::Env::under(home, home),
    )
    .expect("the instance reads");
    inbox::ask(
        &read.inbox_store(),
        Asked {
            proposer: Proposer::Secretary,
            proposal: Proposal::Act(Act::CalendarEvent(CalendarInsert {
                account: suzatary_mail::mail::address::EmailAddress::new("ada@example.test")
                    .expect("an address"),
                provider: Provider::Google,
                event,
            })),
            reasons: Reasons::new(
                "the owner asked",
                vec!["briefing:2026-01-04".parse().expect("a reference")],
            )
            .expect("reasons"),
            asked: ProposalRef {
                conversation: ConversationId::new("default").expect("a slug"),
                index: 0,
            },
            price: Price::unpriced(),
        },
        &suzatary_lines::secretary::transcript::writer(),
        Datetime::new(2026, 1, 4, 9, 0, 0, 0).expect("an instant"),
    )
    .expect("filed");
}

/// A server over `copy` with no key and every secret missing, so it owes setup cards.
fn serving(root: &Path, copy: &Path, extra: &[&str]) -> std::process::Child {
    let secrets = root.join("no-secrets.env");
    std::fs::write(&secrets, "").expect("an empty store");
    let mut command = fixture(root);
    command
        .env_remove(suzatary_signatures::signatures::BOX_KEY)
        .env_remove(suzatary_signatures::signatures::AGENT_KEY)
        .env("XDG_STATE_HOME", copy.join("state"))
        .env(
            "SECRETSPEC_PROVIDER",
            format!("dotenv://{}", secrets.display()),
        )
        .arg("serve")
        .arg("--instance")
        .arg(copy.join("instance.toml"))
        .args([
            "--whois-fixture",
            suzatary_cli::commands::fixture_live::LIVE_LOGIN,
        ])
        .args(extra)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the server starts")
}

/// How many objects the copy's inbox holds: one for each card and each answer to one.
fn held(copy: &Path) -> usize {
    std::fs::read_dir(copy.join("inbox/objects")).map_or(0, std::iter::Iterator::count)
}

/// The page check over a copy that owes setup cards and holds a lapsed calendar card read a card its own server filed while the
/// page drew (`web/e2e/pages.test.ts`, over `SUZATARY_E2E_LIVE`): a copy has no secret the
/// deployment has, so its server owes cards the deployment does not.
#[test]
fn a_silent_server_over_a_copy_that_owes_setup_cards_files_none() {
    let scratch = suzatary_testkit::scratch("fixture-live-silent");
    let root = scratch.path();
    std::fs::create_dir_all(root.join("state")).expect("a directory");
    let instance = owing_deployment(root);
    let (filing, silent) = (
        copied(root, &instance, "filing"),
        copied(root, &instance, "silent"),
    );
    let before = held(&filing);
    assert_eq!(before, held(&silent), "the copies start alike");
    let mut servers = [
        serving(root, &filing, &[]),
        serving(root, &silent, &["--no-noticing"]),
    ];
    let deadline = std::time::Instant::now() + std::time::Duration::from_mins(2);
    while held(&filing) == before && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let (filed, kept) = (held(&filing), held(&silent));
    for server in &mut servers {
        let _ = server.kill();
        let _ = server.wait();
    }
    assert!(filed > before, "the control copy's server filed no card");
    assert_eq!(kept, before, "the silent copy's server filed a card");
}

#[test]
fn a_copy_that_names_a_store_outside_itself_is_refused_before_it_is_written() {
    let scratch = suzatary_testkit::scratch("fixture-copy");
    let root = scratch.path();
    std::fs::create_dir_all(root.join("state")).expect("a directory");
    let instance = built(root, &[]);
    let text = std::fs::read_to_string(&instance).expect("the instance");
    let mut doc: toml_edit::DocumentMut = text.parse().expect("an instance file");
    doc["secretary"]["inbox"] = toml_edit::value(root.join("served-inbox").display().to_string());
    std::fs::write(&instance, doc.to_string()).expect("the instance is written");

    let ran = fixture(root)
        .args(["fixture-copy", "--copy-of"])
        .arg(root.join("box"))
        .args(["--port", "0", "--repo"])
        .arg(root)
        .output()
        .expect("fixture-copy runs");

    let said = String::from_utf8_lossy(&ran.stderr);
    assert!(
        !ran.status.success() && said.contains("outside the copy"),
        "{said}"
    );
    assert!(!root.join("served-inbox").exists(), "nothing was written");
}
