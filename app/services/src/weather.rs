//! One line of weather for the briefing, pure.
//!
//! A briefing asks whether an umbrella is needed today, a question about the hours still ahead,
//! so [`verdict`] reads the forecast slots. The hour is an argument, resolved in the owner's zone
//! by the caller, because the slots are city-local and the box runs on UTC. `suspect` holds two
//! deliberately loose plausibility thresholds: it catches a broken feed, never a real cold front.

mod effect;
pub use effect::Weather;

/// One forecast slot.
///
/// `precip_mm` is a float because the feed reports tenths of a millimetre the line prints.
#[derive(Debug, Clone, PartialEq)]
pub struct Hour {
    /// 0..=23, local to the place being forecast.
    pub hour: u32,
    /// Degrees Celsius.
    pub temp_c: i32,
    /// Chance of rain, 0..=100.
    pub rain_pct: u32,
    /// Millimetres.
    pub precip_mm: f64,
    /// The feed's own words for the sky.
    pub desc: String,
}

/// The day's verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub(crate) low_c: i32,
    pub(crate) high_c: i32,
    /// Whether to carry one.
    pub umbrella: bool,
    /// The sentence the briefing prints.
    pub line: String,
}

/// Rain chance at or above which the umbrella is worth carrying.
///
/// wttr.in's `chanceofrain` is coarse; 50% is the point where "it'll probably
/// be fine" stops being a defensible thing to tell someone.
const UMBRELLA_PCT: u32 = 50;
/// Below [`UMBRELLA_PCT`] and at or above this, the umbrella is the safe call.
const MAYBE_PCT: u32 = 30;

/// A coastal city does not lose this much between two three-hour slots.
const MAX_SLOT_SWING_C: i32 = 15;
/// Nor swing this much between its daily minimum and maximum.
const MAX_DAILY_SPREAD_C: i32 = 20;

/// The forecast slots still ahead: a past downpour must not drive the verdict, nor an early dry
/// spell hide an evening one. When every slot is behind, the last one stands in.
#[must_use]
pub fn remaining(hours: &[Hour], now_hour: u32) -> Vec<Hour> {
    let ahead: Vec<Hour> = hours
        .iter()
        .filter(|slot| slot.hour >= now_hour)
        .cloned()
        .collect();
    if ahead.is_empty() {
        hours.last().cloned().into_iter().collect()
    } else {
        ahead
    }
}

/// When the wettest hour ahead falls, in the words a person uses.
fn when(peak: &Hour) -> String {
    let part = if peak.hour >= 20 {
        "tonight"
    } else if peak.hour >= 17 {
        "this evening"
    } else if peak.hour >= 12 {
        "this afternoon"
    } else {
        "this morning"
    };
    format!(
        "{}% {part} ({:02}:00, {}mm)",
        peak.rain_pct, peak.hour, peak.precip_mm
    )
}

/// The day summary and the umbrella call, from the hours still ahead; `None` when the feed held
/// no hours at all.
#[must_use]
pub fn verdict(hours: &[Hour], now_hour: u32, low_c: i32, high_c: i32) -> Option<Verdict> {
    let ahead = remaining(hours, now_hour);
    let peak = ahead.iter().max_by(|a, b| {
        (a.rain_pct, a.precip_mm)
            .partial_cmp(&(b.rain_pct, b.precip_mm))
            .unwrap_or(std::cmp::Ordering::Equal)
    })?;
    let temps = format!("{low_c}-{high_c}°C");
    let (umbrella, line) = if peak.rain_pct >= UMBRELLA_PCT {
        (
            true,
            format!("{temps}, rain likely — {}. Take an umbrella.", when(peak)),
        )
    } else if peak.rain_pct >= MAYBE_PCT {
        (
            true,
            format!(
                "{temps}, rain possible — {}. Umbrella is the safe call.",
                when(peak)
            ),
        )
    } else {
        (
            false,
            format!(
                "{temps}, {}, rain chance peaks at {}% — no umbrella needed.",
                ahead[0].desc.to_lowercase(),
                peak.rain_pct
            ),
        )
    };
    Some(Verdict {
        low_c,
        high_c,
        umbrella,
        line,
    })
}

/// Why this payload should not be trusted, or `None` if it looks like weather.
///
/// A reason rather than a refusal, so the briefing still has a line; it judges the data, so the
/// warning covers the whole line, rain included.
#[must_use]
pub(crate) fn suspect(hours: &[Hour], low_c: i32, high_c: i32) -> Option<String> {
    if high_c - low_c > MAX_DAILY_SPREAD_C {
        return Some(format!(
            "daily range {low_c}-{high_c}°C spans {}°C",
            high_c - low_c
        ));
    }
    hours.windows(2).find_map(|pair| {
        let (a, b) = (&pair[0], &pair[1]);
        let swing = (b.temp_c - a.temp_c).abs();
        (swing > MAX_SLOT_SWING_C).then(|| {
            format!(
                "{swing}°C jump between {:02}:00 ({}°C) and {:02}:00 ({}°C)",
                a.hour, a.temp_c, b.hour, b.temp_c
            )
        })
    })
}

/// The one line, with any caveat on the same line because the only consumer reads one line.
#[must_use]
pub fn line(hours: &[Hour], now_hour: u32, low_c: i32, high_c: i32) -> String {
    let Some(verdict) = verdict(hours, now_hour, low_c, high_c) else {
        return "no forecast: the feed named no hours for today.".to_owned();
    };
    match suspect(hours, low_c, high_c) {
        None => verdict.line,
        Some(why) => format!(
            "{}  [UNTRUSTED FEED: {why} — cross-check before reporting]",
            verdict.line
        ),
    }
}

/// The forecast could not be read.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WeatherError {
    /// A stored answer is not the shape the weather schema promises.
    #[error("the forecast could not be read: {0}")]
    Unreadable(&'static str),
    /// A store of answers could not be read.
    #[error("the forecast store could not be read: {0}")]
    Store(String),
}
