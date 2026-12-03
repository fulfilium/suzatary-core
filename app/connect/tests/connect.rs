//! The connection algebra's laws, over generated instances and connections.

use prodrome_data::literal::codec::Literal as _;
use proptest::prelude::*;
use suzatary_connect::connect::{
    CATALOG, Checked, Connection, Declared, PLAIN, Params, Seen, StepShape, Table, Template,
    TemplateId,
};
use suzatary_connect::secrets::SecretState;
use suzatary_connect::settings::{Page, Settable, Settables};
use suzatary_health::health::Refused;
use suzatary_health::health::{Health, Outcome};
use suzatary_mail::mail::account::Authority;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_services::plugin::{Manifest, Pin, Release, Whence};

/// The ICS bundle's manifest, whose `[setup]` is the calendar's template.
const ICS_BUNDLE: &str = suzatary_connect::connect::ICS_BUNDLE;

/// The release that ships the ICS bundle, which a first calendar is pinned to.
fn release() -> Release {
    Release::default().shipping(ICS_BUNDLE)
}

fn calendar() -> Template {
    suzatary_connect::connect::template(&release(), &TemplateId::parse("ics").expect("a name"))
        .expect("the release ships its setup")
}

fn email() -> impl Strategy<Value = EmailAddress> {
    "[a-c]{1,3}@example\\.test".prop_map(|text| EmailAddress::new(&text).expect("an address"))
}

fn connection() -> impl Strategy<Value = Connection> {
    let made =
        |id: TemplateId, params: Params| Connection::new(id.template(), params).expect("its shape");
    prop_oneof![
        Just(made(TemplateId::GitRemote, Params::Nothing)),
        "/[a-c]{1,3}(/[a-c]{1,3})?".prop_map(move |folder| made(
            TemplateId::DriveCli,
            Params::Folder(folder.parse().expect("a folder"))
        )),
        "[A-Za-z]{1,6}( [a-z]{1,3})?".prop_map(move |label| Connection::new(
            calendar(),
            Params::Label(suzatary_health::health::Label::parse(&label).expect("a label"))
        )
        .expect("its shape")),
        email().prop_map(move |email| made(TemplateId::Gmail, Params::Address(email))),
        email().prop_map(move |email| made(TemplateId::Google, Params::Address(email))),
        email().prop_map(move |email| made(TemplateId::Proton, Params::Address(email))),
        (
            email(),
            prop_oneof![Just(Authority::Organizations), Just(Authority::Consumers)]
        )
            .prop_map(move |(email, tenant)| made(
                TemplateId::MsImap,
                Params::Microsoft { email, tenant }
            )),
        Just(made(TemplateId::Model, Params::Nothing)),
        Just(made(TemplateId::Ntfy, Params::Nothing)),
        Just(made(TemplateId::Fcm, Params::Nothing)),
    ]
}

/// Plugins declared by hand, so a generated instance holds manifests no template would write.
fn by_hand() -> impl Strategy<Value = Vec<Manifest>> {
    let data = |path: &str| Pin::of_nothing(Whence::parse(path).expect("a whence"));
    let ics = Manifest::declare(
        "ics",
        data("data:plugins/mine"),
        &["https://calendar.example.test"],
    )
    .expect("a manifest");
    let other = Manifest::declare(
        "dueday",
        data("data:plugins/dueday"),
        &["https://dueday.example.test"],
    )
    .expect("a manifest");
    let Table::Link(fragment) = calendar().table else {
        unreachable!("the calendar's template writes a link")
    };
    let bare = fragment.manifest(&release()).expect("its manifest");
    prop_oneof![
        Just(Vec::new()),
        Just(vec![ics.clone()]),
        Just(vec![bare.clone()]),
        Just(vec![other.clone(), bare]),
        Just(vec![other.clone(), ics]),
        Just(vec![other]),
    ]
}

/// Tables written by hand, then by connections, with refusals ignored.
fn declared() -> impl Strategy<Value = Declared> {
    (by_hand(), proptest::collection::vec(connection(), 0..8)).prop_map(|(plugins, connections)| {
        let start = Declared {
            plugins,
            release: release(),
            ..Declared::default()
        };
        connections.iter().fold(start, |declared, connection| {
            declared.with(connection).unwrap_or(declared)
        })
    })
}

fn flip<T: Clone>(list: &[T]) -> Vec<T> {
    list.iter().rev().cloned().collect()
}

fn reversed(declared: &Declared) -> Declared {
    Declared {
        accounts: flip(&declared.accounts),
        plugins: flip(&declared.plugins),
        drive: flip(&declared.drive),
        channels: flip(&declared.channels),
        release: declared.release.clone(),
    }
}

fn health(results: &[(u32, bool)]) -> Option<Health> {
    results
        .iter()
        .map(|(minute, ok)| {
            Health::of(
                chrono::NaiveDate::from_ymd_opt(2026, 10, 9)
                    .and_then(|day| day.and_hms_opt(9, minute % 60, 0))
                    .expect("an instant"),
                if *ok {
                    Outcome::Succeeded
                } else {
                    Outcome::Failed(suzatary_health::health::Failure::Unclassified)
                },
                "the sync said no",
            )
        })
        .reduce(|joined, one| joined.join(&one))
}

proptest! {
    /// A connection written into an instance is read back out of it whole.
    #[test]
    fn a_connection_is_read_back_out_of_its_tables(declared in declared(), connection in connection()) {
        if let Ok(written) = declared.with(&connection) {
            let read = written.connections();
            prop_assert_eq!(read.get(&connection.key()), Some(&connection));
        }
    }

    /// Removing what was added leaves the tables as they were, except a manifest the add declared;
    /// adding twice is refused.
    #[test]
    fn removing_what_was_added_leaves_what_was_there(declared in declared(), connection in connection()) {
        let moved = declared.connections().contains_key(&connection.key());
        if let (Ok(written), false) = (declared.with(&connection), moved) {
            let mut kept = declared.clone();
            kept.plugins.extend(
                written
                    .plugins
                    .iter()
                    .filter(|held| declared.plugins.iter().all(|had| had.name() != held.name()))
                    .map(|added| added.without_credential(&connection.secrets()[0])),
            );
            prop_assert_eq!(written.without(&connection), Ok(kept));
            prop_assert_eq!(
                written.with(&connection),
                Err(Refused::Duplicate(connection.called()))
            );
        }
    }

    /// Only a template no table holds is refused on a new key; a held key is written over only by
    /// a connection that moves it, keeping the account's folder.
    #[test]
    fn a_new_connection_is_written_unless_no_table_holds_it(declared in declared(), connection in connection()) {
        let held = declared.connections().get(&connection.key()).cloned();
        match declared.with(&connection) {
            Ok(written) => match held {
                None => {}
                Some(held) => {
                    prop_assert!(connection.moves(&held));
                    prop_assert_eq!(written.accounts.len(), declared.accounts.len());
                    let subdirs = |tables: &Declared| tables.accounts.iter().map(|account| account.subdir.clone()).collect::<Vec<_>>();
                    prop_assert_eq!(subdirs(&written), subdirs(&declared));
                    prop_assert_eq!(written.connections().get(&connection.key()).cloned(), Some(connection.clone()));
                }
            },
            Err(Refused::Duplicate(_)) => prop_assert!(held.is_some_and(|held| !connection.moves(&held))),
            Err(Refused::Unwritten { .. }) => prop_assert!(matches!(
                connection.id(),
                TemplateId::GitRemote | TemplateId::Model
            )),
            Err(other) => prop_assert!(false, "{other}"),
        }
    }

    /// The connections are a function of the tables as sets.
    #[test]
    fn the_reading_is_a_function_of_the_tables_as_sets(declared in declared()) {
        prop_assert_eq!(declared.connections(), reversed(&declared).connections());
    }

    /// Every secret a connection's steps ask for is a name its deployment declares.
    #[test]
    fn every_secret_a_step_asks_for_is_settable(declared in declared()) {
        let settables = Settables::derive("MODEL_TOKEN", declared.channels.iter().copied(),
            None,
            &declared.plugins,
        );
        for connection in declared.connections().values() {
            for name in connection.secrets() {
                prop_assert!(Settable::mint(&settables, &name).is_ok(), "{name}");
            }
        }
    }

    /// A connection's text form and its stored literal read back as it.
    #[test]
    fn a_connection_reads_back_from_its_text_and_its_literal(connection in connection()) {
        prop_assert_eq!(
            Connection::parse(connection.id().as_str(), &connection.params().texts()),
            Ok(connection.clone())
        );
        prop_assert_eq!(Connection::from_value(&connection.to_value()), Ok(connection.clone()));
        let json = serde_json::to_string(&connection).expect("it prints");
        prop_assert_eq!(serde_json::from_str::<Connection>(&json).ok(), Some(connection));
    }

    /// Meeting a step never makes a standing ask more, in the join's order.
    #[test]
    fn meeting_a_step_never_makes_a_standing_ask_more(
        connection in connection(),
        resolved in proptest::collection::vec(any::<bool>(), 0..3),
        more in proptest::collection::vec(any::<bool>(), 0..3),
        signed in any::<bool>(),
        results in proptest::collection::vec((0u32..60, any::<bool>()), 0..4),
        later in proptest::collection::vec((0u32..60, any::<bool>()), 0..4),
    ) {
        let secrets = connection.secrets();
        let held = |on: &dyn Fn(usize) -> bool| -> Vec<String> {
            secrets.iter().enumerate().filter(|(at, _)| on(*at)).map(|(_, name)| name.clone()).collect()
        };
        let at = |list: &[bool], index: usize| list.get(index).copied().unwrap_or(false);
        let fewer = held(&|index| at(&resolved, index));
        let wider = held(&|index| at(&resolved, index) || at(&more, index));
        let standing = |set: &[String], signed_in: bool, health: Option<&Health>| {
            let secret = |name: &str| {
                if set.iter().any(|held| held == name) { SecretState::Set } else { SecretState::Missing }
            };
            connection.standing(&Seen {
                secret: &secret,
                signed_in: &|_: &EmailAddress| signed_in,
                held: &|_, _: &EmailAddress| signed_in,
                checked: Checked::of(health),
                reach: &PLAIN,
            })
        };
        let (before, joined) = (health(&results), health(&[results.clone(), later].concat()));
        let narrow = standing(&fewer, false, before.as_ref());
        for wide in [
            standing(&wider, false, before.as_ref()),
            standing(&fewer, signed, before.as_ref()),
            standing(&fewer, false, joined.as_ref()),
        ] {
            prop_assert_eq!(narrow.clone().join(wide), narrow.clone());
        }
    }
}

/// Every template is the catalog's under its own unique name, and its help links are https.
#[test]
fn the_catalog_is_one_template_per_name() {
    for (template, id) in CATALOG.iter().zip(TemplateId::CATALOG) {
        assert_eq!(template.id, id);
        assert_eq!(id.template(), *template);
        assert_eq!(TemplateId::parse(id.as_str()), Ok(id.clone()));
        for step in template.steps.iter() {
            if let StepShape::Secret { help, .. } = step {
                assert!(
                    !matches!(help.page, Page::At(href) if !href.starts_with("https://")),
                    "{id:?}"
                );
            }
        }
    }
    let mut names: Vec<&str> = TemplateId::CATALOG.iter().map(TemplateId::as_str).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), TemplateId::CATALOG.len());
}

/// Every constructor this crate stores, with its fields in print order.
#[test]
fn the_stored_names_are_pinned() {
    prodrome_data::literal::codec::assert_pinned(
        &[suzatary_connect::connect::CONNECTION],
        "Connection(template, params)",
    );
}

/// Calendars are the owner's choice for each account: a Microsoft account signed in for reading
/// and sending owes nothing and stands complete, so the calendar consent is no step of its
/// template.
#[test]
fn a_microsoft_account_signed_in_for_mail_owes_no_calendar_card() {
    let connection = Connection::new(
        TemplateId::MsImap.template(),
        Params::Microsoft {
            email: EmailAddress::new("ada@example.test").expect("an address"),
            tenant: Authority::Organizations,
        },
    )
    .expect("a Microsoft account");
    let seen = Seen {
        secret: &|_: &str| SecretState::Set,
        signed_in: &|_: &EmailAddress| true,
        held: &|_, _: &EmailAddress| true,
        checked: Checked::Once,
        reach: &PLAIN,
    };
    assert!(connection.unmet(&seen).is_empty());
    assert_eq!(
        connection.standing(&seen),
        suzatary_connect::connect::Standing::Kept
    );
}

/// The calendar's template, read from the ICS bundle's `[setup]`, words its card, its opening and
/// its table as the catalog's constant did before it moved there (read from `origin/master`).
#[test]
fn the_calendar_from_its_bundle_reads_as_the_catalog_s_did() {
    use suzatary_connect::settings::Help;
    let work = Connection::parse("ics", &["Work".to_owned()])
        .and_then(|link| link.shipped(&release()))
        .expect("a calendar");
    let text = "In your calendar's settings, copy its secret address in iCal format (a link \
                ending in .ics). A Google account's calendars need no link: connect the account \
                itself, which reads them through Google's own API.";
    assert_eq!(work.called(), "your Work calendar");
    assert_eq!(work.writes(), "one link for the calendar");
    assert_eq!(work.key().to_string(), "calendar/WORK");
    assert_eq!(work.secrets(), ["PLUGIN_ICS_WORK"]);
    let steps: Vec<String> = work
        .steps()
        .iter()
        .map(|step| step.sentence(&PLAIN))
        .collect();
    assert_eq!(
        steps,
        ["set your Work calendar's secret link in its card's field"]
    );
    assert_eq!(
        work.template().called(),
        "Connect a calendar, by its secret iCal link"
    );
    assert_eq!(
        work.template().opening(SecretState::Missing),
        format!(
            "Connect a calendar, by its secret iCal link. First, paste your calendar's secret \
             link into the field of its card. {text}. To begin, reply with a name for it, such \
             as Work, and the card that connects it comes next. Each step after it stands on its \
             line in Settings and in the Inbox."
        )
    );
    assert_eq!(
        Help::label("PLUGIN_ICS_WORK", &release()),
        "your Work calendar's secret link"
    );
    let help = Help::of("PLUGIN_ICS_WORK", None, &release()).expect("its help");
    assert_eq!((help.text.as_ref(), help.link), (text, None));
    assert_eq!(
        suzatary_connect::connect::plugin_called("ics", &release()),
        "the calendar"
    );
}

/// Settings offers the calendar because the release ships a bundle whose manifest declares its
/// setup, in the place the catalog's constant held; a release without it offers no calendar.
#[test]
fn the_calendar_is_offered_from_the_release_alone() {
    let offered = |release: &Release| -> Vec<String> {
        suzatary_connect::connect::offered(release, &[])
            .iter()
            .map(|template| template.id.as_str().to_owned())
            .collect()
    };
    assert_eq!(
        offered(&release()),
        [
            "google",
            "lieer",
            "imap-device-code",
            "bridge",
            "ics",
            "drive-cli",
            "ntfy",
            "fcm"
        ]
    );
    assert!(!offered(Release::none()).contains(&"ics".to_owned()));
    assert!(CATALOG.iter().all(|template| template.id.as_str() != "ics"));
    assert_eq!(
        suzatary_connect::connect::template(Release::none(), &calendar().id),
        Err(Refused::Template("ics".to_owned()))
    );
}
