use renderwright_render::{ParityDiff, ParityReport};

/// The fixed JSON shape the import/parity CLI emits, agreed between renderwright
/// and sentinel/renderwright so neither side builds against a guessed wire format.
const FIXTURE_JSON: &str = r#"{
  "screen": "home",
  "breakpoint": "desktop",
  "score": 0.92,
  "diffs": [
    { "x": 10, "y": 20, "width": 30, "height": 40 }
  ]
}"#;

#[test]
fn contract_shape_matches_fixture() {
    let report: ParityReport =
        serde_json::from_str(FIXTURE_JSON).expect("fixture must deserialize into ParityReport");

    assert_eq!(
        report,
        ParityReport {
            screen: "home".to_string(),
            breakpoint: "desktop".to_string(),
            score: 0.92,
            diffs: vec![ParityDiff {
                x: 10,
                y: 20,
                width: 30,
                height: 40,
            }],
        }
    );

    let round_tripped = serde_json::to_value(&report).unwrap();
    let expected: serde_json::Value = serde_json::from_str(FIXTURE_JSON).unwrap();
    assert_eq!(round_tripped, expected);
}
