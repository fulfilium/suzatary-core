//! The weather feed: one GET for the forecast city (`[persona]`'s). Its answers are learned into
//! the weather store, and the briefing reads them from there.

use std::time::Duration;

use suzatary_services::weather::WeatherError;

use suzatary_io_access::http::{Http, Req};

/// The forecast's service: it is asked for one city by name, and told nothing else.
pub const FEED: &str = "https://wttr.in";

/// The full forecast (`format=j1`); only spaces are escaped in `city`.
fn url(city: &str) -> String {
    format!("{FEED}/{}?format=j1", city.replace(' ', "%20"))
}

/// Today's forecast for `city`.
pub fn fetch(
    http: &dyn Http,
    city: &str,
    timeout: Duration,
) -> Result<serde_json::Value, WeatherError> {
    // wttr.in answers a browser with terminal art and curl with JSON.
    let resp = http
        .send(
            Req::get(url(city))
                .header("User-Agent", "curl/8")
                .timeout(timeout),
        )
        .map_err(|failed| WeatherError::Unreachable(failed.to_string()))?;
    if !resp.ok() {
        return Err(WeatherError::Unreachable(format!(
            "the feed answered HTTP {}",
            resp.status
        )));
    }
    serde_json::from_slice(&resp.body)
        .map_err(|failed| WeatherError::Unreachable(format!("the feed was not JSON: {failed}")))
}
