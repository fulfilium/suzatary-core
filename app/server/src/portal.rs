//! What the Android portal reads from the box it is pointed at, before it opens the app.

use suzatary_base::sender::Sender;
use suzatary_io_sources::notify::FCM;
use suzatary_services::plugin::Manifest;

use suzatary_api::wire::{PortalPayload, PortalPush};

/// The box's answer to a portal at pairing: how the box wakes the phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Portal {
    /// The box wakes no phone through Firebase, so the portal registers for no push.
    Quiet,
    /// The box wakes phones through Firebase, and the portal registers with this sender.
    Fcm(Sender),
}

impl Portal {
    /// The answer for a box whose `plugins` hold the sink `fcm` and that declares `sender`: a
    /// sender the box does not push as is no answer, since a phone registered with it is never
    /// woken.
    #[must_use]
    pub fn of(plugins: &[Manifest], sender: Option<Sender>) -> Self {
        let pushes = plugins.iter().any(|plugin| plugin.name().as_str() == FCM);
        match sender {
            Some(sender) if pushes => Self::Fcm(sender),
            Some(_) | None => Self::Quiet,
        }
    }
}

impl From<&Portal> for PortalPayload {
    fn from(portal: &Portal) -> Self {
        let push = match portal {
            Portal::Quiet => PortalPush::None,
            Portal::Fcm(sender) => PortalPush::Fcm {
                sender: sender.as_str().to_owned(),
            },
        };
        Self { push }
    }
}

#[cfg(test)]
mod tests {
    use super::Portal;
    use suzatary_api::wire::PortalPayload;
    use suzatary_base::sender::Sender;
    use suzatary_services::plugin::Manifest;

    /// A phone keeps an installed APK for months, so the portal's JSON moves with `Pairing.java`.
    #[test]
    fn the_portal_answer_is_the_json_the_android_portal_reads() {
        let sender = || Sender::try_from("100000000000".to_owned()).expect("a number");
        let sink = |name| Manifest::of_nothing(name, &[]);
        let fcm = [sink("ntfy"), sink("fcm")];
        let ntfy = [sink("ntfy")];
        for (plugins, sender, json) in [
            (
                &fcm[..],
                Some(sender()),
                serde_json::json!({"push": {"kind": "fcm", "sender": "100000000000"}}),
            ),
            (
                &fcm[..],
                None,
                serde_json::json!({"push": {"kind": "none"}}),
            ),
            (
                &ntfy[..],
                Some(sender()),
                serde_json::json!({"push": {"kind": "none"}}),
            ),
            (
                &[][..],
                Some(sender()),
                serde_json::json!({"push": {"kind": "none"}}),
            ),
        ] {
            let answer = PortalPayload::from(&Portal::of(plugins, sender));
            assert_eq!(serde_json::to_value(&answer).expect("prints"), json);
        }
    }
}
