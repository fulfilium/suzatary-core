//! What a device's report means to the box: two facts about one device, each with its own
//! reading. What it holds is one result for the source `device:<key>`, whose words the box
//! builds from classes, store names and the core's error text, so they hold no word of an
//! answer. What its phone app said is kept beside that result, so a phone without
//! notifications never reads as one that holds answers.

use suzatary_base::page_build::PageBuild;
use suzatary_cards::wire::cards::{PhoneApp, Said};
use suzatary_health::health::{Failure, Held, Instant, Outcome};

use crate::wire::{DecidedIn, DeviceReport, InChain, StoreName, UnmadeClass, UnmadeEntry};

impl DeviceReport {
    /// The most unmade decisions a report names.
    pub const MOST_UNMADE: usize = 8;
    /// The most characters of an error, the core's or Google's, a report carries.
    pub const MOST_ERROR: usize = 300;
    /// The most characters of an app's version.
    pub const MOST_VERSION: usize = 40;
    /// The characters of a token's sha256 in hex.
    pub const MOST_DIGEST: usize = 64;
}

/// A report read once: the result it joins to the device's register, the words it says, and
/// what its phone app said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reported {
    pub build: PageBuild,
    pub outcome: Outcome,
    pub words: String,
    pub app: PhoneApp,
}

/// An unmade entry whose instant was read.
struct Entry<'a> {
    entry: &'a UnmadeEntry,
    since: Instant,
}

impl Reported {
    /// Reads `report`; the refusal says which field was wrong.
    pub fn of(report: &DeviceReport) -> Result<Self, String> {
        instant("at", &report.at)?;
        let build = PageBuild::new(report.build.as_str())?;
        bounded(&report.app)?;
        if report.unmade.len() > DeviceReport::MOST_UNMADE {
            return Err(format!(
                "unmade: at most {} entries, got {}",
                DeviceReport::MOST_UNMADE,
                report.unmade.len()
            ));
        }
        let unmade = report
            .unmade
            .iter()
            .map(|entry| {
                at_most("unmade error", &entry.error, DeviceReport::MOST_ERROR)?;
                Ok(Entry {
                    entry,
                    since: instant("unmade since", &entry.since)?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let held = &report.holding;
        let unsent = held.kept + held.spelled + held.signed;
        let (worst, said) = match unmade.first() {
            Some(first) => (
                if unmade
                    .iter()
                    .any(|entry| entry.entry.class == UnmadeClass::Spelling)
                {
                    Held::Spelling
                } else {
                    Held::Unmade
                },
                format!(
                    "{} it could not make, the oldest since {} UTC: {}: {}",
                    answers(held.unmade.max(1)),
                    suzatary_base::day::instant_text(first.since),
                    store(&first.entry.store),
                    first.entry.error
                ),
            ),
            None if held.unmade > 0 => (
                Held::Unmade,
                format!("{} it could not make", answers(held.unmade)),
            ),
            None if unsent > 0 => (
                Held::Unsent,
                format!("{} kept here and not handed over", answers(unsent)),
            ),
            None => {
                return Ok(Self {
                    build,
                    outcome: Outcome::Succeeded,
                    words: String::new(),
                    app: report.app.clone(),
                });
            }
        };
        Ok(Self {
            outcome: Outcome::Failed(Failure::Held { what: worst }),
            words: format!("build {}: {said}", build.as_str()),
            build,
            app: report.app.clone(),
        })
    }
}

fn at_most(field: &str, text: &str, most: usize) -> Result<(), String> {
    if text.chars().count() > most {
        return Err(format!("{field}: at most {most} characters"));
    }
    Ok(())
}

/// Each text the app said stays under its stated length.
fn bounded(app: &PhoneApp) -> Result<(), String> {
    match app {
        PhoneApp::Browser | PhoneApp::Unheard | PhoneApp::Outdated => Ok(()),
        PhoneApp::Spoke { version, said } => {
            if let Some(version) = version {
                at_most("app version", version, DeviceReport::MOST_VERSION)?;
            }
            match said {
                Said::Refused | Said::Awaited => Ok(()),
                Said::Denied { e } => at_most("app error", e, DeviceReport::MOST_ERROR),
                Said::Holding { digest } => {
                    at_most("app digest", digest, DeviceReport::MOST_DIGEST)
                }
            }
        }
    }
}

fn answers(n: u32) -> String {
    format!(
        "{n} {}",
        suzatary_base::spelling::plural(n, "answer", "answers")
    )
}

fn store(of: &DecidedIn) -> &str {
    match of {
        DecidedIn::Store(StoreName::Inbox) => "the Inbox store",
        DecidedIn::Store(StoreName::Lines) => "the lines store",
        DecidedIn::Store(StoreName::Topics) => "the topics store",
        DecidedIn::Store(StoreName::TopicAliases) => "the topic aliases store",
        DecidedIn::Store(StoreName::Asks) => "the asks store",
        DecidedIn::Chain(InChain { chain }) => suzatary_base::chains::spoken(chain.as_str()),
    }
}

fn instant(field: &str, text: &str) -> Result<Instant, String> {
    text.parse::<Instant>()
        .map_err(|failed| format!("{field}: not an instant: {failed}"))
}
