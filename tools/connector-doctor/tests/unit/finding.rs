use connector_doctor::finding::{truncate, Finding, FixClass, Location, Severity};

#[test]
fn display_and_helpers() {
    let severities: Vec<String> = [Severity::Error, Severity::Warning, Severity::Skipped]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(severities, ["error", "warning", "skipped"]);
    let classes: Vec<String> = [FixClass::Auto, FixClass::Decision, FixClass::Manual]
        .iter()
        .map(|c| c.to_string())
        .collect();
    assert_eq!(classes, ["auto", "decision", "manual"]);
    assert_eq!(
        Location {
            file: "a".into(),
            line: None
        }
        .to_string(),
        "a"
    );
    assert_eq!(
        Location {
            file: "a".into(),
            line: Some(2)
        }
        .to_string(),
        "a:2"
    );
    assert_eq!(truncate("abcdef", 3), "abc…");
    assert_eq!(truncate("abc", 3), "abc");
    let f = Finding::skipped("T001", "x");
    assert!(!f.is_problem());
    assert_eq!(f.fingerprint(), "T001:x");
    assert!(Finding::warning("S006", "y").is_problem());
}
