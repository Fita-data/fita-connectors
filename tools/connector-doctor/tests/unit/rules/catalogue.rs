use std::collections::BTreeSet;

use connector_doctor::rules::{catalogue, doc, registry, Layer};

#[test]
fn every_rule_has_a_unique_id_and_is_sorted_by_layer() {
    let rules = catalogue();
    let ids: BTreeSet<&str> = rules.iter().map(|r| r.id).collect();
    assert_eq!(ids.len(), rules.len(), "duplicate rule ids");
    assert_eq!(rules.len(), 54);
    assert!(rules
        .windows(2)
        .all(|w| (w[0].layer, w[0].id) < (w[1].layer, w[1].id)));
    assert!(rules
        .iter()
        .all(|r| !r.title.is_empty() && !r.why.is_empty()));
    let prefix = |layer: Layer| match layer {
        Layer::Wire => 'W',
        Layer::Tolerance => 'T',
        Layer::Spec => 'S',
        Layer::Check => 'C',
        Layer::Discover => 'D',
        Layer::Read => 'R',
        Layer::Packaging => 'P',
        Layer::Data => 'X',
    };
    assert!(
        rules.iter().all(|r| r.id.starts_with(prefix(r.layer))),
        "ids start with the letter of their layer"
    );
}

#[test]
fn each_check_reports_rules_of_its_layer() {
    for check in registry() {
        assert!(check.rules().iter().all(|r| r.layer == check.layer()));
    }
    let layers: BTreeSet<Layer> = registry().iter().map(|c| c.layer()).collect();
    assert_eq!(layers.len(), 8, "every layer has a check");
}

#[test]
fn rules_are_found_by_id_in_any_case() {
    assert_eq!(doc("w003").map(|r| r.id), Some("W003"));
    assert!(doc("Z999").is_none());
    assert_eq!(Layer::Packaging.to_string(), "packaging");
}
