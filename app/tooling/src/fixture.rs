//! The one stand-in the unit tests of the publication, settings and adoption verbs share: a box
//! that logs every call it gets and answers from what the test says of it.

use crate::Error;
use crate::adopt_signatures::{Fetcher, Said, WRITERS};
use crate::core_settings::{Hub, Token};
use crate::unserved::{Answer, Cache, Reply, StorePath};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::Instant;

#[derive(Default)]
pub(crate) struct Fake {
    pub(crate) name: String,
    log: Mutex<Vec<String>>,
    /// A cache's answer about a path, by its hash digits; a hub's or a binary's answer to a call,
    /// by words the call holds. What is not said is absent, or empty.
    pub(crate) says: BTreeMap<String, String>,
    /// The units that are running, and those that never start.
    pub(crate) running: BTreeSet<String>,
    pub(crate) wont_start: BTreeSet<String>,
    /// Verbs whose status is a failure.
    pub(crate) fails: BTreeSet<String>,
    pub(crate) root: Option<String>,
}

impl Fake {
    pub(crate) fn named(name: &str) -> Fake {
        Fake {
            name: name.to_owned(),
            ..Fake::default()
        }
    }

    /// A fetcher whose writers are running.
    pub(crate) fn fetcher() -> Fake {
        Fake {
            running: WRITERS.map(str::to_owned).into(),
            ..Fake::default()
        }
    }

    pub(crate) fn logged(&self) -> Vec<String> {
        self.log.lock().expect("a log").clone()
    }

    fn note(&self, text: String) {
        self.log.lock().expect("a log").push(text);
    }

    fn said(&self, call: &str) -> String {
        self.says
            .iter()
            .find(|(words, _)| call.contains(words.as_str()))
            .map_or_else(String::new, |(_, said)| said.clone())
    }
}

/// A store path whose hash is `n` in 32 digits.
pub(crate) fn path(n: u32, name: &str) -> StorePath {
    StorePath::parse(&format!("/nix/store/{n:032}-{name}")).expect("a store path")
}

impl Cache for Fake {
    fn name(&self) -> &str {
        &self.name
    }

    fn ask(&self, path: &StorePath, _: Instant) -> Answer {
        self.note(format!("{} asked {path:?}", self.name));
        match self.said(&format!("{path:?}")).as_str() {
            "held" => Answer::Held,
            "unknown" => Answer::Unknown(Some(Reply::Status(503))),
            _ => Answer::Absent,
        }
    }
}

impl Hub for Fake {
    fn read(&mut self, args: &[&str]) -> Result<String, Error> {
        let call = args.join(" ");
        self.note(format!("read {call}"));
        Ok(self.said(&call))
    }

    fn write(&mut self, args: &[&str], body: Option<&Value>) -> Result<(), Error> {
        let body = body.map_or_else(String::new, |body| format!(" {body}"));
        self.note(format!("write {}{body}", args.join(" ")));
        Ok(())
    }

    fn set_secret(
        &mut self,
        _: &str,
        environment: &str,
        name: &str,
        value: &mut dyn FnMut() -> Result<Token, Error>,
    ) -> Result<(), Error> {
        value()?;
        self.note(format!("secret {name} in {environment}"));
        Ok(())
    }
}

impl Fetcher for Fake {
    fn app(&mut self, args: &[&str]) -> Result<Said, Error> {
        let call = args.join(" ");
        self.note(format!("app {call}"));
        let ok = !self.fails.contains(&call);
        let text = match call.as_str() {
            "device init" => format!("root {}\n", "9".repeat(64)),
            "instance get signatures.root" => self.root.clone().unwrap_or_default(),
            _ => self.said(&call),
        };
        if let Some(root) = call.strip_prefix("instance set signatures.root ") {
            self.root = Some(root.to_owned());
        }
        let ok = ok && !(call == "instance get signatures.root" && self.root.is_none());
        Ok(Said {
            ok,
            text,
            errors: String::new(),
        })
    }

    fn units(&mut self, verb: &str, units: &[&str]) -> Result<(), Error> {
        self.note(format!("systemctl {verb} {}", units.join(" ")));
        for unit in units {
            match verb {
                "stop" => self.running.remove(*unit),
                _ if self.wont_start.contains(*unit) => false,
                _ => self.running.insert((*unit).to_owned()),
            };
        }
        Ok(())
    }

    fn active(&mut self, unit: &str) -> Result<bool, Error> {
        Ok(self.running.contains(unit))
    }

    fn commit_instance(&mut self, message: &str) -> Result<(), Error> {
        self.note(format!("commit {message}"));
        Ok(())
    }

    fn pause(&mut self) {}
}
