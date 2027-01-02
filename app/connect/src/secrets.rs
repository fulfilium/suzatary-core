//! Where a secret stands, never what it is: the only answer this crate can see is a
//! [`SecretState`].

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::settings::{Settable, Writes};
use suzatary_base::capability::Secret;
use suzatary_mail::mail::account::{MailAccount, Sync};
use suzatary_mail::mail::slot::Slot;

/// One account's OAuth consents: a plugin's IMAP, SMTP and calendar grants sit in separate
/// slots, so a leaked IMAP token cannot send and neither mail token reaches a calendar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MailGrants {
    /// The slots whose consent the account holds.
    pub slots: BTreeSet<Slot>,
    /// The one grant an authorization code gives, which no slot names.
    pub account: CodeGrant,
}

/// An authorization-code grant of an account, and the client it signs in as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodeGrant {
    /// Whether the grant holds a value.
    pub held: bool,
    /// Where the client stands, both of its secrets.
    pub client: SecretState,
}

impl MailGrants {
    /// Whether the account holds `slot`'s consent.
    #[must_use]
    pub fn holds(&self, slot: Slot) -> bool {
        self.slots.contains(&slot)
    }
}

/// Where one mail account's credential lives, so an account whose grant this box does not hold is
/// never shown as broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename = "MailCredentialRow")]
pub enum MailCredential {
    /// Proton through the local Bridge, which keeps its own credential.
    Bridge,
    /// A mail plugin, whose grants its `[[plugins]]` table declares.
    Plugin,
}

impl MailCredential {
    #[must_use]
    pub fn of(account: &MailAccount) -> Self {
        match &account.sync {
            Sync::Proton(_) => MailCredential::Bridge,
            Sync::Plugin(_) => MailCredential::Plugin,
        }
    }
}

/// Where a secret stands, with the value dropped.
///
/// A locked store is not an unset name: reading it as unset asks the owner to set a secret again.
/// A store that cannot be run is not locked either: unlocking it mends nothing.
/// The order `Missing < Failed < Locked < Set` makes [`SecretState::and`] the meet.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, serde::Serialize, ts_rs::TS,
)]
#[serde(rename_all = "lowercase")]
pub enum SecretState {
    #[default]
    Missing,
    /// The store could not be run, or answered with something that is not a value.
    Failed,
    Locked,
    Set,
}

impl SecretState {
    /// "Every one is set": the meet, whose unit is [`SecretState::Set`].
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        self.min(other)
    }

    #[must_use]
    pub fn all(states: impl IntoIterator<Item = Self>) -> Self {
        states.into_iter().fold(Self::Set, Self::and)
    }

    #[must_use]
    pub fn is_set(self) -> bool {
        self == Self::Set
    }
}

/// The store is locked: an answer about the store, never about a name, and it costs a timeout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Locked;

/// What the store answered for one name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Missing,
    Failed,
    Set,
}

impl Answer {
    pub fn of(state: SecretState) -> Result<Self, Locked> {
        match state {
            SecretState::Locked => Err(Locked),
            SecretState::Missing => Ok(Answer::Missing),
            SecretState::Failed => Ok(Answer::Failed),
            SecretState::Set => Ok(Answer::Set),
        }
    }
}

impl From<Answer> for SecretState {
    fn from(answer: Answer) -> Self {
        match answer {
            Answer::Missing => SecretState::Missing,
            Answer::Failed => SecretState::Failed,
            Answer::Set => SecretState::Set,
        }
    }
}

/// Every declared name's answer at one reading, or [`Locked`]; read once per request, so a locked
/// store costs one timeout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot(Result<BTreeMap<Settable, Answer>, Locked>);

impl Snapshot {
    #[must_use]
    pub fn read(secrets: &dyn Secrets, names: impl IntoIterator<Item = Settable>) -> Self {
        secrets.snapshot(&names.into_iter().collect::<Vec<_>>())
    }

    /// Asks for each name once and stops at the first locked answer, so a locked store costs one
    /// timeout.
    #[must_use]
    pub fn each(secrets: &(impl Secrets + ?Sized), names: &[Settable]) -> Self {
        Self::stood(names, |name| secrets.secret_state(name))
    }

    fn stood(names: &[Settable], stood: impl Fn(&Settable) -> SecretState) -> Self {
        Self(
            names
                .iter()
                .map(|name| Ok((name.clone(), Answer::of(stood(name))?)))
                .collect(),
        )
    }

    #[must_use]
    pub fn of(answers: Result<BTreeMap<Settable, Answer>, Locked>) -> Self {
        Self(answers)
    }

    pub fn answers(&self) -> Result<&BTreeMap<Settable, Answer>, Locked> {
        self.0.as_ref().map_err(|locked| *locked)
    }

    /// A name the reading did not ask reads as missing.
    #[must_use]
    pub fn state(&self, name: &Settable) -> SecretState {
        match &self.0 {
            Ok(answers) => answers
                .get(name)
                .map_or(SecretState::Missing, |answer| (*answer).into()),
            Err(Locked) => SecretState::Locked,
        }
    }
}

/// The state of this deployment's secrets, never their values.
pub trait Secrets: std::marker::Sync {
    fn secret_state(&self, settable: &Settable) -> SecretState;

    /// A store may answer in fewer questions than [`Snapshot::each`], with the same reading.
    fn snapshot(&self, names: &[Settable]) -> Snapshot {
        Snapshot::each(self, names)
    }

    /// This box's OAuth slots for this account, read only through [`MailCredential::of`].
    fn mail_grants(&self, account: &MailAccount) -> MailGrants;
}

/// The answers a secret store gave since it last changed, each by its question. A question saves
/// into the table it began with and [`SecretAnswers::forget`] puts a new one in its place, so an
/// answer asked for before a change and saved after it lands where no later question reads.
#[derive(Debug, Default)]
pub struct SecretAnswers(Mutex<Arc<Mutex<Given>>>);

#[derive(Debug, Default)]
struct Given {
    states: BTreeMap<String, SecretState>,
    grants: BTreeMap<String, MailGrants>,
}

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl SecretAnswers {
    pub fn forget(&self) {
        *held(&self.0) = Arc::default();
    }

    fn given(&self) -> Arc<Mutex<Given>> {
        Arc::clone(&held(&self.0))
    }

    /// The store is asked with no lock held, so a slow question blocks no other reader.
    fn answer<V: Clone>(
        &self,
        table: impl Fn(&mut Given) -> &mut BTreeMap<String, V>,
        key: &str,
        ask: impl FnOnce() -> V,
    ) -> V {
        let given = self.given();
        if let Some(answer) = table(&mut held(&given)).get(key) {
            return answer.clone();
        }
        let answer = ask();
        table(&mut held(&given)).insert(key.to_owned(), answer.clone());
        answer
    }
}

/// `store` read through `answers`.
pub struct Remembering<'a> {
    pub store: &'a dyn Secrets,
    pub answers: &'a SecretAnswers,
}

impl Secrets for Remembering<'_> {
    fn secret_state(&self, settable: &Settable) -> SecretState {
        self.answers.answer(
            |given| &mut given.states,
            settable.name(),
            || self.store.secret_state(settable),
        )
    }

    /// A locked store is kept as locked for each name it was asked.
    fn snapshot(&self, names: &[Settable]) -> Snapshot {
        let given = self.answers.given();
        let before = held(&given).states.clone();
        let asking: Vec<Settable> = names
            .iter()
            .filter(|name| !before.contains_key(name.name()))
            .cloned()
            .collect();
        let read = self.store.snapshot(&asking);
        held(&given).states.extend(
            asking
                .iter()
                .map(|name| (name.name().to_owned(), read.state(name))),
        );
        Snapshot::stood(names, |name| {
            before
                .get(name.name())
                .copied()
                .unwrap_or_else(|| read.state(name))
        })
    }

    fn mail_grants(&self, account: &MailAccount) -> MailGrants {
        self.answers.answer(
            |given| &mut given.grants,
            &format!(
                "{} {}",
                account.email,
                account.plugin().map_or("", |by| by.plugin.as_str())
            ),
            || self.store.mail_grants(account),
        )
    }
}

/// `store` written so that `answers` forgets after every write, a refused one too: a store that
/// did not answer in time may still have changed.
pub struct Forgetting<'a> {
    pub store: &'a dyn Writes,
    pub answers: &'a SecretAnswers,
}

impl Writes for Forgetting<'_> {
    fn write_secret(&self, name: &Settable, value: &Secret) -> Result<(), String> {
        let written = self.store.write_secret(name, value);
        self.answers.forget();
        written
    }

    fn clear_secret(&self, name: &Settable) -> Result<(), String> {
        let cleared = self.store.clear_secret(name);
        self.answers.forget();
        cleared
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::SecretState::{Failed, Locked, Missing, Set};
    use crate::settings::{MODEL_TOKEN, Settables};
    use proptest::prelude::*;
    use std::sync::mpsc::{Receiver, Sender, channel};

    const ALL: [SecretState; 4] = [Missing, Failed, Locked, Set];

    #[test]
    fn and_is_a_meet_with_set_its_unit_and_a_locked_store_is_never_set() {
        for a in ALL {
            assert_eq!(a.and(Set), a);
            assert_eq!(a.and(a), a);
            for b in ALL {
                assert_eq!(a.and(b), b.and(a));
                for c in ALL {
                    assert_eq!(a.and(b).and(c), a.and(b.and(c)));
                }
            }
        }
        assert_eq!(SecretState::all([]), Set);
        assert_eq!(SecretState::all([Set, Locked, Missing]), Missing);
        assert_eq!(SecretState::all([Set, Locked]), Locked);
        assert!(!Locked.is_set());
    }

    #[derive(Debug, Clone, Copy)]
    enum Question {
        State,
        Snapshot,
        Grants,
    }

    #[derive(Debug, Clone, Copy)]
    enum Write {
        Set,
        Clear,
    }

    #[derive(Debug, Clone, Copy)]
    enum Does {
        Ask(Question),
        Write(Write),
    }

    /// One step of a script: a call begins and runs until it reaches the store, or a call that
    /// waits there goes on, to act or to return.
    #[derive(Debug, Clone)]
    enum Step {
        Begin(Does),
        GoOn(prop::sample::Index),
    }

    fn script() -> impl Strategy<Value = Vec<Step>> {
        let does = prop_oneof![
            3 => prop_oneof![
                Just(Question::State),
                Just(Question::Snapshot),
                Just(Question::Grants),
            ]
            .prop_map(Does::Ask),
            2 => prop_oneof![Just(Write::Set), Just(Write::Clear)].prop_map(Does::Write),
        ];
        let step = prop_oneof![
            2 => does.prop_map(Step::Begin),
            3 => any::<prop::sample::Index>().prop_map(Step::GoOn),
        ];
        prop::collection::vec(step, 1..24)
    }

    /// The store and what was written to it: a write is counted when it begins and when it ends.
    #[derive(Default)]
    struct World {
        set: Mutex<bool>,
        begun: Mutex<usize>,
        ended: Mutex<usize>,
        answers: SecretAnswers,
    }

    /// The store as one call reaches it: the call waits for the script before and after it acts.
    struct Reached<'a> {
        world: &'a World,
        waits: Sender<()>,
        told: Mutex<Receiver<()>>,
    }

    impl Reached<'_> {
        fn wait(&self) {
            self.waits.send(()).expect("the script listens");
            held(&self.told).recv().expect("the script ends each call");
        }

        fn around<T>(&self, act: impl FnOnce() -> T) -> T {
            self.wait();
            let done = act();
            self.wait();
            done
        }

        fn state(&self) -> SecretState {
            self.around(|| self.world.stands())
        }

        fn puts(&self, set: bool) {
            self.around(|| *held(&self.world.set) = set);
        }
    }

    /// A call on its own thread, which runs only between two of its waits.
    struct Running {
        tell: Sender<()>,
        waits: Receiver<()>,
    }

    impl Running {
        /// The call, unless it returned.
        fn until_it_waits(self) -> Option<Self> {
            self.waits.recv().is_ok().then_some(self)
        }

        fn goes_on(self) -> Option<Self> {
            self.tell.send(()).expect("the call waits");
            self.until_it_waits()
        }
    }

    impl Secrets for Reached<'_> {
        fn secret_state(&self, _: &Settable) -> SecretState {
            self.state()
        }

        fn mail_grants(&self, _: &MailAccount) -> MailGrants {
            granted(self.state())
        }
    }

    impl Writes for Reached<'_> {
        fn write_secret(&self, _: &Settable, _: &Secret) -> Result<(), String> {
            self.puts(true);
            Ok(())
        }

        fn clear_secret(&self, _: &Settable) -> Result<(), String> {
            self.puts(false);
            Ok(())
        }
    }

    fn granted(client: SecretState) -> MailGrants {
        MailGrants {
            slots: BTreeSet::new(),
            account: CodeGrant {
                held: client.is_set(),
                client,
            },
        }
    }

    fn name() -> Settable {
        Settables::derive(MODEL_TOKEN, None, &[])
            .model()
            .expect("the model's token is declared")
    }

    fn account() -> MailAccount {
        toml::from_str(
            "email = \"ada@example.test\"\nsubdir = \"ada\"\nsync = \"plugin\"\n\
             plugin = \"table\"\ninbox_folders = [\"INBOX\"]",
        )
        .expect("an account")
    }

    impl World {
        fn stands(&self) -> SecretState {
            if *held(&self.set) { Set } else { Missing }
        }

        fn writes(&self) -> (usize, usize) {
            (*held(&self.begun), *held(&self.ended))
        }

        /// Plays the script, then lets each call that still waits return.
        fn play(&self, script: &[Step]) {
            std::thread::scope(|scope| {
                let mut waiting: Vec<Running> = Vec::new();
                for step in script {
                    let went = match step {
                        Step::Begin(does) => {
                            let (waits, seen) = channel();
                            let (tell, told) = channel();
                            scope.spawn(move || {
                                self.call(
                                    *does,
                                    &Reached {
                                        world: self,
                                        waits,
                                        told: Mutex::new(told),
                                    },
                                );
                            });
                            Running { tell, waits: seen }.until_it_waits()
                        }
                        Step::GoOn(_) if waiting.is_empty() => None,
                        Step::GoOn(which) => {
                            let which = which.index(waiting.len());
                            waiting.swap_remove(which).goes_on()
                        }
                    };
                    waiting.extend(went);
                }
                for running in waiting {
                    let mut running = Some(running);
                    while let Some(waits) = running {
                        running = waits.goes_on();
                    }
                }
            });
        }

        fn call(&self, does: Does, store: &Reached<'_>) {
            match does {
                Does::Ask(question) => self.ask(store, question),
                Does::Write(write) => {
                    *held(&self.begun) += 1;
                    let writer = Forgetting {
                        store,
                        answers: &self.answers,
                    };
                    match write {
                        Write::Set => writer.write_secret(&name(), &Secret::new("v")),
                        Write::Clear => writer.clear_secret(&name()),
                    }
                    .expect("this store refuses nothing");
                    *held(&self.ended) += 1;
                }
            }
        }

        fn ask(&self, store: &Reached<'_>, question: Question) {
            let (begun, ended) = self.writes();
            let secrets = Remembering {
                store,
                answers: &self.answers,
            };
            let read = match question {
                Question::State => secrets.secret_state(&name()),
                Question::Snapshot => secrets.snapshot(&[name()]).state(&name()),
                Question::Grants => secrets.mail_grants(&account()).account.client,
            };
            if begun == ended && self.writes() == (begun, ended) {
                assert_eq!(read, self.stands(), "{question:?}");
            }
        }
    }

    proptest! {
        /// Law (what a page says of a secret, and which cards are filed, rest on it): a question
        /// that no write overlaps answers what the store holds, in whatever order the calls
        /// around it begin, act and return.
        #[test]
        fn a_question_no_write_overlaps_answers_what_the_store_holds(script in script()) {
            let world = World::default();
            world.play(&script);
            world.play(
                &[Question::State, Question::Snapshot, Question::Grants]
                    .map(|question| Step::Begin(Does::Ask(question))),
            );
        }
    }
}
