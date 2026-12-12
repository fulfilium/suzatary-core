use serde_json::Value;

use crate::agent::reads;
use crate::secretary::{Call, SecretarySurface};
use crate::verb::{NoArgs, Verb};
use suzatary_base::refusal::Refusal;
use suzatary_connect::secrets::{Answer, Snapshot};
use suzatary_connect::settings::Settables;

/// The manuals and the vocabularies, first.
pub struct Context;

/// Every declared secret that is missing, and every one the store failed on, names only, or
/// `""` when all are set; when the store is locked, that, since then no name is known to be unset.
fn missing_secrets(snapshot: &Snapshot, settables: &Settables) -> String {
    let Ok(answers) = snapshot.answers() else {
        return "the secret store is locked, so no declared secret could be read".to_owned();
    };
    let named = |wanted: Answer| -> Vec<String> {
        settables
            .iter()
            .filter(|settable| answers.get(settable) == Some(&wanted))
            .map(|settable| settable.name().to_owned())
            .collect()
    };
    [
        ("declared but unset", named(Answer::Missing)),
        ("the secret store could not read", named(Answer::Failed)),
    ]
    .into_iter()
    .filter(|(_, names)| !names.is_empty())
    .map(|(what, names)| format!("{what}: {}", names.join(", ")))
    .collect::<Vec<_>>()
    .join("; ")
}

impl Verb for Context {
    type Surface = SecretarySurface;
    type Args = NoArgs;
    type Answer = Value;
    const NAME: &'static str = "context";
    const DESCRIPTION: &'static str = "Read this first. The operator's manual and the exact vocabularies the \
        authoring verbs accept; `recall`, `calendar` and the other reads answer the \
        rest on demand. Your OWN \
        manual (SECRETARY.md) is already your system prompt on every turn and is \
        not repeated here.";

    fn run(call: &Call<'_>, _: NoArgs) -> Result<Value, Refusal> {
        // `declared_secrets` is here only, since the agent must never learn what is missing; the
        // calendar is `calendar`'s to answer, on demand.
        let groups = reads::open_groups(&call.caps.agent(), call.chain)?;
        let mut answer = reads::manual(call.caps.manuals, call.deployment, &groups);
        if let Some(object) = answer.as_object_mut() {
            object.insert(
                "declared_secrets".to_owned(),
                Value::String(missing_secrets(
                    &Snapshot::read(call.caps.secrets, call.settables.iter()),
                    call.settables,
                )),
            );
        }
        Ok(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use suzatary_connect::secrets::{SecretState, Secrets};

    /// A fake that answers `secret_state` from a fixed set; a name it does not hold is
    /// `locked` when listed so, else missing.
    struct FakeSecrets {
        resolves: std::collections::BTreeSet<&'static str>,
        locked: std::collections::BTreeSet<&'static str>,
        failed: std::collections::BTreeSet<&'static str>,
        asked: AtomicUsize,
    }

    impl FakeSecrets {
        fn new(resolves: &[&'static str], locked: &[&'static str]) -> Self {
            Self {
                resolves: resolves.iter().copied().collect(),
                locked: locked.iter().copied().collect(),
                failed: std::collections::BTreeSet::new(),
                asked: AtomicUsize::new(0),
            }
        }

        fn missing(&self) -> String {
            missing_secrets(&Snapshot::read(self, declared().iter()), &declared())
        }
    }

    impl Secrets for FakeSecrets {
        fn secret_state(&self, settable: &suzatary_connect::settings::Settable) -> SecretState {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if self.resolves.contains(settable.name()) {
                SecretState::Set
            } else if self.locked.contains(settable.name()) {
                SecretState::Locked
            } else if self.failed.contains(settable.name()) {
                SecretState::Failed
            } else {
                SecretState::Missing
            }
        }
        fn mail_grants(
            &self,
            _account: &suzatary_mail::mail::account::MailAccount,
        ) -> suzatary_connect::secrets::MailGrants {
            suzatary_connect::secrets::MailGrants::default()
        }

        fn google_grant(
            &self,
            _: &suzatary_mail::mail::address::EmailAddress,
        ) -> suzatary_google::google::Held {
            suzatary_google::google::Held::NotSignedIn
        }
    }

    fn declared() -> Settables {
        Settables::derive(
            suzatary_connect::settings::MODEL_TOKEN,
            None,
            &[suzatary_services::plugin::Manifest::of_nothing(
                "fcm",
                &["PLUGIN_FCM_GOOGLE"],
            )],
        )
    }

    /// A locked store names no secret unset and is asked once, not once per name and state; a
    /// value the store could not read is that name's, and the others are named as they stand.
    #[test]
    fn a_locked_store_is_asked_once_and_a_failed_name_is_named_apart() {
        let caps = FakeSecrets::new(
            &[],
            &[suzatary_connect::settings::MODEL_TOKEN, "PLUGIN_FCM_GOOGLE"],
        );
        assert_eq!(
            caps.missing(),
            "the secret store is locked, so no declared secret could be read"
        );
        assert_eq!(caps.asked.load(Ordering::SeqCst), 1);

        let mut caps = FakeSecrets::new(&[], &[]);
        caps.failed.insert("PLUGIN_FCM_GOOGLE");
        assert_eq!(
            caps.missing(),
            "declared but unset: MODEL_TOKEN; \
             the secret store could not read: PLUGIN_FCM_GOOGLE"
        );
    }
}
