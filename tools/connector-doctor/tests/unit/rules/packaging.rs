use connector_doctor::rules::packaging::{
    connector_subtype, inline_tests, readiness_problems, DockerfileFacts,
};

use crate::support::temp_file;

#[test]
fn subtypes_from_names() {
    assert_eq!(connector_subtype("source-excel-multisheet"), "file");
    assert_eq!(connector_subtype("source-postgres"), "database");
    assert_eq!(connector_subtype("source-sap-s4hana"), "api");
}

#[test]
fn dockerfile_facts_and_problems() {
    let good = "FROM rust AS build\nFROM debian\nENV AIRBYTE_ENTRYPOINT=\"/bin/a\"\nENTRYPOINT [\"/bin/a\"]\nLABEL io.airbyte.name=\"x\"\nLABEL io.airbyte.version=\"0.1.0\"\nUSER app\n";
    let facts = DockerfileFacts::parse(good);
    assert_eq!(facts.entrypoint.as_deref(), Some("/bin/a"));
    assert_eq!(facts.version_label.as_deref(), Some("0.1.0"));
    assert_eq!(facts.user.as_deref(), Some("app"));
    assert!(readiness_problems(&facts).is_empty());
    let bad =
        DockerfileFacts::parse("FROM rust AS build\nUSER app\nFROM scratch\nENTRYPOINT /bin/b\n");
    assert_eq!(
        readiness_problems(&bad),
        [
            "no ENV AIRBYTE_ENTRYPOINT",
            "no LABEL io.airbyte.name",
            "the final stage runs as root",
            "the runtime image has no /bin/sh, which Airbyte needs to start the connector",
            "no LABEL io.airbyte.version",
        ]
    );
    let debug =
        DockerfileFacts::parse(&good.replace("FROM debian", "FROM gcr.io/distroless/cc:debug"));
    assert!(
        readiness_problems(&debug).is_empty(),
        "distroless debug images have a shell"
    );
}

#[test]
fn finds_tests_inside_implementation_files() {
    let (_a, with_mod) = temp_file("a.rs", "fn a() {}\n\n#[cfg(test)]\nmod tests {}\n");
    let (_b, with_fn) = temp_file(
        "b.rs",
        "struct S;\nimpl S {\n    #[test]\n    fn t() {}\n}\n",
    );
    let (_c, clean) = temp_file(
        "c.rs",
        "/// #[test] in a comment\nfn c() { let _ = \"#[cfg(test)]\"; }\n",
    );
    let found = inline_tests(&[with_mod.clone(), with_fn.clone(), clean]);
    assert_eq!(found, [(with_mod, 3), (with_fn, 3)]);
}
