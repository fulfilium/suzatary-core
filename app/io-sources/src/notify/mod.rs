//! Waking the phone ([`Notify`]) through the sink plugins `ntfy` and `fcm`.
//!
//! A message is a [`Push`], printed by the core: a closed sum of counts, a day and ids the box
//! minted, so the words a relay carries in the clear are the core's own, never stored text.
//! Each push goes to each address as one object, which the address's sink renders and the
//! [`Dir`] ledger lets the host perform once.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use suzatary_base::capability::Clock as _;
use suzatary_base::capability::Secret;
use suzatary_cards::notify::{Delivered, Notify, NotifyError, Printed, Push};
use suzatary_grant::ServiceKey;
use suzatary_health::health::plugin::{PluginName, Refusal};
use suzatary_io_access::secrets::SecretError;
use suzatary_io_local::clock::SystemClock;
use suzatary_plugin::{Dir, Effects, Object, Performed, Sink};
use suzatary_signatures::devices::Device;
use suzatary_store::store::Log;

/// The name of the `[[plugins]]` table whose sink wakes a phone through ntfy.
pub use suzatary_services::plugin::NTFY;

/// The name of the `[[plugins]]` table whose sink wakes a phone through Firebase.
pub use suzatary_services::plugin::FCM;

/// The sinks of a deployment, by the name of the `[[plugins]]` table that declares each.
pub trait Sinks: Send + Sync {
    /// The table `plugin`'s component, loaded as a sink, with what its run reaches.
    ///
    /// # Errors
    /// No such table, a bundle that does not match its pin, or a component that is no sink.
    fn load(&self, plugin: &str) -> Result<(Sink, Effects), String>;

    /// The value of the one credential `plugin`'s table declares a grant for; `None` when the
    /// plugin has no table, no grant, or no value. For `fcm` it is the service account key that
    /// signs and addresses.
    ///
    /// # Errors
    /// The secret store gave no answer.
    fn grant(&self, plugin: &str, reason: &str) -> Result<Option<Secret>, SecretError>;

    /// The ntfy topic, which is the whole of ntfy's access control: the secret `NTFY_TOPIC`, read
    /// only while a `[[plugins]]` table named `ntfy` is declared; `None` otherwise or with no value.
    ///
    /// # Errors
    /// The secret store gave no answer.
    fn topic(&self, reason: &str) -> Result<Option<Secret>, SecretError>;

    /// Record what the last delivery through `plugin`'s sink came to. The sink's health is its
    /// deliveries': no timer runs it.
    fn delivered(&self, plugin: &PluginName, came: Result<(), &str>);
}

/// Where one push goes, and so which sink reaches it.
#[derive(Clone, PartialEq, Eq)]
enum Address {
    /// An ntfy topic.
    Topic(String),
    /// A phone registered by `actor`: the Firebase project and the phone's registration token.
    Phone {
        project: String,
        actor: String,
        token: String,
    },
}

impl Address {
    const fn plugin(&self) -> &'static str {
        match self {
            Address::Topic(_) => NTFY,
            Address::Phone { .. } => FCM,
        }
    }

    /// The `to` of the push object, as `push.schema` spells it for the sink.
    fn to(&self) -> String {
        match self {
            Address::Topic(topic) => topic.clone(),
            Address::Phone { project, token, .. } => format!("{project}/{token}"),
        }
    }
}

/// What came of one address.
enum Sent {
    Accepted,
    /// An earlier push claimed this object.
    Claimed,
    /// The relay no longer knows the phone's token.
    Gone,
    Failed(String),
}

/// One deployment's channels: Firebase to every registered phone, and ntfy when a topic is set.
pub struct Channels<D: Log<String, Device>> {
    sinks: Arc<dyn Sinks>,
    ledger: Dir,
    /// The app a tap lands in.
    app: String,
    /// The Firebase project, when a service account is set.
    project: Option<String>,
    topic: Option<String>,
    devices: D,
}

impl<D: Log<String, Device>> Channels<D> {
    #[must_use]
    pub fn new(
        sinks: Arc<dyn Sinks>,
        ledger: Dir,
        app: &str,
        (project, topic): (Option<String>, Option<String>),
        devices: D,
    ) -> Self {
        Self {
            sinks,
            ledger,
            app: app.to_owned(),
            project,
            topic,
            devices,
        }
    }

    /// The channels whose grants the sinks' tables declare and the secret store holds.
    pub fn configured(
        reason: &str,
        (sinks, ledger): (Arc<dyn Sinks>, Dir),
        app: &str,
        devices: D,
    ) -> Result<Self, SecretError> {
        let project = (sinks.grant(FCM, reason)?)
            .and_then(|key| ServiceKey::parse(key.expose()))
            .map(|key| key.project_id);
        let topic = (sinks.topic(reason)?).map(|topic| topic.expose().to_owned());
        Ok(Self::new(sinks, ledger, app, (project, topic), devices))
    }

    fn addresses(&self) -> Result<Vec<Address>, NotifyError> {
        let mut addresses: Vec<Address> = (self.topic.iter())
            .map(|topic| Address::Topic(topic.clone()))
            .collect();
        if let Some(project) = &self.project {
            let everyone = suzatary_signatures::devices::everyone(&self.devices)
                .map_err(|error| NotifyError::Unreachable(error.to_string()))?;
            for (actor, phones) in &everyone {
                addresses.extend(phones.0.iter().map(|device| Address::Phone {
                    project: project.clone(),
                    actor: actor.clone(),
                    token: device.token.clone(),
                }));
            }
        }
        Ok(addresses)
    }

    /// Perform `printed` for `address` through `sink`, once.
    fn send(
        &self,
        (sink, effects): &(Sink, Effects),
        address: &Address,
        printed: &Printed,
    ) -> Sent {
        let object = Object::new(printed.object(&address.to(), SystemClock.now()));
        let prepared = match sink.prepare(effects, &object) {
            Ok(prepared) => prepared,
            Err(unperformed) => {
                return Sent::Failed(format!("{}: {unperformed}", address.plugin()));
            }
        };
        match prepared.perform(effects, &self.ledger) {
            Err(unwritten) => Sent::Failed(unwritten.to_string()),
            Ok(Performed::Already) => Sent::Claimed,
            Ok(Performed::Unsigned(refusal)) => {
                Sent::Failed(format!("{}: {refusal}", address.plugin()))
            }
            Ok(Performed::Sent(answers)) => judged(address, &answers),
        }
    }

    fn forget(&self, address: &Address) -> Result<(), String> {
        let Address::Phone { actor, token, .. } = address else {
            return Ok(());
        };
        suzatary_signatures::devices::forget(&self.devices, actor, token)
            .map_err(|error| format!("forgetting a gone device: {error}"))
    }
}

impl<D: Log<String, Device>> Notify for Channels<D> {
    fn push(&self, message: &Push) -> Result<Delivered, NotifyError> {
        let printed = message.printed(&self.app);
        let mut accepted = 0usize;
        let mut failed = BTreeSet::new();
        let mut loaded: BTreeMap<&'static str, Result<(Sink, Effects), String>> = BTreeMap::new();
        for address in self.addresses()? {
            let sink = loaded
                .entry(address.plugin())
                .or_insert_with(|| self.sinks.load(address.plugin()));
            let sent = match sink {
                Ok(sink) => self.send(sink, &address, &printed),
                Err(why) => Sent::Failed(format!("the {} sink: {why}", address.plugin())),
            };
            let plugin = PluginName::known(address.plugin());
            match sent {
                Sent::Accepted => {
                    accepted += 1;
                    self.sinks.delivered(&plugin, Ok(()));
                }
                Sent::Claimed => {}
                // The relay answered, so the sink works; the phone is the one that is gone.
                Sent::Gone => {
                    self.sinks.delivered(&plugin, Ok(()));
                    failed.extend(self.forget(&address).err());
                }
                Sent::Failed(why) => {
                    self.sinks.delivered(&plugin, Err(&why));
                    failed.insert(why);
                }
            }
        }
        if accepted == 0 && !failed.is_empty() {
            return Err(NotifyError::Unreachable(
                failed.into_iter().collect::<Vec<_>>().join("; "),
            ));
        }
        Ok(Delivered::to_devices(accepted))
    }
}

/// How this deployment reaches its sinks.
pub enum Configured<D: Log<String, Device>> {
    /// The store answered for the grants of the `ntfy` and `fcm` tables, if it declares them.
    Push(Box<Channels<D>>),
    /// The store gave no answer for them yet.
    Waiting(Box<Waiting<D>>),
}

impl<D: Log<String, Device> + Clone + Send + Sync> Notify for Configured<D> {
    fn push(&self, message: &Push) -> Result<Delivered, NotifyError> {
        match self {
            Configured::Push(channels) => channels.push(message),
            Configured::Waiting(waiting) => waiting.channels()?.push(message),
        }
    }
}

/// Channels whose grants the store has not yet answered for: every push asks it again and keeps
/// the first answer.
pub struct Waiting<D: Log<String, Device>> {
    reason: String,
    sinks: (Arc<dyn Sinks>, Dir),
    app: String,
    devices: D,
    answered: OnceLock<Channels<D>>,
}

impl<D: Log<String, Device> + Clone> Waiting<D> {
    #[must_use]
    pub fn new(reason: &str, sinks: (Arc<dyn Sinks>, Dir), app: &str, devices: D) -> Self {
        Self {
            reason: reason.to_owned(),
            sinks,
            app: app.to_owned(),
            devices,
            answered: OnceLock::new(),
        }
    }

    fn channels(&self) -> Result<&Channels<D>, NotifyError> {
        if let Some(channels) = self.answered.get() {
            return Ok(channels);
        }
        let (sinks, ledger) = &self.sinks;
        let channels = Channels::configured(
            &self.reason,
            (Arc::clone(sinks), ledger.clone()),
            &self.app,
            self.devices.clone(),
        )
        .map_err(|failed| {
            NotifyError::Unreachable(format!(
                "the secret store gave no answer for the push channels: {failed}"
            ))
        })?;
        Ok(self.answered.get_or_init(|| channels))
    }
}

/// What the statuses of an object's requests say about its address: a phone's token that the
/// relay answers 404 is gone.
fn judged(address: &Address, answers: &[Result<u16, Refusal>]) -> Sent {
    match answers {
        [Ok(404)] if matches!(address, Address::Phone { .. }) => Sent::Gone,
        _ if answers.iter().all(|answer| matches!(answer, Ok(200..=299))) => Sent::Accepted,
        _ => Sent::Failed(format!(
            "{}: {}",
            address.plugin(),
            (answers.iter())
                .map(|answer| match answer {
                    Ok(status) => format!("answered {status}"),
                    Err(refusal) => refusal.to_string(),
                })
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

    use suzatary_base::refusal::Refusal as Refused;
    use suzatary_io_access::secrets::SecretError;
    use suzatary_store::store::{Decide, Edit, StoreError};

    use super::*;

    const APP: &str = "https://box.example.ts.net";

    /// Sinks whose tables declare grants the locked store holds.
    struct LockedSinks(&'static Unlockable);

    impl Sinks for LockedSinks {
        fn grant(&self, plugin: &str, _: &str) -> Result<Option<Secret>, SecretError> {
            self.0.asked.fetch_add(1, SeqCst);
            if self.0.open.load(SeqCst) {
                Ok(None)
            } else {
                Err(SecretError::Timeout {
                    name: plugin.to_owned(),
                })
            }
        }
        fn topic(&self, _: &str) -> Result<Option<Secret>, SecretError> {
            Ok(None)
        }
        fn delivered(&self, _: &PluginName, _: Result<(), &str>) {}
        fn load(&self, plugin: &str) -> Result<(Sink, Effects), String> {
            panic!("no address, so {plugin} is not loaded")
        }
    }

    #[derive(Clone)]
    struct PanicsIfAsked;

    impl Log<String, Device> for PanicsIfAsked {
        fn keys(&self) -> Result<Vec<String>, StoreError> {
            panic!("the device store must not be read")
        }
        fn lines(&self, _: &String) -> Result<Vec<Device>, StoreError> {
            panic!("the device store must not be read")
        }
        fn start(&self, _: &String, _: &Device) -> Result<(), StoreError> {
            unreachable!()
        }
        fn push(&self, _: &String, _: &Device) -> Result<(), StoreError> {
            unreachable!()
        }
        fn edit(&self, _: &String, _: &mut Decide<'_, Device>) -> Result<Edit<Device>, Refused> {
            unreachable!()
        }
    }

    /// A store locked until `open` is set, counting what it is asked.
    #[derive(Default)]
    struct Unlockable {
        open: AtomicBool,
        asked: AtomicUsize,
    }

    /// A store locked when the box started is asked again at each push, and the first push
    /// after it is unlocked is delivered; the answer is then kept.
    #[test]
    fn the_push_right_after_an_unlock_is_delivered() {
        let store: &'static Unlockable = Box::leak(Box::default());
        let ledger = Dir::new(std::path::PathBuf::new());
        let waiting = Waiting::new(
            "test",
            (Arc::new(LockedSinks(store)), ledger),
            APP,
            PanicsIfAsked,
        );
        let configured = Configured::Waiting(Box::new(waiting));
        let push = Push::Agent {
            authored: 2,
            changes: 0,
        };
        let asked = || store.asked.load(SeqCst);
        assert!(
            configured.push(&push).is_err(),
            "a locked store is an error, never a zero"
        );
        store.open.store(true, SeqCst);
        assert_eq!(configured.push(&push).expect("delivered").devices(), 0);
        let answered = asked();
        assert_eq!(configured.push(&push).expect("kept").devices(), 0);
        assert_eq!(asked(), answered, "the answer is kept");
    }
}
