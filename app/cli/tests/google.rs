//! "Sign in with Google" through the real routes, against a fake Google
//! (`common::fake_google`).

use crate::common;
use common::fake_google::{self, FakeGoogle};
use common::scene::{Live, Want, World, check, has, is, lacks, text};

use std::sync::Arc;

use common::{CheckRecorder, EditsRecorder, SecretRecorder, SettingsFixture};
use serde_json::{Value, json};
use suzatary_base::conversation_id::SETUP;
use suzatary_connect::settings::Configuration as _;
use suzatary_google::calendar::effect::Calendar as _;
use suzatary_google::google::{CALLBACK, CONSENT, RedirectUri};
use suzatary_grant::{Callback, Client, Code, Exchanged, State, Verifier};
use suzatary_io_mail::google::{Google, Grant, Grants};
use suzatary_mail::mail::account::{MailAccount, Sync};
use suzatary_mail::mail::address::EmailAddress;

const ADA: &str = "ada@example.test";

const REDIRECT: &str = "https://example.test/api/oauth/google/callback";

/// Where a second writer's browser connects from: another loopback address, which the fake
/// daemon names as another login.
const SECOND: std::net::IpAddr = std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 2));

const GRANT: &str = "GOOGLE_GRANT_ADA_AT_EXAMPLE_TEST";

const PORTAL: &str = "Mozilla/5.0 (Linux; wv) SuzataryPortal";

fn ada() -> EmailAddress {
    EmailAddress::new(ADA).expect("an address")
}

fn account(sync: Sync) -> MailAccount {
    MailAccount {
        email: suzatary_mail::mail::account_email::AccountEmail::new(ADA)
            .expect("a lower-case address"),
        subdir: "ada-at-example-test".to_owned(),
        sync,
    }
}

struct Serving {
    live: Live,
    fake: FakeGoogle,
    secrets: Arc<SecretRecorder>,
    edits: Arc<EditsRecorder>,
    checks: Arc<CheckRecorder>,
}

impl std::ops::Deref for Serving {
    type Target = Live;
    fn deref(&self) -> &Live {
        &self.live
    }
}

fn serving(tag: &str) -> Serving {
    serving_as(tag, Sync::Google, |world| world)
}

fn scripted(tag: &str, sync: Sync, model: common::FakeModel) -> Serving {
    serving_as(tag, sync, |world| world.model(model))
}

fn serving_as(tag: &str, sync: Sync, vary: impl FnOnce(World) -> World) -> Serving {
    let fake = FakeGoogle::start(0, ADA);
    let secrets = Arc::new(SecretRecorder::new());
    let declared = suzatary_connect::connect::Declared {
        accounts: vec![account(sync)],
        ..suzatary_connect::connect::Declared::default()
    };
    let settables = suzatary_connect::settings::Settables::derive(
        suzatary_io_model::model::TOKEN,
        [],
        None,
        &[],
    )
    .join(suzatary_connect::settings::Settables::google(
        &declared.accounts,
    ));
    let empty = SettingsFixture::empty();
    let accounts = suzatary_mail::mail::account::Roster::new(declared.accounts.clone())
        .expect("one account is a roster");
    let edits = Arc::new(EditsRecorder::declaring(declared));
    let checks = Arc::new(CheckRecorder::default());
    let settings = SettingsFixture {
        live: suzatary_server::serve::Live {
            settables,
            accounts,
            ..empty.live.clone()
        },
        secrets: Arc::clone(&secrets) as _,
        edits: Arc::clone(&edits) as _,
        ..empty
    };
    let (endpoints, kept, counted) = (
        suzatary_google::google::Endpoints::at(&fake.base),
        Arc::clone(&secrets),
        Arc::clone(&checks),
    );
    let world = World::ada(tag)
        .writer("bea", SECOND)
        .faked(|fakes| {
            fakes.secrets(Arc::clone(&secrets) as _).mailbox(
                common::FakeMailbox::new()
                    .with_accounts(vec![ADA.to_owned()])
                    .with_message(MARKED_MAIL, marked_mail()),
            )
        })
        .served_over({
            move |fakes, server| {
                server
                    .settings(settings)
                    .google(endpoints, kept as _)
                    .checks(counted)
                    .real_acts_over_instance(
                        common::again(&fakes.conversations),
                        common::ScriptedOauth::new(Vec::new()),
                    )
            }
        });
    Serving {
        live: vary(world).start(),
        fake,
        secrets,
        edits,
        checks,
    }
}

/// Words that stand only in the store's mail and in a card's recorded response, so an answer
/// that holds them read outside the round.
const MARKER: &str = "zebra-quartz-marker";

const MARKED_MAIL: &str = "a1b2c3d4e5f6a1b2";

fn marked_mail() -> suzatary_mail::mail::MailMessage {
    suzatary_mail::mail::MailMessage {
        row: suzatary_mail::mail::MailRow {
            hash: MARKED_MAIL.to_owned(),
            id: "marked@example.test".to_owned(),
            sender: "someone@example.test".to_owned(),
            subject: format!("About {MARKER}"),
            date: None,
            container: "inbox".to_owned(),
            account: ADA.to_owned(),
            disposition: suzatary_mail::mail::Disposed::Undecided,
            held: suzatary_held::held_value::Kinds::empty(),
        },
        thread: "000000000000c3fb".to_owned(),
        headers: Vec::new(),
        body: format!("Connect {MARKER}@example.test, please."),
        truncated: false,
        links: Vec::new(),
    }
}

fn card(conversation: &Value, kind: &str, state: &str) -> Option<usize> {
    conversation["proposals"]
        .as_array()?
        .iter()
        .find(|row| row["act"]["kind"] == kind && row["state"] == state)
        .and_then(|row| row["index"].as_u64())
        .and_then(|index| usize::try_from(index).ok())
}

fn state_of(link: &str) -> &str {
    link.split(['?', '&'])
        .find_map(|pair| pair.strip_prefix("state="))
        .expect("a state")
}

fn unfollowing() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .max_idle_connections(0)
        .build()
        .new_agent()
}

fn redirected(url: &str) -> (u16, String) {
    redirected_as(url, "a browser")
}

fn redirected_as(url: &str, agent: &str) -> (u16, String) {
    let answered = unfollowing()
        .get(url)
        .header("user-agent", agent)
        .call()
        .expect("the request completes");
    let location = answered
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    (answered.status().as_u16(), location)
}

fn second_writer_gets(base: &str, path: &str) -> (u16, String) {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let host = base.strip_prefix("http://").expect("an http base");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    let answer = runtime.block_on(async {
        let socket = tokio::net::TcpSocket::new_v4().expect("a socket");
        socket
            .bind(std::net::SocketAddr::new(SECOND, 0))
            .expect("binds the second loopback address");
        let mut stream = socket
            .connect(host.parse().expect("a socket address"))
            .await
            .expect("connects");
        stream
            .write_all(
                format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .await
            .expect("sent");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.expect("an answer");
        answer
    });
    let status = answer
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .expect("a status line");
    let location = answer
        .lines()
        .find_map(|line| line.strip_prefix("location: "))
        .unwrap_or_default()
        .to_owned();
    (status, location)
}

impl Serving {
    /// The grants the secret store was handed, in order.
    fn grants(&self) -> Vec<String> {
        (self.secrets.calls().into_iter())
            .filter_map(|(name, value)| (name == GRANT).then_some(value))
            .collect()
    }

    fn declared(&self) -> Vec<MailAccount> {
        self.edits.declared().expect("the recorder reads").accounts
    }

    fn card(&self, kind: &str, state: &str) -> Option<usize> {
        card(
            &common::reading(&self.base, SETUP.as_str(), &[]),
            kind,
            state,
        )
    }

    /// The card of `kind` in `state`, waited for: the box files what a tap owes after the tap's
    /// response, so a card a scene expects stands a moment after the tap that owes it.
    fn filed(&self, kind: &str, state: &str) -> Option<usize> {
        let waited = std::time::Instant::now();
        loop {
            let seen = self.card(kind, state);
            if seen.is_some() || waited.elapsed() > std::time::Duration::from_secs(5) {
                return seen;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// The outcome of the setup card of `kind` in `state`, against `wants`.
    fn outcome<const N: usize>(&self, kind: &str, state: &str, wants: [Want; N]) {
        let read = self.read("the setup conversation", SETUP.as_str(), &[]);
        let row =
            card(&read, kind, state).unwrap_or_else(|| panic!("a {kind} card {state}: {read}"));
        text(
            kind,
            read["proposals"][row]["outcome"]
                .as_str()
                .unwrap_or_default(),
            wants,
        );
    }

    /// The consent's path, from tapping the sign-in card `index`.
    fn started_path(&self, index: usize) -> String {
        let started = self.tapped(SETUP.as_str(), index, &json!({}), "started");
        started["proposals"][index]["card"]["link"]["href"]
            .as_str()
            .expect("the card draws the consent as its button")
            .to_owned()
    }

    /// The client kept, then the sign-in tapped: the consent's path.
    fn opened_path(&self) -> String {
        let client = self
            .filed("google_client", "standing")
            .expect("the box files the client's card while no client is kept");
        let file = json!({ "value": fake_google::client_file(REDIRECT) });
        self.tapped(SETUP.as_str(), client, &file, "acted");
        let sign_in = self
            .filed("google_sign_in", "standing")
            .expect("with a client kept, the box files the account's sign-in");
        self.started_path(sign_in)
    }

    /// The consent opened by a client sending `agent`: Google's link and the card's id.
    fn consent_as(&self, agent: &str) -> (String, String) {
        let path = self.opened_path();
        assert!(path.starts_with(CONSENT), "{path}");
        let (status, link) = redirected_as(&format!("{}{path}", self.base), agent);
        assert_eq!(status, 303, "the box sends the browser on to Google");
        let card = path.strip_prefix(CONSENT).expect("the consent's path");
        (link, card.to_owned())
    }

    fn consent(&self) -> String {
        self.consent_as("a browser").0
    }

    /// A sign-in card that ended without a grant, tapped again: Google's link.
    fn reopened(&self) -> String {
        let sign_in = self
            .filed("google_sign_in", "failed")
            .expect("the sign-in card ended without a grant");
        let path = self.started_path(sign_in);
        let (status, link) = redirected(&format!("{}{path}", self.base));
        assert_eq!(status, 303, "the box sends the browser on to Google");
        link
    }

    /// Google's page, consented to: the callback on the box it sends the browser to.
    fn consented(&self, link: &str) -> String {
        let (status, location) = redirected(link);
        assert_eq!(status, 302, "the fake's consent page redirects");
        let callback = location
            .strip_prefix("https://example.test")
            .expect("Google sends the browser to the box's exact callback");
        format!("{}{callback}", self.base)
    }

    /// The consent at `link` declined, as Google's page sends the browser back.
    fn refused(&self, link: &str) -> (u16, String) {
        let state = state_of(link);
        redirected(&format!(
            "{}{CALLBACK}?state={state}&error=access_denied",
            self.base
        ))
    }

    /// What `GET /api/overview` says of [`ADA`]'s mail line now.
    fn mail_line(&self) -> String {
        (self.lines(Some("mail")).into_iter())
            .find(|line| line["key"] == format!("account:{ADA}"))
            .and_then(|line| line["detail"].as_str().map(str::to_owned))
            .unwrap_or_else(|| panic!("no line for {ADA}"))
    }

    fn grants_over_the_fake(&self) -> Grants {
        grants_over(&self.fake, &self.secrets)
    }
}

fn grants_over(fake: &FakeGoogle, secrets: &Arc<SecretRecorder>) -> Grants {
    Grants::new(
        Google::new(suzatary_google::google::Endpoints::at(&fake.base)),
        Arc::clone(secrets) as _,
    )
}

/// The client kept, as a tapped client card keeps it.
fn keep_client(secrets: &SecretRecorder) {
    write(
        secrets,
        suzatary_google::google::CLIENT_ID,
        fake_google::CLIENT_ID,
    );
    write(
        secrets,
        suzatary_google::google::CLIENT_SECRET,
        fake_google::CLIENT_SECRET,
    );
}

fn write(secrets: &SecretRecorder, name: &str, value: &str) {
    use suzatary_connect::settings::Writes as _;
    let settables = suzatary_connect::settings::Settables::google(&[account(Sync::Google)]);
    secrets
        .write_secret(
            &suzatary_connect::settings::Settable::mint(&settables, name).expect("declared"),
            &suzatary_base::capability::Secret::new(value),
        )
        .expect("written");
}

/// Google's consent for Ada under a client, drawn as the box draws it, and the codes it gives.
struct Flow {
    google: Google,
    client: Client,
    redirect: RedirectUri,
    verifier: Verifier,
    state: State,
    link: String,
}

impl Flow {
    fn over(fake: &FakeGoogle, client_for: impl FnOnce(&RedirectUri) -> Client) -> Self {
        let google = Google::new(suzatary_google::google::Endpoints::at(&fake.base));
        let redirect = RedirectUri::of_app("https://example.test").expect("a callback");
        let entropy = suzatary_io_local::texts::SystemEntropy;
        let verifier = Verifier::draw(&entropy).expect("a verifier");
        let state = State::draw(&entropy).expect("a state");
        let client = client_for(&redirect);
        let link = google
            .endpoints()
            .flow()
            .authorize(
                &client.id,
                redirect.as_str(),
                (&state, &verifier.challenge()),
                suzatary_google::google::Scope::ALL.map(suzatary_google::google::Scope::as_str),
                &ada(),
            )
            .expect("the flow's own parts");
        Self {
            google,
            client,
            redirect,
            verifier,
            state,
            link,
        }
    }

    /// A code Google gives for the consent, as its page redirects with one.
    fn code(&self) -> Code {
        let (_, location) = redirected(&self.link);
        let query = location.split_once('?').map_or("", |(_, query)| query);
        let field = |name: &str| {
            (query.split('&'))
                .find_map(|pair| pair.strip_prefix(&format!("{name}=")))
                .map(|value| value.replace("%2F", "/"))
        };
        let Ok(Callback::Code { code, .. }) =
            Callback::of_query(Some(self.state.as_str()), field("code").as_deref(), None)
        else {
            panic!("a code in {location}");
        };
        code
    }

    fn exchange(
        &self,
        code: &Code,
        verifier: &Verifier,
    ) -> Result<Exchanged, suzatary_mail::mail::oauth::OauthError> {
        self.google
            .exchange(&self.client, code, verifier, &self.redirect, &ada())
    }
}

/// The fake's client kept and its grant for Ada, by the fake's own exchange.
fn granted(fake: &FakeGoogle) -> (Google, Grant) {
    let secrets = SecretRecorder::new();
    keep_client(&secrets);
    let flow = Flow::over(fake, |_| {
        Grant::client(&secrets)
            .expect("the store answers")
            .expect("a client")
    });
    let exchanged = flow
        .exchange(&flow.code(), &flow.verifier)
        .expect("a grant");
    let grant = Grant {
        account: ada(),
        client: flow.client,
        refresh: exchanged.refresh,
        parts: suzatary_google::google::Scopes::all(),
    };
    (flow.google, grant)
}

/// The client is kept only when it lists the exact callback, the consent is bound to an S256
/// challenge, and a callback read twice is refused without asking Google.
#[test]
fn the_sign_in_keeps_the_grant_once_and_a_replayed_callback_is_refused() {
    let s = serving("google-sign-in");
    let link = s.consent();
    assert!(link.starts_with(&s.fake.base), "{link}");
    text(
        "Google's link",
        &link,
        [
            has("code_challenge_method=S256"),
            has("redirect_uri=https%3A%2F%2Fexample.test%2Fapi%2Foauth%2Fgoogle%2Fcallback"),
            has("access_type=offline"),
            has("login_hint=ada%40example.test"),
            has("include_granted_scopes=true"),
            lacks("code_verifier"),
        ],
    );
    assert_eq!(
        s.secrets.calls()[..2],
        [
            (
                suzatary_google::google::CLIENT_ID.to_owned(),
                fake_google::CLIENT_ID.to_owned()
            ),
            (
                suzatary_google::google::CLIENT_SECRET.to_owned(),
                fake_google::CLIENT_SECRET.to_owned()
            ),
        ],
        "the client's id and secret, and nothing else of the file"
    );

    let callback = s.consented(&link);
    assert_eq!(
        redirected(&callback),
        (303, "/#/inbox".to_owned()),
        "the callback sends the browser to the Inbox"
    );
    assert_eq!(
        s.grants(),
        ["mail,calendar 1//fake-refresh-1"],
        "the grant, with the parts Google granted"
    );
    s.outcome(
        "google_sign_in",
        "acted",
        [has(
            "its mail (read and send) and its calendars (view and edit)",
        )],
    );

    assert_eq!(redirected(&callback).0, 400, "a callback is read once");
    assert_eq!(s.fake.exchanges(), 1, "the replay asked Google nothing");
    assert_eq!(s.grants().len(), 1);

    // The sync hands lieer a token minted from the grant, never the grant or the client.
    let maildir = common::scratch("google-lieer");
    s.grants_over_the_fake()
        .ready(&ada(), &maildir)
        .expect("lieer is handed a token");
    let handed = std::fs::read_to_string(maildir.join(suzatary_io_mail::google::LIEER_CREDENTIALS))
        .expect("lieer's file");
    text(
        "lieer's file",
        &handed,
        [
            has(fake_google::ACCESS),
            lacks("fake-refresh"),
            lacks(fake_google::CLIENT_SECRET),
        ],
    );
}

/// A consent opened from the app ends on the link only the app handles, naming the card and how
/// it ended and nothing else; a browser's ends on the web, whatever its callback sends.
#[test]
fn an_app_consent_ends_on_the_apps_link_and_a_browser_one_on_the_web() {
    let declining = serving("google-app-return");
    let (link, card) = declining.consent_as(PORTAL);
    assert_eq!(
        declining.refused(&link),
        (303, format!("suzatary://google/{card}/refused"))
    );

    let done = serving("google-app-done");
    let (link, card) = done.consent_as(PORTAL);
    let (status, location) = redirected(&done.consented(&link));
    assert_eq!(status, 303);
    assert_eq!(location, format!("suzatary://google/{card}/done"));
    text(
        "the app's link",
        &location,
        ["code", "state", "fake", "example.test", ADA].map(lacks),
    );

    let browser = serving("google-app-browser");
    let (link, _) = browser.consent_as("a browser");
    let (_, location) = redirected_as(&browser.consented(&link), "SuzataryPortal");
    assert_eq!(
        location, "/#/inbox",
        "the callback's own agent decides nothing"
    );
}

/// The app's marker opens nothing: a consent that is not open is still refused, and a callback
/// with no open consent is still a 400, not a redirect to the app.
#[test]
fn the_apps_marker_without_an_open_consent_changes_nothing() {
    let s = serving("google-app-forged");
    let missing = format!("{}{CONSENT}p0000000000000000000000000000000", s.base);
    assert_eq!(redirected_as(&missing, "SuzataryPortal").0, 404);
    let forged = format!(
        "{}/api/oauth/google/callback?state=dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk&code=4%2Ffake-code-1",
        s.base
    );
    assert_eq!(
        redirected_as(&forged, "SuzataryPortal"),
        (400, String::new())
    );
    assert_eq!(s.fake.exchanges(), 0);
}

#[test]
fn a_second_writer_can_neither_open_nor_finish_anothers_consent() {
    let s = serving("google-second-writer");
    let path = s.opened_path();
    assert_eq!(
        second_writer_gets(&s.base, &path),
        (403, String::new()),
        "the button is the tapper's alone"
    );

    let (_, link) = redirected(&format!("{}{path}", s.base));
    let callback = s.consented(&link);
    let callback_path = callback
        .strip_prefix(s.base.as_str())
        .expect("the box's callback");
    assert_eq!(
        second_writer_gets(&s.base, callback_path).0,
        403,
        "the callback is the tapper's alone"
    );
    assert_eq!(s.fake.exchanges(), 0, "no code was exchanged");
    assert!(s.grants().is_empty(), "nothing was kept");
    s.outcome(
        "google_sign_in",
        "failed",
        [has("someone other than who tapped")],
    );
    assert_eq!(
        redirected(&callback).0,
        400,
        "the consent is closed, for its owner too"
    );
    assert_eq!(s.fake.exchanges(), 0);
}

/// The grant is kept with the mail, and the calendars' own consent asks Google for nothing else
/// and adds them to the grant the account holds.
#[test]
fn a_part_left_unticked_is_asked_for_alone() {
    let s = serving("google-incremental");
    s.fake.unticking(&[
        "https://www.googleapis.com/auth/calendar.readonly",
        "https://www.googleapis.com/auth/calendar.events.owned",
    ]);
    let link = s.consent();
    assert!(link.contains("gmail.readonly"), "{link}");
    assert_eq!(redirected(&s.consented(&link)).0, 303);
    assert_eq!(s.grants(), ["mail 1//fake-refresh-1"]);

    let again = s
        .filed("google_sign_in", "standing")
        .expect("a card for the calendars");
    s.outcome("google_sign_in", "acted", [has("not its calendars")]);
    s.read(
        "the card asks for the calendars",
        SETUP.as_str(),
        &[(
            &format!("/proposals/{again}/act/parts"),
            is(json!(["its calendars (view and edit)"])),
        )],
    );

    s.fake.unticking(&[]);
    let path = s.started_path(again);
    let (_, link) = redirected(&format!("{}{path}", s.base));
    text(
        "the calendars' consent",
        &link,
        [has("calendar.readonly"), lacks("gmail")],
    );
    assert_eq!(redirected(&s.consented(&link)).0, 303);
    assert_eq!(
        s.grants().get(1).map(String::as_str),
        Some("mail,calendar 1//fake-refresh-2"),
        "Google added the calendars to the grant the account holds"
    );
    common::poll_conversation(&s.base, SETUP.as_str(), |read| {
        card(read, "google_sign_in", "standing").is_none()
    });
}

#[test]
fn a_callback_with_a_state_the_box_never_drew_exchanges_nothing() {
    let s = serving("google-wrong-state");
    let link = s.consent();
    let callback = s.consented(&link);
    let forged = callback.replace(
        &callback[callback.find("state=").expect("a state") + 6..][..43],
        "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
    );
    assert_ne!(forged, callback);
    assert_eq!(redirected(&forged).0, 400);
    let stateless = format!("{}/api/oauth/google/callback?code=4%2Ffake-code-1", s.base);
    assert_eq!(redirected(&stateless).0, 400, "no state, no callback");
    assert_eq!(
        s.fake.exchanges(),
        0,
        "nothing reached Google's token endpoint"
    );
    assert!(s.grants().is_empty());

    assert_eq!(
        redirected(&callback).0,
        303,
        "the consent's own callback still finishes it"
    );
}

#[test]
fn a_client_without_the_exact_callback_is_kept_nowhere() {
    let s = serving("google-wrong-client");
    let client = s.filed("google_client", "standing").expect("the card");
    let wrong = json!({ "value": fake_google::client_file("https://example.test/") });
    let at = format!("/proposals/{client}");
    s.tap(SETUP.as_str(), client, &wrong).expect(
        200,
        &[
            (&format!("{at}/state"), is("failed")),
            (&format!("{at}/outcome"), has(REDIRECT)),
            (&format!("{at}/outcome"), lacks(fake_google::CLIENT_SECRET)),
        ],
    );
    assert!(s.secrets.calls().is_empty());
    assert_eq!(s.card("google_sign_in", "standing"), None);
}

#[test]
fn a_declined_consent_ends_the_card_and_keeps_nothing() {
    let s = serving("google-declined");
    let link = s.consent();
    assert_eq!(s.refused(&link).0, 303);
    s.outcome("google_sign_in", "failed", [has("access_denied")]);
    assert_eq!(s.fake.exchanges(), 0);
}

#[test]
fn a_code_google_already_redeemed_keeps_nothing() {
    let fake = FakeGoogle::start(0, ADA);
    let flow = Flow::over(&fake, |redirect| {
        suzatary_google::google::client_of_download(
            &suzatary_base::capability::Secret::new(fake_google::client_file(REDIRECT)),
            redirect,
        )
        .expect("the fake's client")
    });
    let code = flow.code();
    assert!(flow.exchange(&code, &flow.verifier).is_ok());
    let again = flow
        .exchange(&code, &flow.verifier)
        .expect_err("a code is redeemed once");
    assert!(again.to_string().contains("invalid_grant"), "{again}");

    let other = Verifier::draw(&suzatary_io_local::texts::SystemEntropy).expect("a verifier");
    assert!(flow.exchange(&flow.code(), &other).is_err());
}

/// A revoked grant, or one a client in Testing ended after 7 days, reads as the sign-in its fix
/// card asks for; a missing client as the client's.
#[test]
fn a_revoked_grant_needs_the_sign_in_and_a_missing_client_the_client() {
    let fake = FakeGoogle::start(0, ADA);
    let secrets = Arc::new(SecretRecorder::new());
    let grants = grants_over(&fake, &secrets);
    let refused = grants.live(&ada()).expect_err("no client is kept");
    assert_eq!(
        refused.class(),
        suzatary_mail::mail::fault::Fault::Unresolved
    );

    keep_client(&secrets);
    let unsigned = grants.live(&ada()).expect_err("never signed in");
    assert_eq!(
        unsigned.class(),
        suzatary_mail::mail::fault::Fault::NeedsLogin
    );

    write(&secrets, GRANT, "mail,calendar 1//not-one-google-issued");
    let lapsed = grants.live(&ada()).expect_err("Google refuses it");
    assert_eq!(
        lapsed.class(),
        suzatary_mail::mail::fault::Fault::NeedsLogin
    );
    assert!(lapsed.to_string().contains("7 days"), "{lapsed}");
}

#[test]
fn the_calendars_are_read_bounded_and_learned_once() {
    let fake = FakeGoogle::start(0, ADA);
    fake.answering_events(400);
    let (google, grant) = granted(&fake);

    let now = chrono::NaiveDate::from_ymd_opt(2026, 10, 17)
        .and_then(|day| day.and_hms_opt(9, 0, 0))
        .expect("an instant");
    let read = google.occurrences(&grant, now).expect("occurrences");
    assert_eq!(
        read.len(),
        2 * suzatary_google::calendar::EVENTS,
        "two calendars, each read to its bound"
    );
    let root = common::scratch("google-calendar");
    let at = prodrome_data::literal::Datetime::new(2026, 10, 17, 9, 0, 0, 0).expect("an instant");
    let learn = || {
        suzatary_io_mail::calendar::learn(
            &root,
            suzatary_google::calendar::Provider::Google,
            &read,
            at,
        )
        .expect("learned")
    };
    assert_eq!(learn().written, read.len());
    let again = learn();
    assert_eq!(
        (again.written, again.known),
        (0, read.len()),
        "learned once"
    );
    let days = suzatary_io_chains::calendar::Clocked::new([root], suzatary_base::zone::Zone::UTC)
        .days(
            chrono::NaiveDate::from_ymd_opt(2026, 10, 19).expect("a day"),
            1,
        )
        .expect("the calendar reads");
    assert_eq!(days[0].entries.len(), read.len());
}

fn event_args(over: &Value) -> Value {
    let mut args = json!({
        "act": "calendar_event", "account": ADA, "provider": "google", "title": "Dentist",
        "start": "2026-10-20T14:00:00Z", "end": "2026-10-20T14:45:00Z",
        "why": "the owner asked for the appointment in his calendar",
        "sources": "briefing:2026-10-17",
    });
    args.as_object_mut()
        .expect("an object")
        .extend(over.as_object().expect("an object").clone());
    args
}

fn propose_act(args: &Value) -> Value {
    json!({ "verb": "propose_act", "args": args })
}

/// A model that proposes the dentist's event, with `over` replacing any field, and then says
/// each of `then`.
fn event_model(over: &Value, then: &[&str]) -> common::FakeModel {
    let proposing =
        json!({ "say": "Here is the event.", "calls": [propose_act(&event_args(over))] });
    common::FakeModel::saying_owned(
        std::iter::once(proposing.to_string())
            .chain(then.iter().map(|say| json!({ "say": say }).to_string())),
    )
}

/// A line said before the round's closing reply joins that round (`Round::run` joins before every
/// ask), so the wait is for `idle`, not for the card.
pub(crate) fn event_proposed(base: &str) -> String {
    let id = common::opened(base, "The dentist");
    let proposed = common::said(base, &id, "put the dentist in my calendar");
    check(
        "the event is proposed",
        &proposed,
        &[("/proposals/0/act/kind", is("calendar_event"))],
    );
    id
}

fn set_up_google() -> Value {
    json!({"kind": "fix", "label": "Set up Google",
        "then": {"kind": "place", "href": "#/settings"}})
}

#[test]
fn an_event_is_written_only_by_its_tapped_card() {
    let model = event_model(
        &json!({ "place": "Main St 4" }),
        &["Proposed. Tap it to add it.", "Understood."],
    );
    let s = scripted("google-event", Sync::Google, model);
    let id = event_proposed(&s.base);
    // Tapped before the box keeps a Google client, the card writes nothing and offers the
    // Google setup, and tapping it again is still allowed.
    s.tap(&id, 0, &json!({})).expect(
        200,
        &[
            ("/proposals/0/state", is("failed")),
            (
                "/proposals/0/outcome",
                is("Nothing was done: the box keeps no Google client, through which every Google account \
                    signs in. Tap Set up Google: its card asks for the client once. Then tap Try again."),
            ),
            ("/proposals/0/card/link", is(set_up_google())),
            ("/proposals/0/card/answers/0/label", is("Try again")),
        ],
    );
    let link = s.consent();
    assert_eq!(redirected(&s.consented(&link)).0, 303);
    assert!(s.fake.inserted().is_empty(), "proposing writes nothing");

    let after = s.tapped(&id, 0, &json!({}), "acted");
    let inserted = s.fake.inserted();
    let named = inserted[0]["id"].as_str().unwrap_or_default().to_owned();
    assert_eq!(
        inserted,
        vec![json!({
            "id": named,
            "summary": "Dentist",
            "location": "Main St 4",
            "start": {"dateTime": "2026-10-20T14:00:00Z"},
            "end": {"dateTime": "2026-10-20T14:45:00Z"},
        })]
    );
    check(
        "the outcome names the event the insert carried",
        &after,
        &[("/proposals/0/outcome", has(&format!("as event {named}")))],
    );
}

/// An event with attendees shows them on its card, and only the tap writes it: with a Meet link
/// requested, the invitations sent, and each attendee once.
#[test]
fn an_event_with_attendees_is_tapped_into_an_invitation_with_a_meet_link() {
    let model = event_model(
        &json!({
            "attendees": ["bea@example.test", "cy@example.test", "bea@example.test"],
            "why": "the owner asked to invite Bea and Cy",
        }),
        &["Proposed. Tap it to send the invitations."],
    );
    let s = scripted("google-invite", Sync::Google, model);
    let id = event_proposed(&s.base);
    s.read(
        "the card names each attendee once",
        &id,
        &[(
            "",
            has("inviting bea@example.test, cy@example.test with a Google Meet link"),
        )],
    );
    let link = s.consent();
    assert_eq!(redirected(&s.consented(&link)).0, 303);
    assert!(s.fake.inserted().is_empty(), "nothing before the tap");
    s.tapped(&id, 0, &json!({}), "acted");
    let inserted = s.fake.inserted();
    let meet = &inserted[0]["conferenceData"]["createRequest"];
    assert_eq!(
        (
            inserted[0]["attendees"].clone(),
            &meet["conferenceSolutionKey"]["type"]
        ),
        (
            json!([{"email": "bea@example.test"}, {"email": "cy@example.test"}]),
            &json!("hangoutsMeet")
        ),
    );
    assert_eq!(meet["requestId"], inserted[0]["id"]);
    let query = &s.fake.insert_queries()[0];
    assert_eq!(query["conferenceDataVersion"], "1");
    assert_eq!(query["sendUpdates"], "all");
}

/// The fix is performed by the same tap, and the account's mail stays where it was read, the
/// grant holding the calendars alone. A forged callback writes nothing.
/// The event's id is the box's, from its proposal: an insert of an id the calendar holds writes
/// nothing and answers that the event is there.
#[test]
fn an_insert_of_an_id_the_calendar_holds_answers_that_it_is_there() {
    let fake = FakeGoogle::start(0, ADA);
    let (google, grant) = granted(&fake);
    let start = chrono::NaiveDate::from_ymd_opt(2026, 10, 20)
        .and_then(|day| day.and_hms_opt(14, 0, 0))
        .expect("an instant");
    let event = suzatary_google::calendar::NewEvent::new(
        "Dentist",
        suzatary_google::calendar::When::timed(start, start + chrono::Duration::minutes(45))
            .expect("a span"),
        "",
    )
    .expect("an event");
    let effect_of = |id: &str| {
        suzatary_inbox::secretary::inbox::ProposalId::new(id)
            .expect("an id")
            .effect()
    };
    let effect = effect_of("p0123456789abcdef0123456789abcdef");
    let inserted = |effect| google.insert(&grant, &event, effect);
    assert_eq!(
        inserted(&effect),
        suzatary_io_mail::calendar::Inserted::Done
    );
    assert_eq!(
        inserted(&effect),
        suzatary_io_mail::calendar::Inserted::Held
    );
    let written = fake.inserted();
    assert_eq!(written.len(), 1, "the event, once");
    assert_eq!(
        written[0]["id"],
        effect.as_str(),
        "under the proposal's name"
    );
    let other = effect_of("p1123456789abcdef0123456789abcdef");
    assert_eq!(inserted(&other), suzatary_io_mail::calendar::Inserted::Done);
    assert_eq!(fake.inserted().len(), 2, "another proposal, another event");
}

/// An account whose mail lieer reads and one whose mail Proton's Bridge reads are each fixed
/// from the card's button.
#[test]
fn a_card_that_lacks_a_grant_is_fixed_from_its_button() {
    fixed_from_its_button("google-fix", &Sync::Gmail);
    fixed_from_its_button(
        "google-fix-proton",
        &Sync::Proton(suzatary_mail::mail::account::Proton {
            channel: "proton-all".to_owned(),
            smtp_user: ADA.to_owned(),
            send_addresses: vec![ADA.to_owned()],
            inbox_folders: suzatary_mail::mail::folders::Folders::inbox(),
        }),
    );
}

fn fixed_from_its_button(tag: &str, sync: &Sync) {
    let model = event_model(&json!({}), &["Proposed. Tap it to add it."]);
    let s = scripted(tag, sync.clone(), model);
    let (id, setup) = (event_proposed(&s.base), SETUP.as_str());
    let tap_event =
        |body: &Value| s.tap(&id, 0, body).expect(200, &[]).body["proposals"][0].clone();
    let fix = json!({"fix": true});

    let lacked = tap_event(&json!({}));
    check(
        "the card lacks the client",
        &lacked,
        &[
            ("/state", is("failed")),
            ("/card/link", is(set_up_google())),
        ],
    );
    tap_event(&fix);
    let client = s
        .filed("google_client", "standing")
        .expect("the fix files the client's card");
    let file = json!({ "value": fake_google::client_file(REDIRECT) });
    s.tapped(setup, client, &file, "acted");

    let lacked = tap_event(&json!({}));
    check(
        "the card leads to the account's consent",
        &lacked,
        &[
            ("/card/link/then/kind", is("leave")),
            ("/card/link/label", is(format!("Connect {ADA}"))),
        ],
    );
    let href = lacked["card"]["link"]["then"]["href"]
        .as_str()
        .expect("the fix's page");
    assert!(href.starts_with(CONSENT), "{href}");
    tap_event(&fix);
    assert!(
        s.filed("google_sign_in", "started").is_some(),
        "the fix tapped the account's sign-in card"
    );
    let (status, link) = redirected(&format!("{}{href}", s.base));
    assert_eq!(status, 303, "the card's own path opens the consent");
    text(
        "the calendars' consent",
        &link,
        [
            has("login_hint=ada%40example.test"),
            has("include_granted_scopes=true"),
            has("calendar.events.owned"),
            lacks("gmail"),
        ],
    );

    let forged = format!(
        "{}{CALLBACK}?state={}&code=4%2Fforged",
        s.base,
        "A".repeat(43)
    );
    assert_eq!(redirected(&forged).0, 400, "a state the box never drew");
    assert!(s.fake.inserted().is_empty(), "and nothing written");

    let (status, back) = redirected(&s.consented(&link));
    assert_eq!(status, 303);
    assert_eq!(back, format!("/#/secretary/{id}"), "back on the card");
    assert_eq!(s.fake.inserted().len(), 1, "the event, once");
    s.read(
        "the card is acted",
        &id,
        &[("/proposals/0/state", is("acted"))],
    );
    assert_eq!(
        s.grants(),
        ["calendar 1//fake-refresh-1"],
        "the calendars' grant, without the mail"
    );
    assert_eq!(
        s.declared(),
        vec![account(sync.clone())],
        "a calendar fix leaves the account's sync as it was"
    );
    calendars_are_read(&s, sync);
}

/// An account of `sync` holding a calendar grant has its calendars read through it, its store
/// written and its health recorded, while its mail stays where it was read; an account holding
/// no grant is not read at all.
fn calendars_are_read(s: &Serving, sync: &Sync) {
    let grants = s.grants_over_the_fake();
    let unsigned = MailAccount {
        email: suzatary_mail::mail::account_email::AccountEmail::new("bo@example.test")
            .expect("a lower-case address"),
        subdir: "bo-at-example-test".to_owned(),
        sync: Sync::Gmail,
    };
    // The three fix-from-its-button scenes run as threads of one process, so a root named by the
    // process alone is one store that each removes while another appends to it.
    let scratch = suzatary_testkit::scratch("google");
    let root = scratch.path();
    let at = prodrome_data::literal::Datetime::new(2026, 10, 17, 9, 0, 0, 0).expect("an instant");
    // The unsigned account's store, written at an older schema, holds an address; it is not
    // fetched, and is emptied all the same.
    let address = format!("{}@{}", "mira", "example.invalid");
    let older = root.join(&unsigned.subdir);
    std::fs::create_dir_all(older.join("objects")).expect("a store");
    std::fs::write(older.join("schema"), "an older schema").expect("writes");
    std::fs::write(older.join("objects/kept.py"), &address).expect("writes");
    let (lines, healths, stored) = suzatary_cli::commands::calendars::read_calendars(
        &[account(sync.clone()), unsigned],
        &grants,
        |account| root.join(&account.subdir),
        at,
    );
    assert!(stored, "{lines:?}");
    assert_eq!(
        lines.len(),
        1,
        "only the account holding a calendar grant: {lines:?}"
    );
    assert!(
        lines[0].starts_with(&format!("google {ADA}: ")),
        "{lines:?}"
    );
    assert!(lines[0].contains("occurrences read"), "{lines:?}");
    let key = suzatary_health::health::SourceKey::GoogleCalendar(
        suzatary_mail::mail::account_email::AccountEmail::folded(&ada()),
    );
    assert!(healths.health(&key).is_some(), "its calendars' health");
    assert!(
        root.join("ada-at-example-test").exists(),
        "its store is written"
    );
    assert_eq!(
        suzatary_testkit::files_holding(root, &address),
        Vec::<std::path::PathBuf>::new(),
        "a store at another schema is emptied though its account is not fetched"
    );
    assert_eq!(
        s.declared(),
        vec![account(sync.clone())],
        "its mail stays where it was read"
    );
}

/// `propose_act` is clean (`taint`): no answer it gives, filed or refused, holds words from
/// outside the round.
#[test]
fn no_answer_of_propose_act_holds_words_from_outside_the_round() {
    let event = |over: Value| propose_act(&event_args(&over));
    let refusals = [
        event(json!({ "revises": 0 })),
        event(json!({ "serves": "todo:life/nosuchtodo" })),
        event(json!({})),
        propose_act(&json!({"act": "connect", "template": "no-such-template",
          "params": [], "why": "a mistake", "sources": ""})),
        propose_act(&json!({"act": "retract", "handle": "9+9",
          "why": "a mistake", "sources": "briefing:2026-10-17"})),
    ];
    let said = |say: &str, calls: &[Value]| json!({ "say": say, "calls": calls }).to_string();
    let model = common::FakeModel::saying_owned([
        said("Here is the event.", &[event(json!({}))]),
        r#"{"say": "Proposed."}"#.to_owned(),
        said("Trying.", &refusals),
        r#"{"say": "Done."}"#.to_owned(),
    ]);
    let s = scripted("google-clean-answers", Sync::Google, model);
    let id = event_proposed(&s.base);
    s.dismiss(&id, 0, &format!("not {MARKER}"))
        .expect(200, &[("/proposals/0/state", is("dismissed"))]);

    // A reading whose last line is an act says `idle` before the second round begins, so the wait
    // is for a reply after the act.
    let read = common::poll_conversation(&s.base, &id, |read| {
        let turns = read["turns"].as_array().map_or(&[][..], Vec::as_slice);
        let act = turns.iter().rposition(|turn| turn["who"] == "act");
        read["state"] == "idle"
            && act.is_some_and(|act| act + 1 < turns.len())
            && turns.last().is_some_and(|turn| turn["who"] == "model")
    });
    let answers: Vec<&Value> = (read["turns"].as_array().expect("turns").iter())
        .filter(|turn| turn["verb"] == "propose_act")
        .collect();
    assert_eq!(
        answers.len(),
        1 + refusals.len(),
        "one propose_act answer of the first round and one per refusal of the dismissal's:\n{}",
        common::told(&read)
    );
    for answer in &answers {
        check("an answer", answer, &[("/text", lacks(MARKER))]);
    }
    check(
        "the revision",
        answers[1],
        &[("/outcome/is", is("refused"))],
    );
}

#[test]
fn the_setup_opening_asks_for_the_client_only_while_none_is_kept() {
    let s = serving("google-opening");
    let opening = || {
        let template = suzatary_connect::connect::TemplateId::Google;
        let id = common::opening(
            &s.base,
            &suzatary_conversations::secretary::store::Entry::SetUp {
                at: common::next_instant(),
                title: suzatary_memory::secretary::words::Words::kept(template.template().called()),
                template,
            },
        );
        common::poll_conversation(&s.base, &id, |read| read["turns"][0]["text"].is_string())
            ["turns"][0]["text"]
            .as_str()
            .expect("the box's first line")
            .to_owned()
    };
    let client = "make the box's Google Cloud client";
    text("before a client", &opening(), [has(client)]);
    let _ = s.consent();
    text(
        "with a client",
        &opening(),
        [
            lacks(client),
            has("First, tap the account's Sign in with Google card"),
        ],
    );
}

/// Every sign-in that fails, abandoned, never called back, refused or holding a grant that cannot
/// read the mail, leaves the instance as it was, and the Connect card's tap writes nothing.
#[test]
fn a_lieer_account_moves_onto_the_sign_in_only_once_its_grant_reads_its_mail() {
    let s = serving_as("google-lieer", Sync::Gmail, |world| world);
    assert_eq!(s.mail_line(), "Gmail, through lieer's own grant.");
    let unchanged = |case: &str| {
        assert_eq!(
            s.declared(),
            vec![account(Sync::Gmail)],
            "{case}: the instance is as it was"
        );
        assert!(s.grants().is_empty(), "{case}: no grant is kept");
        assert!(s.checks.checked().is_empty(), "{case}: nothing was read");
    };
    common::asked(
        &s.fakes,
        "connect",
        suzatary_inbox::secretary::acts::Act::Connect {
            connection: suzatary_connect::connect::Connection::parse("google", &[ADA.to_owned()])
                .expect("a Google account"),
        },
    );
    s.tapped("connect", 0, &json!({}), "acted");
    unchanged("the Connect card's tap");

    // Abandoned: the sign-in tapped, Google's page never opened.
    let link = s.consent();
    unchanged("a sign-in abandoned before Google's page");
    // Google's page consented to, and its callback never reached the box.
    let callback = s.consented(&link);
    unchanged("a callback that never comes");
    // Google sends the browser back refused.
    assert_eq!(s.refused(&callback).0, 303);
    unchanged("a sign-in Google refused");

    s.fake.refusing_mail(true);
    assert_eq!(redirected(&s.consented(&s.reopened())).0, 303);
    unchanged("a grant that cannot read the mail");
    s.outcome(
        "google_sign_in",
        "failed",
        [has("lieer reads its mail as before")],
    );

    s.fake.refusing_mail(false);
    assert_eq!(redirected(&s.consented(&s.reopened())).0, 303);
    assert_eq!(
        s.declared(),
        vec![account(Sync::Google)],
        "the account moved, its folder kept"
    );
    assert!(!s.grants().is_empty());
    assert_eq!(
        s.checks.checked().len(),
        1,
        "its calendars are read at once"
    );
    // Read with no wait after the callback answered: the callback rereads the instance file
    // before it answers, as a tap does, so the page that lands next reads the account moved.
    let said = s.mail_line();
    assert!(said.starts_with("Google: "), "{said}");
}

/// A round that read mail proposes the move of a lieer account onto the sign-in with Google. The
/// card names the address and says the round read outside text, and its tap leads to the same
/// move as a card from the owner's own words.
#[test]
fn a_connect_card_from_a_round_that_read_mail_moves_the_lieer_account_by_its_tap() {
    let model = common::FakeModel::saying_owned([
        r#"{"say": "", "calls": [{"verb": "search", "args": {"query": "connect"}}]}"#.to_owned(),
        json!({ "say": "Asking.", "calls": [propose_act(&json!({
            "act": "connect", "template": "google", "params": [ADA],
            "why": "the owner asked to read this account with Google",
            "sources": format!("mail:{MARKED_MAIL}"),
        }))] })
        .to_string(),
        r#"{"say": "Proposed."}"#.to_owned(),
    ]);
    let s = scripted("google-lieer-tainted", Sync::Gmail, model);
    let id = common::opened(&s.base, "Connect");
    let proposed = common::said(&s.base, &id, "connect my account with Google");
    check(
        "the card names the address and the round's reading",
        &proposed,
        &[
            ("/proposals/0/act/kind", is("connect")),
            ("/proposals/0/act", has(ADA)),
            ("/proposals/0/why", has("read outside text")),
        ],
    );

    s.tapped(&id, 0, &json!({}), "acted");
    assert_eq!(
        s.declared(),
        vec![account(Sync::Gmail)],
        "the tap writes nothing until the sign-in reads the mail"
    );
    assert_eq!(redirected(&s.consented(&s.consent())).0, 303);
    assert_eq!(
        s.declared(),
        vec![account(Sync::Google)],
        "the account moved, as it does for a card from the owner's own words"
    );
}

/// The callback and consent routes of a table's grant read no code and open nothing for a state
/// the box never drew or a card that holds no consent.
#[test]
fn a_table_grants_callback_with_a_state_never_drawn_exchanges_nothing() {
    let s = serving("oauth-wrong-state");
    let forged = format!(
        "{}/api/oauth/callback?state=dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk&code=4%2Ffake-code-1",
        s.base
    );
    assert_eq!(redirected(&forged).0, 400);
    let stateless = format!("{}/api/oauth/callback?code=4%2Ffake-code-1", s.base);
    assert_eq!(redirected(&stateless).0, 400, "no state, no callback");
    let unopened = format!("{}/api/oauth/consent/p{}", s.base, "0".repeat(32));
    assert_eq!(
        redirected(&unopened).0,
        404,
        "a card holding no consent opens none"
    );
    assert_eq!(s.fake.exchanges(), 0);
}
