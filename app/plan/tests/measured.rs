//! A run writes the level of its reading under the anchors of the reason in force, and writes a
//! reason that keeps those anchors, so the next run reads the same rule.

use proptest::prelude::*;
use suzatary_plan::measured::{Anchors, Reading, Source, calibrate, written};

fn source() -> impl Strategy<Value = Source> {
    prop_oneof![
        Just(Source::MergedPerDay),
        Just(Source::LaunchToMerge),
        Just(Source::MergeToLive),
        Just(Source::NoSendBack),
        Just(Source::RedsFromChange),
    ]
}

proptest! {
    #[test]
    fn a_run_writes_the_calibrated_level_and_keeps_the_anchors(
        r1 in -1.0e6..1.0e6f64,
        r9 in -1.0e6..1.0e6f64,
        reading in -1.0e6..1.0e6f64,
        days in 1u32..400,
        source in source(),
        before in "[a-z ,.]{0,30}",
    ) {
        prop_assume!(Anchors::new(r1, r9).is_ok());
        let anchors = Anchors::new(r1, r9).expect("two different numbers");
        let in_force = format!("{before} {anchors}");
        let reading = Reading::new(reading).expect("finite");
        let wrote = written(reading, days, source, &in_force).expect("anchors in the reason");
        prop_assert_eq!(wrote.level.to_bits(), calibrate(reading, &anchors).to_bits());
        prop_assert!((0.0..=1.0).contains(&wrote.level));
        prop_assert_eq!(Anchors::in_reason(&wrote.reason), Ok(anchors));
    }
}
