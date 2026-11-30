//! What a post's answer that is no receipt means, as the store library reads its status.

use suzatary_store::receipt::Unreceipted;
use suzatary_store::replica::writes;
use wasm_bindgen::prelude::*;

use crate::refused;

/// `Unanswered`, `Outdated`, `Later` or `Refused`: what an answer of HTTP `status` (`undefined`:
/// no HTTP answer at all) means for the post it answers.
#[wasm_bindgen]
#[must_use]
pub fn unreceipted(status: Option<u16>) -> String {
    match Unreceipted::of(status) {
        Unreceipted::Unanswered => "Unanswered",
        Unreceipted::Outdated => "Outdated",
        Unreceipted::Later => "Later",
        Unreceipted::Refused => "Refused",
    }
    .to_owned()
}

/// `writes::due` over the instants `dated` (ISO, naive UTC), with `ahead` the seconds this
/// device's clock reads ahead of the box's (`undefined` for none heard) and `now` this device's
/// clock in milliseconds; the instant in milliseconds, or `undefined` for never.
pub(crate) fn due<'a>(
    dated: impl IntoIterator<Item = &'a str>,
    ahead: Option<f64>,
    now: f64,
) -> Result<Option<f64>, JsError> {
    let dated = dated
        .into_iter()
        .map(|at| {
            prodrome_wasm_exports::wire::parse_instant("at", at)
                .map(|at| at.and_utc().timestamp_millis())
                .map_err(refused)
        })
        .collect::<Result<Vec<_>, _>>()?;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a skew in seconds and a clock in milliseconds, each far inside i64"
    )]
    let (ahead, now) = (
        (ahead.unwrap_or(0.0) * 1000.0).round() as i64,
        now.round() as i64,
    );
    #[expect(
        clippy::cast_precision_loss,
        reason = "an instant in milliseconds, exact below 2^53"
    )]
    Ok(writes::due(dated, ahead, now).map(|on| on as f64))
}

#[cfg(test)]
mod tests {
    /// A line's instant is naive UTC, as its node spells it, whatever this device's zone.
    #[test]
    fn a_line_s_instant_is_read_as_utc() {
        let now = 1_763_632_800_000.0; // 2025-11-20T10:00:00Z
        let dated = [
            "2025-11-20T10:10:00",
            "2025-11-20T10:20:00",
            "2025-11-20T09:00:00",
        ];
        for ahead in [None, Some(0.0), Some(90.0), Some(-90.0)] {
            let at = 1_763_633_400_000.0 + ahead.unwrap_or(0.0) * 1000.0;
            assert_eq!(
                super::due(dated, ahead, now).ok(),
                Some(Some(at)),
                "{ahead:?}"
            );
        }
        assert_eq!(
            super::due(["2025-11-20T09:00:00"], Some(0.0), now).ok(),
            Some(None)
        );
    }
}
