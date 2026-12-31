//! The failing sources' rule, over the stores held in core's memory.

use chrono::Duration;
use std::collections::BTreeSet;
use suzatary_cards::secretary::bootstrap::Answering;
use suzatary_cards::secretary::failing::*;
use suzatary_cards::secretary::noticed::Owed;
use suzatary_connect::connect::{Connection, Declared};
use suzatary_connect::settings::{Settable, Settables};
use suzatary_google::calendar::CalendarName;
use suzatary_health::health::Failure;
use suzatary_health::health::Outcome;
use suzatary_health::health::SourceKey;
use suzatary_health::health::{Healths, Instant};
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox::Fold;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_services::plugin::{self, Bundle, Pin, Shipped, Whence};
use suzatary_stores::stores::InMemory;

fn at(hour: u32) -> Instant {
    chrono::NaiveDate::from_ymd_opt(2026, 10, 1)
        .and_then(|day| day.and_hms_opt(0, 0, 0))
        .expect("an instant")
        + Duration::hours(i64::from(hour))
}

fn work() -> Connection {
    Connection::parse("ics", &["Work".to_owned()]).expect("a calendar")
}

fn account() -> Connection {
    Connection::parse("bridge", &["ada@example.test".to_owned()]).expect("an account")
}

struct World {
    declared: Declared,
    settables: Settables,
    answered: Healths<String>,
    health: Healths<SourceKey>,
    heard: BTreeSet<CalendarName>,
}

impl World {
    fn new() -> Self {
        let declared = Declared::shipping_the_calendar()
            .with(&work())
            .and_then(|declared| declared.with(&account()))
            .expect("declared");
        Self {
            settables: Settables::derive(
                suzatary_connect::settings::MODEL_TOKEN,
                None,
                &declared.plugins,
            ),
            declared,
            answered: Healths::default(),
            health: Healths::default(),
            heard: BTreeSet::new(),
        }
    }

    fn link(&mut self, at: Instant, outcome: Outcome) {
        let key = work()
            .source(&self.declared)
            .expect("a calendar reads its link");
        self.health = self
            .health
            .join(&Healths::one(key, at, outcome, "it answered"));
    }

    fn owed(&self, now: Instant) -> Owed {
        let resolves = |_: &Settable| true;
        let answering = Answering {
            model: "a-cli/a-model",
            health: &self.answered,
            settables: &self.settables,
            resolves: &resolves,
        };
        owed(&Observed {
            declared: &self.declared,
            answering: &answering,
            health: &self.health,
            heard: Some(&self.heard),
            now,
        })
    }
}

fn file(
    owed: &Owed,
    inbox_store: &InMemory<InboxEvent>,
    conversations: &suzatary_stores::stores::conversations::InMemory,
    hour: u32,
) {
    owed.file(
        conversations.conversations(),
        inbox_store,
        prodrome_data::instant::datetime_of(at(hour)).expect("in range"),
    )
    .expect("filed");
}

fn secrets_filed(fold: &Fold) -> usize {
    fold.objects()
        .filter(|object| {
            object.asked.proposer == Proposer::Box
                && matches!(&object.asked.proposal, Proposal::Act(Act::Secret { .. }))
        })
        .count()
}

#[derive(Debug, Clone, Copy)]
enum Seen {
    Synced,
    Refused(u16),
    Unreached,
    Outage,
}

fn seen() -> impl proptest::strategy::Strategy<Value = Seen> {
    use proptest::prelude::*;
    prop_oneof![
        Just(Seen::Synced),
        proptest::sample::select(vec![401u16, 403, 404]).prop_map(Seen::Refused),
        Just(Seen::Unreached),
        Just(Seen::Outage),
    ]
}

proptest::proptest! {
    /// However often each failure is seen, whatever its class moves to between sightings,
    /// and whatever the box restarts between filings, one card is filed per episode of a
    /// failing link, an episode being every result since one success; and the card stays as
    /// it stood until a success.
    #[test]
    fn one_act_per_connection_and_since(
        script in proptest::collection::vec((seen(), 1u8..4, proptest::bool::ANY), 1..20)
    ) {
        let mut world = World::new();
        let inbox_store = InMemory::<InboxEvent>::default();
        let conversations = suzatary_stores::stores::conversations::InMemory::default();
        let mut episodes = 0usize;
        let mut open_episode = false;
        let mut hour = 0;
        for (result, sightings, dismiss) in script {
            hour += 1;
            world.link(at(hour), outcome(result));
            match result {
                Seen::Synced => open_episode = false,
                Seen::Refused(_) | Seen::Unreached | Seen::Outage => {
                    if !open_episode {
                        episodes += 1;
                        open_episode = true;
                    }
                }
            }
            for _ in 0..sightings {
                file(&world.owed(at(hour)), &inbox_store, &conversations, hour);
            }
            let fold = inbox::fold(&inbox_store).expect("reads");
            let waiting = fold.objects().filter(|object| {
                object.reading.open()
                    && matches!(&object.asked.proposal, Proposal::Act(Act::Secret { .. }))
            }).count();
            proptest::prop_assert!(waiting <= 1, "{} cards wait at once", waiting);
            if dismiss
                && let Some(open) = fold.objects().find(|object| object.reading.open())
            {
                let owner = prodrome_data::event::Actor::new("ada").expect("an actor");
                let when = prodrome_data::instant::datetime_of(at(hour)).expect("in range");
                inbox::dismiss(&inbox_store, &open.id, &owner, when, "not now").expect("dismissed");
            }
        }
        let fold = inbox::fold(&inbox_store).expect("reads");
        proptest::prop_assert_eq!(secrets_filed(&fold), episodes);
        // A quiet calendar's removal is withdrawn once its link fails, since a fix card
        // stands then; only the fix cards are counted here.
        let withdrawn = fold.objects().filter(|object| {
            matches!(&object.asked.proposal, Proposal::Act(Act::Secret { .. }))
            && matches!(object.reading.shown().map(|answer| &answer.response),
                Some(suzatary_inbox::secretary::responded::Responded::Withdrawn(_)))
        }).count();
        // Only an episode a success ended withdraws its card.
        proptest::prop_assert!(withdrawn <= episodes.saturating_sub(usize::from(open_episode)));
    }
}

/// The secrets rule and this one ask for a link stored nowhere once between them, however
/// many times the box files and whatever class its failure moves to: one card waits, its
/// words name no earlier card, and a filing over an unchanged state writes nothing.
#[test]
fn a_missing_link_is_asked_for_by_one_card_however_often_the_box_files() {
    let mut world = World::new();
    let inbox_store = InMemory::<InboxEvent>::default();
    let conversations = suzatary_stores::stores::conversations::InMemory::default();
    let missing = |name: &Settable| name.name().starts_with("PLUGIN_ICS");
    let failures = [
        Seen::Refused(401),
        Seen::Unreached,
        Seen::Outage,
        Seen::Refused(404),
    ];
    for hour in 1..=24 {
        world.link(at(hour), outcome(failures[hour as usize % failures.len()]));
        for _ in 0..3 {
            let fold = inbox::fold(&inbox_store).expect("reads");
            let owed = suzatary_cards::secretary::fixes::owed(&world.settables, missing, &fold)
                .then(world.owed(at(hour)));
            let before = suzatary_store::store::Reads::objects(&inbox_store)
                .expect("reads")
                .len();
            file(&owed, &inbox_store, &conversations, hour);
            let after = suzatary_store::store::Reads::objects(&inbox_store)
                .expect("reads")
                .len();
            if hour > 1 {
                assert_eq!(after, before, "hour {hour}: a filing wrote");
            }
        }
        let fold = inbox::fold(&inbox_store).expect("reads");
        assert_eq!(secrets_filed(&fold), 1, "hour {hour}");
        let waiting: Vec<_> = fold
            .objects()
            .filter(|object| object.reading.open())
            .filter_map(|object| match &object.asked.proposal {
                Proposal::Act(Act::Secret { why, .. }) => Some(why.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(waiting.len(), 1, "hour {hour}");
        assert!(!waiting[0].contains("proposal:"), "{}", waiting[0]);
    }
}

fn outcome(result: Seen) -> Outcome {
    match result {
        Seen::Synced => Outcome::Succeeded,
        Seen::Refused(status) => Outcome::Failed(Failure::of_status(status)),
        Seen::Unreached => Outcome::Failed(Failure::Unreachable),
        Seen::Outage => Outcome::Failed(Failure::Unclassified),
    }
}

/// A link of a plugin that fills no calendar holds nothing in any calendar, so a synced one is
/// offered no removal.
#[test]
fn a_synced_link_of_a_plugin_that_fills_no_calendar_is_offered_no_removal() {
    let forecast = suzatary_connect::connect::ICS_BUNDLE
        .replace("\"ics\"", "\"forecast\"")
        .replace("\"calendar\"", "\"plugins\"")
        .replace("PLUGIN_ICS_", "PLUGIN_FORECAST_");
    let mut world = World::new();
    world.declared.release = world.declared.release.clone().shipping(&forecast);
    let link = Connection::parse("forecast", &["Home".to_owned()]).expect("a link");
    world.declared = world.declared.with(&link).expect("declared");
    world.health = world.health.join(&Healths::one(
        link.source(&world.declared).expect("a link source"),
        at(1),
        Outcome::Succeeded,
        "it answered",
    ));
    let owed = world.owed(at(2));
    assert!(
        !format!("{owed:?}").contains("Home"),
        "the forecast link was offered for removal: {owed:?}"
    );
}

/// A link of a sink fails by its deliveries: a read of it, from when it was loaded as a source,
/// asks for nothing.
#[test]
fn a_sinks_link_is_asked_for_by_its_deliveries_alone() {
    let text = suzatary_connect::connect::ICS_BUNDLE
        .replace("\"ics\"", "\"adder\"")
        .replace("PLUGIN_ICS_", "PLUGIN_ADDER_");
    let bundle: Bundle = toml::from_str(&text).expect("a bundle");
    let adder = bundle.name().clone();
    let mut world = World::new();
    world.declared.release = world.declared.release.clone().admitting([Shipped {
        pin: Pin::of_nothing(Whence::Release(adder.clone())),
        world: Some(plugin::World::Sink),
        does: bundle.does().cloned(),
        setup: bundle.setup().cloned(),
    }]);
    let link = Connection::parse("adder", &["Home".to_owned()]).expect("a link");
    world.declared = world.declared.with(&link).expect("declared");
    world.settables = Settables::derive(
        suzatary_connect::settings::MODEL_TOKEN,
        None,
        &world.declared.plugins,
    );
    let table = (world.declared.plugins.iter())
        .find(|table| *table.name() == adder)
        .expect("its table");
    let deliveries = SourceKey::Delivery(adder.clone());
    for read in plugin::Role::any_key(table.allowed()) {
        if read != deliveries {
            let refused = Outcome::Failed(Failure::of_status(401));
            world.health = (world.health).join(&Healths::one(read, at(1), refused, "it answered"));
        }
    }
    assert_eq!(world.owed(at(2)), Owed::default());

    let refused = Outcome::Failed(Failure::of_status(401));
    world.health = (world.health).join(&Healths::one(deliveries, at(3), refused, "it answered"));
    assert!(
        format!("{:?}", world.owed(at(4))).contains("PLUGIN_ADDER_HOME"),
        "a refused delivery asks for its key again"
    );
}
