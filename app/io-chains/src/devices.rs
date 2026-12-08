//! The phones that asked to be woken: one `<actor>.tsv` per actor of `platform`, `token`,
//! `registered-at`, `key` lines. A ragged line is dropped, costing one phone a re-registration.

use std::path::PathBuf;

use prodrome_data::instant::{datetime_of, instant_of, iso, parse_iso};
use suzatary_signatures::devices::Device;

use crate::lines::{Codec, Layout, Lines};

pub type Devices = Lines<String, Device>;

impl Devices {
    #[must_use]
    pub fn open(dir: PathBuf) -> Self {
        Lines::new(dir, &LAYOUT, &CODEC)
    }
}

/// The migration to keyed registrations: drop and count every line naming no key. Delete it once
/// run.
pub fn drop_unkeyed(dir: &std::path::Path) -> std::io::Result<usize> {
    let mut dropped = 0;
    let Some(entries) = suzatary_os::present::Present::present(std::fs::read_dir(dir))? else {
        return Ok(0);
    };
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_none_or(|extension| extension != "tsv") {
            continue;
        }
        let text = std::fs::read_to_string(&path)?;
        let kept: Vec<&str> = text
            .lines()
            .filter(|line| line.split('\t').count() == 4)
            .collect();
        dropped += text.lines().count() - kept.len();
        let mut rewritten = kept.join("\n");
        if !rewritten.is_empty() {
            rewritten.push('\n');
        }
        suzatary_os::durable::replace(
            &path,
            rewritten.as_bytes(),
            suzatary_os::durable::Mode::Private,
        )?;
    }
    Ok(dropped)
}

/// An actor's file is named for it through the one door, so a stem is always its own key.
const LAYOUT: Layout<String> = Layout {
    what: "device log",
    store: "device store",
    extension: "tsv",
    stem: |actor| safe_actor(actor),
    key: |stem| Some(stem.to_owned()),
    lock: None,
    durability: crate::lines::Durability::Written,
};

/// A tab-separated line; a tab or newline inside a field would forge the separators.
const CODEC: Codec<Device> = Codec {
    what: "a device",
    print: |device| {
        if [&device.platform, &device.token]
            .iter()
            .any(|field| field.contains(['\t', '\n']))
        {
            return Err("a device token is one line".to_owned());
        }
        Ok(format!(
            "{}\t{}\t{}\t{}",
            device.platform,
            device.token,
            iso(instant_of(device.registered)),
            device.key.as_str()
        ))
    },
    parse: |line| {
        let parts: Vec<&str> = line.split('\t').collect();
        let [platform, token, at, key] = parts.as_slice() else {
            return Ok(None);
        };
        let key = prodrome_data::sign::PublicKey::new(*key).ok();
        Ok(parse_iso(at)
            .ok()
            .and_then(|instant| datetime_of(instant).ok())
            .zip(key)
            .map(|(registered, key)| Device {
                platform: (*platform).to_owned(),
                token: (*token).to_owned(),
                registered,
                key,
            }))
    },
};

fn safe_actor(actor: &str) -> String {
    let mapped: String = actor
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if mapped.is_empty() {
        "_".to_string()
    } else {
        mapped
    }
}

#[cfg(test)]
mod tests {
    use suzatary_base::capability::Datetime;
    use suzatary_signatures::devices::{self, Phones};
    use suzatary_store::store::{Edit, Log as _};

    use super::*;

    fn at(day: u32) -> Datetime {
        Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
    }

    fn register(store: &Devices, actor: &str, platform: &str, token: &str, day: u32) {
        let line = Device {
            platform: platform.to_owned(),
            token: token.to_owned(),
            registered: at(day),
            key: suzatary_connect::cast::keys::secret(suzatary_connect::cast::keys::PHONE).public(),
        };
        store
            .edit(&actor.to_owned(), &mut |_| Ok(Edit::Push(line.clone())))
            .expect("registers");
    }

    fn phones(store: &Devices, actor: &str) -> Vec<Device> {
        Phones::of(&store.lines_if_any(&actor.to_owned()).expect("reads")).0
    }

    #[test]
    fn a_ragged_line_costs_one_device_and_not_the_file() {
        let dir = suzatary_testkit::scratch("devices");
        let store = Devices::open(dir.path().to_path_buf());
        register(&store, "ada", "android", "tok-1", 1);
        let path = store.path(&"ada".to_owned());
        let mut text = std::fs::read_to_string(&path).expect("reads");
        text.push_str("only\ttwo\n");
        text.push_str("android\ttok-2\tnot-a-date\n");
        std::fs::write(&path, text).expect("writes");
        let read = phones(&store, "ada");
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].token, "tok-1");
    }

    /// Law: the migration drops exactly the lines that name no key, says how many, and leaves
    /// every keyed registration readable.
    #[test]
    fn the_migration_drops_the_unkeyed_lines_and_counts_them() {
        let dir = tempfile::tempdir().expect("a scratch dir");
        let store = Devices::open(dir.path().to_path_buf());
        register(&store, "ada", "android", "tok-keyed", 1);
        let path = store.path(&"ada".to_owned());
        let mut text = std::fs::read_to_string(&path).expect("reads");
        text.push_str("android\ttok-old\t2026-09-01T12:00:00\n");
        std::fs::write(&path, text).expect("writes");
        assert_eq!(drop_unkeyed(dir.path()).expect("migrates"), 1);
        assert_eq!(drop_unkeyed(dir.path()).expect("migrates again"), 0);
        let read = phones(&store, "ada");
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].token, "tok-keyed");
    }

    /// Law: a token is one phone. Registered again by the key that holds it, nothing changes; registered
    /// by another key, the later registration replaces the earlier, so revoking the earlier key keeps it.
    #[test]
    fn a_token_registered_again_is_one_phone_held_by_the_latest_key() {
        let dir = suzatary_testkit::scratch("devices");
        let store = Devices::open(dir.path().to_path_buf());
        let ada = prodrome_data::event::Actor::new("ada").expect("an actor");
        let token = devices::PushToken::new("tok-1").expect("a token");
        let key = |seed| suzatary_connect::cast::keys::secret(seed).public();
        let (first, second) = (
            key(suzatary_connect::cast::keys::PHONE),
            key(suzatary_connect::cast::keys::DEDUP),
        );
        let holds = |key: &_| {
            devices::holds(&store, &ada, devices::Platform::Android, &token, key).expect("reads")
        };
        assert!(!holds(&first));
        for day in [1, 2] {
            devices::register(
                &store,
                &ada,
                devices::Platform::Android,
                &token,
                at(day),
                &first,
            )
            .expect("registers");
            assert!(holds(&first));
            assert_eq!(phones(&store, "ada").len(), 1);
        }
        devices::register(
            &store,
            &ada,
            devices::Platform::Android,
            &token,
            at(3),
            &second,
        )
        .expect("registers");
        assert!(holds(&second) && !holds(&first));
        assert_eq!(phones(&store, "ada").len(), 1);
        devices::forget_device(&store, &first).expect("forgets");
        assert!(holds(&second));
    }

    #[test]
    fn a_tab_in_a_token_is_refused() {
        let dir = suzatary_testkit::scratch("devices");
        let store = Devices::open(dir.path().to_path_buf());
        let line = |platform: &str, token: &str| Device {
            platform: platform.to_owned(),
            token: token.to_owned(),
            registered: at(1),
            key: suzatary_connect::cast::keys::secret(suzatary_connect::cast::keys::PHONE).public(),
        };
        for bad in [line("android", "tok\t1"), line("android\t", "tok-1")] {
            assert!(
                store
                    .edit(&"ada".to_owned(), &mut |_| Ok(Edit::Push(bad.clone())))
                    .is_err()
            );
        }
    }

    #[test]
    fn everyone_finds_two_actors_by_their_file_names() {
        let dir = suzatary_testkit::scratch("devices");
        let store = Devices::open(dir.path().to_path_buf());
        register(&store, "ada", "android", "tok-1", 1);
        register(&store, "tri age", "ios", "tok-2", 1);
        let all = devices::everyone(&store).expect("reads");
        assert_eq!(
            all.keys().cloned().collect::<Vec<_>>(),
            vec!["ada".to_owned(), "tri_age".to_owned()]
        );
    }
}
