use crate::common::*;

fn briefings_payload() -> impl Strategy<Value = Value> {
    let saved = (1u8..4, words()).prop_map(|(d, title)| BriefingRow {
        date: format!("2026-08-0{d}"),
        title,
        words: 120,
    });
    let brief = (1u8..4, words()).prop_map(|(d, title)| BriefRow {
        date: format!("2026-09-1{d}"),
        conversation: "c1".to_owned(),
        turn: 1,
        title,
        words: 1,
        text: String::new(),
    });
    (
        proptest::collection::vec(saved, 0..3),
        proptest::collection::vec(brief, 0..3),
    )
        .prop_map(|(briefings, briefs)| printed(&BriefingsPayload { briefings, briefs }))
}

/// The secretary may write two briefs in one day: both are drawn.
#[test]
fn two_briefs_of_a_day_are_two_rows() {
    let brief = |turn, title: &str| BriefRow {
        date: "2026-09-11".to_owned(),
        conversation: "c1".to_owned(),
        turn,
        title: title.to_owned(),
        words: 1,
        text: String::new(),
    };
    let payload = BriefingsPayload {
        briefings: Vec::new(),
        briefs: vec![brief(1, "The morning"), brief(5, "The afternoon")],
    };
    let (mut rt, _) = Runtime::<One<briefings::Briefings>>::start(opened(true, Nothing {}));
    let read = settled(one::Hold::Page, &printed(&payload));
    let _ = rt.send(one::Msg::Host(Box::new(read)));
    let page = format!(
        "{:?}",
        viewtree::dom::fresh(&<One<briefings::Briefings> as viewtree::Program>::view(
            rt.model()
        ))
    );
    assert!(
        page.contains("The morning") && page.contains("The afternoon"),
        "{page}"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn briefings_laws(msgs in one_msgs(briefings_payload())) {
        page_laws::<One<briefings::Briefings>>(|| opened(true, Nothing {}), &msgs);
    }
}
