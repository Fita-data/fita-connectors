use std::path::Path;

use connector_doctor::finding::Finding;
use connector_doctor::rules::data::scan;

fn findings(text: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    scan(Path::new("t.txt"), text, &mut out);
    out
}

fn titles(findings: &[Finding]) -> Vec<&str> {
    findings.iter().map(|f| f.title.as_str()).collect()
}

#[test]
fn flags_real_looking_data_only() {
    // Made-up values that look real, for the detectors to find.
    let out = findings("one@example.test\nnombre.inventado@correo-inventado.es\nNIF 12345678Z and 12345678A\nES9121000418450200051332\nAKIAABCDEFGHIJKLMNOP\n-----BEGIN RSA PRIVATE KEY-----\n"); // gitleaks:allow
    let t = titles(&out);
    assert_eq!(
        t.iter().filter(|t| t.starts_with("Email")).count(),
        1,
        "{t:?}"
    );
    assert_eq!(t.iter().filter(|t| t.contains("NIF")).count(), 1, "{t:?}");
    assert!(t.iter().any(|t| t.contains("IBAN")), "{t:?}");
    assert!(t.iter().any(|t| t.contains("AWS")), "{t:?}");
    assert!(t.iter().any(|t| t.contains("Private key")), "{t:?}");
    let email = out.iter().find(|f| f.title.starts_with("Email")).unwrap();
    assert_eq!(email.location.as_ref().and_then(|l| l.line), Some(2));
    assert_eq!(email.evidence[0], "no***es", "evidence is masked");
}

#[test]
fn tax_ids_need_a_valid_check_letter_and_prefix() {
    // Seven digits without a prefix is no NIF; X/Y/Z stand for 0/1/2.
    let out = findings("1234567A X1234567L X1234567A Y1234567X Z1234567R");
    let keys: Vec<&str> = out.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "t.txt:nif:X1234567L",
            "t.txt:nif:Y1234567X",
            "t.txt:nif:Z1234567R"
        ]
    );
}

#[test]
fn invalid_ibans_and_short_values() {
    assert!(findings("ES0000000000000000000000").is_empty());
    let out = findings("a@b.zz");
    assert_eq!(out[0].evidence[0], "***", "short values are fully masked");
}
