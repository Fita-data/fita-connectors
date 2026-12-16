//! Packaging and data rules, and their fixes, on copies of tests/fixtures/broken-workspace.

mod common;

use std::io::Cursor;

use common::{copy_workspace, set_target_dir};
use connector_doctor::finding::{Finding, FixClass, Severity};
use connector_doctor::fix::{run_fixes, FixStatus};
use connector_doctor::project::Project;
use connector_doctor::prompt::{InputMode, Prompter};
use connector_doctor::rules::Layer;
use connector_doctor::{check, Options};

fn options(connector: &std::path::Path, layers: &[Layer]) -> Options {
    Options {
        connector: connector.to_path_buf(),
        layers: layers.to_vec(),
        work_dir: Some(connector.join("doctor-work")),
        ..Options::default()
    }
}

fn packaging(connector: &std::path::Path) -> Vec<Finding> {
    check(&options(connector, &[Layer::Packaging]))
        .unwrap()
        .findings
}

fn rules(findings: &[Finding]) -> Vec<String> {
    findings
        .iter()
        .filter(|f| f.is_problem())
        .map(|f| format!("{} {}", f.rule, f.title))
        .collect()
}

fn has(findings: &[Finding], rule: &str, title_part: &str) -> bool {
    findings
        .iter()
        .any(|f| f.rule == rule && f.title.contains(title_part))
}

fn fix(connector: &std::path::Path, answers: &str) -> connector_doctor::fix::FixRun {
    let opts = options(connector, &[Layer::Packaging]);
    let project = Project::load(connector).unwrap();
    let mut prompter = Prompter::new(
        InputMode::Always,
        Box::new(Cursor::new(answers.to_string())),
        Box::new(std::io::sink()),
    );
    let recheck = || check(&opts).map(|c| (c.findings, c.spec));
    run_fixes(&project, true, &mut prompter, &recheck).unwrap()
}

#[test]
fn a_new_connector_gets_its_files_and_questions_then_stays_in_sync() {
    let _fixture = common::fixture_lock();
    set_target_dir();
    let (_dir, connector) = copy_workspace();
    let before = packaging(&connector);
    for (rule, part) in [
        ("P004", "no README.md"),
        ("P006", "no Dockerfile"),
        ("P007", "no metadata.yaml"),
        ("P003", "src/spec.rs"),
    ] {
        assert!(has(&before, rule, part), "{rule}: {:?}", rules(&before));
    }
    assert!(!before
        .iter()
        .any(|f| ["P001", "P002", "P009"].contains(&f.rule)));
    // The default fixture example ran, although doctor.yml declares no setup.
    assert!(connector.join("doctor-work/fixtures/ready.txt").is_file());

    let answers = "registry.example.com/fita/source-demo\nhttps://docs.example.com/source-demo\nReads demo items.\nNo access is needed.\nOnly full refresh.\n";
    let run = fix(&connector, answers);
    let fixed: Vec<&str> = run
        .outcomes
        .iter()
        .filter(|o| o.status == FixStatus::Fixed)
        .map(|o| o.rule)
        .collect();
    assert_eq!(
        fixed,
        ["P004", "P006", "P007", "P008", "P008", "P008", "P008", "P008"],
        "{:#?}",
        run.outcomes
    );
    assert_eq!(rules(&run.findings).len(), 1, "{:?}", rules(&run.findings));
    assert!(has(&run.findings, "P003", ""));

    let dockerfile = std::fs::read_to_string(connector.join("Dockerfile")).unwrap();
    assert!(dockerfile.contains("LABEL io.airbyte.name=\"registry.example.com/fita/source-demo\""));
    assert!(dockerfile.contains("ENV AIRBYTE_ENTRYPOINT=\"/usr/local/bin/source-demo\""));
    let metadata = std::fs::read_to_string(connector.join("metadata.yaml")).unwrap();
    assert!(metadata.contains("documentationUrl: https://docs.example.com/source-demo"));
    assert!(metadata.contains("connectorSubtype: api"));
    let readme = std::fs::read_to_string(connector.join("README.md")).unwrap();
    assert!(readme.contains("Reads demo items.") && readme.contains("Only full refresh."));
    assert!(
        readme.contains("| `api_token` | string | yes |"),
        "{readme}"
    );

    // A new version and a stale table are fixed without questions.
    let manifest = connector.join("Cargo.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(
        &manifest,
        text.replace("version = \"0.1.0\"", "version = \"0.2.0\""),
    )
    .unwrap();
    std::fs::write(
        connector.join("README.md"),
        readme.replace("| `rows` |", "| `old_rows` |"),
    )
    .unwrap();
    let stale = packaging(&connector);
    assert!(has(&stale, "P006", "out of date"), "{:?}", rules(&stale));
    assert!(has(&stale, "P007", "0.1.0"), "{:?}", rules(&stale));
    assert!(has(&stale, "P005", "does not match"), "{:?}", rules(&stale));
    let run = fix(&connector, "");
    assert_eq!(rules(&run.findings).len(), 1, "{:?}", rules(&run.findings));
    assert!(std::fs::read_to_string(connector.join("Dockerfile"))
        .unwrap()
        .contains("io.airbyte.version=\"0.2.0\""));
    assert!(std::fs::read_to_string(connector.join("metadata.yaml"))
        .unwrap()
        .contains("dockerImageTag: 0.2.0"));
}

#[test]
fn a_hand_written_dockerfile_is_checked_and_replaced_on_request() {
    let _fixture = common::fixture_lock();
    set_target_dir();
    let (_dir, connector) = copy_workspace();
    std::fs::write(
        connector.join("Dockerfile"),
        "FROM rust:1 AS build\nRUN cargo build\nFROM scratch\nLABEL io.airbyte.version=\"0.0.1\"\nENTRYPOINT [\"/app\"]\n",
    )
    .unwrap();
    std::fs::write(connector.join("README.md"), "# Demo\n\nReads items.\n").unwrap();
    let found = packaging(&connector);
    let unmanaged = found
        .iter()
        .find(|f| f.rule == "P006" && f.title.contains("not Airbyte-ready"))
        .expect("unmanaged Dockerfile finding");
    assert_eq!(unmanaged.fix_class, FixClass::Decision);
    for problem in [
        "no ENV AIRBYTE_ENTRYPOINT",
        "no LABEL io.airbyte.name",
        "runs as root",
        "no /bin/sh",
    ] {
        assert!(
            unmanaged.evidence[0].contains(problem),
            "{}",
            unmanaged.evidence[0]
        );
    }
    assert!(has(&found, "P006", "labels version 0.0.1"));
    assert!(has(
        &found,
        "P004",
        "Configuration, Permissions, Known limits"
    ));

    // Answers: replace the Dockerfile, then leave every placeholder question unanswered.
    let run = fix(&connector, "1\n");
    let status = |rule: &str, part: &str| {
        run.outcomes
            .iter()
            .find(|o| o.rule == rule && o.title.contains(part))
            .map(|o| o.status.clone())
    };
    assert_eq!(status("P004", "Configuration"), Some(FixStatus::Fixed));
    assert_eq!(status("P006", "labels version"), Some(FixStatus::Fixed));
    assert_eq!(status("P006", "not Airbyte-ready"), Some(FixStatus::Fixed));
    assert!(std::fs::read_to_string(connector.join("Dockerfile"))
        .unwrap()
        .starts_with("# Managed by connector-doctor"));
    let readme = std::fs::read_to_string(connector.join("README.md")).unwrap();
    assert!(readme.starts_with("# Demo\n\nReads items.\n") && readme.contains("## Known limits"));
    assert!(run
        .outcomes
        .iter()
        .any(|o| o.rule == "P008" && o.status == FixStatus::Skipped));

    // A mismatch between ENTRYPOINT and AIRBYTE_ENTRYPOINT, with a non-root user.
    std::fs::write(
        connector.join("Dockerfile"),
        "FROM debian\nENV AIRBYTE_ENTRYPOINT=\"/bin/a\"\nENTRYPOINT [\"/bin/b\"]\nLABEL io.airbyte.name=\"x\"\nLABEL io.airbyte.version=\"0.1.0\"\nUSER app\n",
    )
    .unwrap();
    let found = packaging(&connector);
    let f = found
        .iter()
        .find(|f| f.rule == "P006")
        .expect("entrypoint mismatch");
    assert!(
        f.evidence[0].contains("differs from ENTRYPOINT"),
        "{:?}",
        f.evidence
    );
    std::fs::write(
        connector.join("Dockerfile"),
        "FROM debian\nENV AIRBYTE_ENTRYPOINT=/bin/a\n",
    )
    .unwrap();
    assert!(packaging(&connector)
        .iter()
        .any(|f| f.rule == "P006" && f.evidence[0].contains("no ENTRYPOINT")));
}

#[test]
fn broken_metadata_is_reported() {
    let _fixture = common::fixture_lock();
    set_target_dir();
    let (_dir, connector) = copy_workspace();
    let meta = connector.join("metadata.yaml");
    std::fs::write(&meta, "data: [unclosed\n").unwrap();
    assert!(has(&packaging(&connector), "P007", "not valid YAML"));
    std::fs::write(
        &meta,
        "data:\n  name: Demo\n  definitionId: not-a-uuid\n  dockerImageTag: 0.1.0\n  tags: []\n",
    )
    .unwrap();
    let found = packaging(&connector);
    assert!(
        has(
            &found,
            "P007",
            "connectorType, dockerRepository, documentationUrl, license"
        ),
        "{:?}",
        rules(&found)
    );
    assert!(has(&found, "P007", "not a UUID"));
    assert!(has(&found, "P007", "no language tag"));
    std::fs::write(&meta, "data:\n  name: Demo\n  tags: [language:rust]\n").unwrap();
    let found = packaging(&connector);
    assert!(
        has(
            &found,
            "P007",
            "definitionId, dockerRepository, dockerImageTag"
        ),
        "{:?}",
        rules(&found)
    );
    assert!(!has(&found, "P007", "not a UUID") && !has(&found, "P007", "says version"));
}

#[test]
fn workspace_membership_build_failures_and_scenarios() {
    let _fixture = common::fixture_lock();
    set_target_dir();
    let (dir, connector) = copy_workspace();
    let root = dir.path().join("Cargo.toml");
    let original = std::fs::read_to_string(&root).unwrap();

    std::fs::write(&root, original.replace(", \"connectors/source-demo\"", "")).unwrap();
    let found = packaging(&connector);
    assert!(
        has(&found, "P001", "not a workspace member"),
        "{:?}",
        rules(&found)
    );
    assert!(has(&found, "P002", "does not build"));
    let run = fix(&connector, "");
    assert!(
        run.outcomes
            .iter()
            .any(|o| o.rule == "P001" && o.status == FixStatus::Fixed),
        "{:#?}",
        run.outcomes
    );
    assert!(!run.findings.iter().any(|f| f.rule == "P002"));

    std::fs::write(
        &root,
        original.replace("\"connectors/source-demo\"", "\"connectors/*\""),
    )
    .unwrap();
    assert!(!packaging(&connector).iter().any(|f| f.rule == "P001"));
    std::fs::write(&root, &original).unwrap();

    let main = connector.join("src/main.rs");
    let code = std::fs::read_to_string(&main).unwrap();
    std::fs::write(
        &main,
        format!("{code}\nfn broken() -> u8 {{ \"not a number\" }}\n"),
    )
    .unwrap();
    let all = check(&options(&connector, &[])).unwrap().findings;
    assert!(has(&all, "P002", "does not build"));
    for rule in ["W001", "S001", "C001", "D001", "R001", "T001"] {
        let f = all
            .iter()
            .find(|f| f.rule == rule)
            .unwrap_or_else(|| panic!("{rule}"));
        assert_eq!(f.severity, Severity::Skipped, "{rule}");
        assert!(f.title.contains("does not build"), "{}", f.title);
    }
    std::fs::write(&main, code).unwrap();

    std::fs::remove_file(connector.join("doctor.yml")).unwrap();
    let found = packaging(&connector);
    let p009 = found.iter().find(|f| f.rule == "P009").expect("P009");
    assert_eq!(p009.title, "The connector has no scenario file");
    assert!(p009.how_to_fix.contains("version: 1"));
}

#[test]
fn test_data_must_be_synthetic() {
    let _fixture = common::fixture_lock();
    set_target_dir();
    let (_dir, connector) = copy_workspace();
    std::fs::create_dir_all(connector.join("tests")).unwrap();
    std::fs::write(
        connector.join("tests/data.rs"),
        "// fixture\nconst EMAIL: &str = \"nombre.inventado@correo-inventado.es\";\nconst OK: &str = \"ana@example.com\";\n",
    )
    .unwrap();
    std::fs::create_dir_all(connector.join("integration_tests")).unwrap();
    std::fs::write(
        connector.join("integration_tests/config.json"),
        // A made-up key and key header, for the detector to find.
        "{\"key\": \"AKIAABCDEFGHIJKLMNOP\", \"pem\": \"-----BEGIN RSA PRIVATE KEY-----\"}", // gitleaks:allow
    )
    .unwrap();
    let found = check(&options(&connector, &[Layer::Data]))
        .unwrap()
        .findings;
    let email = found
        .iter()
        .find(|f| f.title.starts_with("Email"))
        .expect("email finding");
    assert_eq!(email.location.as_ref().and_then(|l| l.line), Some(2));
    assert!(
        !email.evidence[0].contains("nombre.inventado"),
        "evidence is masked"
    );
    assert!(has(&found, "X001", "AWS access key"));
    assert!(has(&found, "X001", "Private key"));
    assert_eq!(found.len(), 3, "{:?}", rules(&found));
}

#[test]
fn a_valid_hand_written_setup_has_no_packaging_problems() {
    let _fixture = common::fixture_lock();
    set_target_dir();
    let (_dir, connector) = copy_workspace();
    std::fs::write(
        connector.join("Dockerfile"),
        "FROM rust:1 AS build\nRUN cargo build\nFROM debian:bookworm-slim\nENV AIRBYTE_ENTRYPOINT=\"/usr/local/bin/source-demo\"\nENTRYPOINT [\"/usr/local/bin/source-demo\"]\nLABEL io.airbyte.name=\"registry.example.com/source-demo\"\nLABEL io.airbyte.version=\"0.1.0\"\nUSER app\n",
    )
    .unwrap();
    std::fs::write(
        connector.join("metadata.yaml"),
        "data:\n  name: Demo\n  connectorType: source\n  definitionId: 3f1c2a9e-52a4-4a53-9e0b-0f6f0f1f2a3b\n  dockerRepository: registry.example.com/source-demo\n  dockerImageTag: 0.1.0\n  documentationUrl: https://docs.example.com/demo\n  license: Apache-2.0\n  tags: [language:rust]\n",
    )
    .unwrap();
    std::fs::create_dir_all(connector.join("tests")).unwrap();
    std::fs::write(connector.join("tests/protocol.rs"), "").unwrap();
    let found = packaging(&connector);
    assert!(
        !found
            .iter()
            .any(|f| ["P006", "P007", "P008"].contains(&f.rule)),
        "{:?}",
        rules(&found)
    );
    // A distroless debug image has a shell.
    let dockerfile = std::fs::read_to_string(connector.join("Dockerfile")).unwrap();
    std::fs::write(
        connector.join("Dockerfile"),
        dockerfile.replace(
            "FROM debian:bookworm-slim",
            "FROM gcr.io/distroless/cc-debian12:debug",
        ),
    )
    .unwrap();
    assert!(!packaging(&connector).iter().any(|f| f.rule == "P006"));
    let layout = found.iter().find(|f| f.rule == "P003").expect("P003");
    assert!(!layout.title.contains("tests"), "{}", layout.title);

    std::fs::write(connector.join("doctor.yml"), "version: 1\nconfigs: nope\n").unwrap();
    let found = packaging(&connector);
    let p009 = found.iter().find(|f| f.rule == "P009").expect("P009");
    assert_eq!(p009.title, "The scenario file cannot be used");
}

#[test]
fn the_data_scan_walks_folders_and_skips_binary_files() {
    let _fixture = common::fixture_lock();
    set_target_dir();
    let (_dir, connector) = copy_workspace();
    let nested = connector.join("tests/fixtures/deep");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(
        nested.join("people.csv"),
        "name,email\nAna,persona.inventada@correo-inventado.es\n",
    )
    .unwrap();
    std::fs::write(nested.join("blob.csv"), [0xff_u8, 0xfe, 0x00, 0x41]).unwrap();
    std::fs::write(
        nested.join("image.png"),
        "otra.inventada@correo-inventado.es",
    )
    .unwrap();
    let found = check(&options(&connector, &[Layer::Data]))
        .unwrap()
        .findings;
    assert_eq!(rules(&found).len(), 1, "{:?}", rules(&found));
    assert!(found[0].title.contains("tests/fixtures/deep/people.csv"));
}

#[test]
fn tests_inside_implementation_files_are_reported() {
    let _fixture = common::fixture_lock();
    set_target_dir();
    let (_dir, connector) = copy_workspace();
    let main = connector.join("src/main.rs");
    let code = std::fs::read_to_string(&main).unwrap();
    std::fs::write(
        &main,
        format!("{code}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn t() {{}}\n}}\n"),
    )
    .unwrap();
    let found = packaging(&connector);
    let p010 = found.iter().find(|f| f.rule == "P010").expect("P010");
    assert_eq!(
        p010.title,
        "connectors/source-demo/src/main.rs has tests inside the implementation"
    );
    let lines = code.lines().count();
    assert_eq!(p010.location.as_ref().and_then(|l| l.line), Some(lines + 2));
    assert_eq!(p010.fix_class, FixClass::Manual);
}
