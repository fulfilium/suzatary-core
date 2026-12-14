//! The operator's tap at the box's terminal performs every card but the ones that send mail or
//! grant a way to, over one proposal of every kind; the device's tap performs them all.

use prodrome_data::event::EventVocabulary;
use prodrome_data::literal::codec::Literal as _;
use prodrome_data::literal::parse_literal;
use suzatary_google::calendar::NewEvent;
use suzatary_google::calendar::When;
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary};
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::sending::Sending;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::slot::Slot;
use suzatary_signatures::signatures::Seat;

const SHA: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

/// A proposal as the inbox stores it.
fn read(stored: &str) -> Proposal {
    let words = EventVocabulary::<InboxEvent>::new(&InboxVocabulary);
    let value = parse_literal(stored, &words).unwrap_or_else(|failed| panic!("{stored}: {failed}"));
    Proposal::from_value(&value).unwrap_or_else(|failed| panic!("{stored}: {failed}"))
}

/// One proposal of every kind, each act's arm among them.
fn every_kind() -> Vec<Proposal> {
    let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 11, d).expect("a day");
    let mut every: Vec<Proposal> = [
        "Email(account='her@example.test', to=('counsel@example.test',), cc=(), subject='Thursday', body='Thursday works.', attachments=())".to_owned(),
        format!(
            "Forward(account='her@example.test', to=('counsel@example.test',), cc=(), subject='Fwd: Notice', note='', message=Forwarded(file=StoredMessage(id='m1@example.test', size=4096, sha256='{SHA}', held=(), parts=()), style='attached', from='notices@example.test', subject='Notice', date=None))"
        ),
        "Changes(chain='life', acts=(Complete(todo='lease', note='signed'),))".to_owned(),
        format!("Remember(text='{SHA}', kind='person')"),
        "Decide(id='operatortaps', title='The operator taps', body='Not sends.', rationale='testing', supersedes=())".to_owned(),
        "Auth(account='her@example.test')".to_owned(),
        "AuthSend(account='her@example.test')".to_owned(),
        "AuthCalendar(account='her@example.test')".to_owned(),
        "Secret(name='PLUGIN_FCM_GOOGLE', why='a channel')".to_owned(),
        "Web(request=Search(query='train times'), rule=None)".to_owned(),
        format!(
            "Patch(repo='ada/notes', visibility='private', base='{}', patch='--- a/R\\n+++ b/R\\n@@ -1 +1 @@\\n-a\\n+b\\n', message='Fix')",
            "0".repeat(40)
        ),
        "DriveRead(path='/my-files/Taxes/return.pdf', size=None)".to_owned(),
        "CodingSession(task='Run the gates.')".to_owned(),
        format!("Device(actor='ada', key='{}')", "1".repeat(64)),
        "SignIn(since=None)".to_owned(),
        "SignInCode(url='https://claude.ai/oauth/authorize')".to_owned(),
        "UnlockStore(after=None)".to_owned(),
        "Connect(connection=Connection(template='ics', params=('WORK',)))".to_owned(),
        "Disconnect(connection=Connection(template='bridge', params=('ada@example.test',)))".to_owned(),
        "Grant(plugin='ics', origin='https://cal.example.test')".to_owned(),
        "GoogleClient(redirect='https://box.example.test/api/oauth/google/callback')".to_owned(),
        "GoogleSignIn(account='her@example.test', scopes=('mail',))".to_owned(),
        "AuthCode(grant='PLUGIN_GMAIL_ACCOUNT', account='her@example.test')".to_owned(),
        "Erase(fact=3, keys=())".to_owned(),
        "Afresh(conversation='default', turn=0)".to_owned(),
        format!("Retract(node='{SHA}')"),
        format!("Noise(sender='alerts@example.test', message='{SHA}')"),
    ]
    .iter()
    .map(|stored| read(stored))
    .collect();
    every.push(Proposal::Act(Act::CalendarEvent {
        account: EmailAddress::new("her@example.test").expect("an address"),
        provider: suzatary_google::calendar::Provider::Google,
        event: NewEvent::new("Dentist", When::all_day(day(3), day(4)).expect("a day"), "")
            .expect("an event"),
    }));
    every
}

/// The kinds a tap sends mail on, named by hand rather than read from the code that decides, and
/// complete because the match names every arm.
fn sends(proposal: &Proposal) -> bool {
    match proposal {
        // A table's grant may reach a provider's send API, and the card does not say.
        Proposal::Email(_)
        | Proposal::Forward(_)
        | Proposal::Act(
            Act::Consent {
                slot: Slot::Smtp, ..
            }
            | Act::AuthCode { .. },
        ) => true,
        Proposal::Changes(_)
        | Proposal::Remember { .. }
        | Proposal::Decide(_)
        | Proposal::Act(
            Act::Consent {
                slot: Slot::Imap | Slot::Calendar,
                ..
            }
            | Act::Secret { .. }
            | Act::Web { .. }
            | Act::Patch { .. }
            | Act::DriveRead { .. }
            | Act::CodingSession { .. }
            | Act::Device(_)
            | Act::SignIn { .. }
            | Act::SignInCode { .. }
            | Act::UnlockStore { .. }
            | Act::Connect { .. }
            | Act::Disconnect { .. }
            | Act::Grant { .. }
            | Act::Retract { .. }
            | Act::GoogleClient { .. }
            // Retired: a tap performs nothing of it.
            | Act::GoogleSignIn { .. }
            | Act::CalendarEvent { .. }
            | Act::Erase { .. }
            | Act::Afresh { .. }
            | Act::Noise { .. }
            | Act::Restore { .. },
        ) => false,
    }
}

#[test]
fn the_operators_tap_performs_every_card_but_the_ones_that_send() {
    let every = every_kind();
    let kinds: std::collections::BTreeSet<String> = every
        .iter()
        .map(|proposal| match proposal {
            Proposal::Act(act) => act.kind().to_owned(),
            other => format!("{other:?}")
                .split(['(', ' '])
                .next()
                .unwrap_or_default()
                .to_owned(),
        })
        .collect();
    assert_eq!(
        kinds.len(),
        every.len(),
        "one proposal of each kind: {kinds:?}"
    );
    for proposal in &every {
        let sending = Sending::of(proposal);
        assert!(sending.performed_from(Seat::Device), "{proposal:?}");
        assert_eq!(
            sending.performed_from(Seat::Operator),
            !sends(proposal),
            "{proposal:?}"
        );
    }
    assert_eq!(every.iter().filter(|p| sends(p)).count(), 4);
}
