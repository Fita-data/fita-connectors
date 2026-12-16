//! `fix --apply` end to end on a copy of tests/fixtures/broken-workspace: a protocol crate with the
//! bugs the real one had, and a connector on top of it.

mod common;

use std::io::Cursor;
use std::path::Path;

use common::{copy_workspace as workspace, set_target_dir};

use connector_doctor::finding::FixClass;
use connector_doctor::fix::{run_fixes, FixStatus};
use connector_doctor::project::Project;
use connector_doctor::prompt::{InputMode, Prompter};
use connector_doctor::rules::Layer;
use connector_doctor::{check, Options};

fn options(connector: &Path, rules: &[&str]) -> Options {
    Options {
        connector: connector.to_path_buf(),
        // Packaging is covered in packaging.rs; leaving it out keeps the questions to the spec ones.
        layers: vec![
            Layer::Wire,
            Layer::Tolerance,
            Layer::Spec,
            Layer::Check,
            Layer::Discover,
            Layer::Read,
        ],
        rules: rules.iter().map(|r| r.to_string()).collect(),
        work_dir: Some(connector.join("target-doctor-work")),
        ..Options::default()
    }
}

#[test]
fn fixes_protocol_bugs_and_spec_and_verifies_them() {
    let _fixture = common::fixture_lock();
    set_target_dir();
    let (_dir, connector) = workspace();
    // A draft file that is not part of the build and does not parse: fixes skip it.
    std::fs::write(connector.join("src/draft.rs"), "fn (").unwrap();
    let opts = options(&connector, &[]);
    let before = check(&opts).unwrap().findings;
    let rules_before: Vec<&str> = before.iter().map(|f| f.rule).collect();
    for rule in ["W003", "T001", "S004", "S006"] {
        assert!(
            rules_before.contains(&rule),
            "{rule} not found before fixing: {rules_before:?}"
        );
    }

    let project = Project::load(&connector).unwrap();
    // One decision: is api_token a secret? Answer 1, yes.
    let mut prompter = Prompter::new(
        InputMode::Always,
        Box::new(Cursor::new("1\n")),
        Box::new(std::io::sink()),
    );
    let recheck = || check(&opts).map(|c| (c.findings, c.spec));
    let run = run_fixes(&project, true, &mut prompter, &recheck).unwrap();

    let status = |rule: &str| {
        run.outcomes
            .iter()
            .find(|o| o.rule == rule)
            .map(|o| o.status.clone())
            .unwrap_or(FixStatus::Skipped)
    };
    for rule in ["W003", "T001", "S004", "S006"] {
        assert_eq!(
            status(rule),
            FixStatus::Fixed,
            "{rule}: {:#?}",
            run.outcomes
        );
    }
    let left: Vec<&str> = run
        .findings
        .iter()
        .filter(|f| f.is_problem())
        .map(|f| f.rule)
        .collect();
    for rule in ["W003", "T001", "S004", "S006"] {
        assert!(!left.contains(&rule), "{rule} still reported: {left:?}");
    }

    let proto = std::fs::read_to_string(connector.join("../../crates/proto/src/lib.rs")).unwrap();
    assert!(
        proto.contains("#[serde(rename = \"connectionStatus\")]"),
        "{proto}"
    );
    assert!(proto.contains("SoftDelete,"), "{proto}");
    assert!(
        proto.contains("v[\"connectionStatus\"]"),
        "the test was updated: {proto}"
    );
    let main = std::fs::read_to_string(connector.join("src/main.rs")).unwrap();
    assert!(main.contains("\"airbyte_secret\": true"), "{main}");
    assert!(main.contains("\"title\": \"Api token\""), "{main}");
}

#[test]
fn reverts_a_fix_that_breaks_the_build() {
    let _fixture = common::fixture_lock();
    set_target_dir();
    let (_dir, connector) = workspace();
    let proto_path = connector.join("../../crates/proto/src/lib.rs");
    let mut proto = std::fs::read_to_string(&proto_path).unwrap();
    // An exhaustive match: adding enum variants no longer compiles.
    proto.push_str(
        "\npub fn mode_name(m: DestinationSyncMode) -> &'static str {\n    match m {\n        DestinationSyncMode::Append => \"append\",\n        DestinationSyncMode::Overwrite => \"overwrite\",\n        DestinationSyncMode::AppendDedup => \"append_dedup\",\n    }\n}\n",
    );
    std::fs::write(&proto_path, &proto).unwrap();

    let opts = options(&connector, &["T001"]);
    let project = Project::load(&connector).unwrap();
    let mut prompter = Prompter::new(
        InputMode::Never,
        Box::new(Cursor::new("")),
        Box::new(std::io::sink()),
    );
    let recheck = || check(&opts).map(|c| (c.findings, c.spec));
    let run = run_fixes(&project, true, &mut prompter, &recheck).unwrap();

    let t001 = run
        .outcomes
        .iter()
        .find(|o| o.rule == "T001")
        .expect("T001 was tried");
    assert!(
        matches!(&t001.status, FixStatus::Reverted(r) if r.contains("cargo test")),
        "{:?}",
        t001.status
    );
    assert_eq!(
        std::fs::read_to_string(&proto_path).unwrap(),
        proto,
        "the file is restored"
    );
    let finding = run
        .findings
        .iter()
        .find(|f| f.rule == "T001")
        .expect("still reported");
    assert_eq!(finding.fix_class, FixClass::Manual);
    assert!(
        finding.how_to_fix.contains("did not work"),
        "{}",
        finding.how_to_fix
    );
}
