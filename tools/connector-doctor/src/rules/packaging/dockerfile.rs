//! P006: the Dockerfile is Airbyte-ready. A Dockerfile generated from the template is kept in
//! sync; a hand-written one is checked, and replaced only when a person agrees.

use std::path::PathBuf;

use regex::Regex;

use super::metadata::docker_repository;
use crate::finding::{Finding, Location};
use crate::fix::plan::{Choice, Decision, DecisionKind, FixPlan};
use crate::project::Project;
use crate::templates::{self, MANAGED_MARKER};

/// What a Dockerfile says about how Airbyte will run it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct DockerfileFacts {
    pub airbyte_entrypoint: Option<String>,
    /// The ENTRYPOINT, with an exec-form array joined by spaces.
    pub entrypoint: Option<String>,
    pub name_label: Option<String>,
    pub version_label: Option<String>,
    /// The whole `LABEL io.airbyte.version=...` line, to replace it.
    pub version_line: Option<String>,
    /// USER of the final stage.
    pub user: Option<String>,
    /// FROM line of the final stage.
    pub base: String,
}

fn capture(text: &str, re: &str) -> Option<String> {
    Regex::new(re)
        .expect("valid regex")
        .captures(text)
        .map(|c| c[1].trim().trim_matches('"').to_string())
}

impl DockerfileFacts {
    pub fn parse(text: &str) -> Self {
        let final_stage = text
            .rsplit_once("\nFROM ")
            .map(|(_, s)| format!("FROM {s}"))
            .unwrap_or_else(|| text.to_string());
        Self {
            airbyte_entrypoint: capture(text, r"(?m)^ENV\s+AIRBYTE_ENTRYPOINT[=\s]+(.+)$"),
            entrypoint: capture(text, r"(?m)^ENTRYPOINT\s+(.+)$").map(|e| {
                serde_json::from_str::<Vec<String>>(&e)
                    .map(|a| a.join(" "))
                    .unwrap_or(e)
            }),
            name_label: capture(text, r"(?m)^LABEL\s+io\.airbyte\.name=(.+)$"),
            version_label: capture(text, r"(?m)^LABEL\s+io\.airbyte\.version=(.+)$"),
            version_line: Regex::new(r"(?m)^LABEL\s+io\.airbyte\.version=.*$")
                .expect("valid regex")
                .find(text)
                .map(|m| m.as_str().to_string()),
            user: capture(&final_stage, r"(?m)^USER\s+(\S+)"),
            base: final_stage.lines().next().unwrap_or("").to_lowercase(),
        }
    }
}

/// Why a Dockerfile would not run in Airbyte, apart from its version label.
pub fn readiness_problems(facts: &DockerfileFacts) -> Vec<String> {
    let mut problems = Vec::new();
    match (&facts.airbyte_entrypoint, &facts.entrypoint) {
        (None, _) => problems.push("no ENV AIRBYTE_ENTRYPOINT".to_string()),
        (_, None) => problems.push("no ENTRYPOINT".to_string()),
        (Some(a), Some(b)) if a != b => problems.push(format!(
            "AIRBYTE_ENTRYPOINT `{a}` differs from ENTRYPOINT `{b}`"
        )),
        _ => {}
    }
    if facts.name_label.is_none() {
        problems.push("no LABEL io.airbyte.name".into());
    }
    if facts
        .user
        .as_deref()
        .is_none_or(|u| u == "root" || u == "0")
    {
        problems.push("the final stage runs as root".into());
    }
    let no_shell = facts.base.contains("scratch")
        || (facts.base.contains("distroless") && !facts.base.contains("debug"));
    if no_shell {
        problems.push(
            "the runtime image has no /bin/sh, which Airbyte needs to start the connector".into(),
        );
    }
    if facts.version_label.is_none() {
        problems.push("no LABEL io.airbyte.version".into());
    }
    problems
}

pub fn check(p: &Project) -> Vec<Finding> {
    let path = p.dir.join("Dockerfile");
    let expected = templates::dockerfile(p, &docker_repository(p));
    match std::fs::read_to_string(&path) {
        Err(_) => vec![Finding::error("P006", "The connector has no Dockerfile")
            .key("missing")
            .auto(write(
                path,
                expected,
                "Airbyte-ready Dockerfile from the template",
            ))],
        Ok(text) if text.starts_with(MANAGED_MARKER) => managed(path, &text, expected),
        Ok(text) => hand_written(p, path, &text, expected),
    }
}

fn write(path: PathBuf, contents: String, reason: &str) -> FixPlan {
    FixPlan::WriteFile {
        path,
        contents,
        reason: reason.into(),
    }
}

/// A generated Dockerfile is regenerated whenever it drifts from the template.
fn managed(path: PathBuf, text: &str, expected: String) -> Vec<Finding> {
    if text == expected {
        return Vec::new();
    }
    vec![
        Finding::warning("P006", "The managed Dockerfile is out of date")
            .key("managed")
            .auto(write(
                path,
                expected,
                "regenerate from the template with the current version and image name",
            )),
    ]
}

fn hand_written(p: &Project, path: PathBuf, text: &str, expected: String) -> Vec<Finding> {
    let facts = DockerfileFacts::parse(text);
    let mut out = Vec::new();
    if let (Some(version), Some(line)) = (&facts.version_label, &facts.version_line) {
        if *version != p.version {
            out.push(
                Finding::error(
                    "P006",
                    format!(
                        "The Dockerfile labels version {version}, the crate is {}",
                        p.version
                    ),
                )
                .key("version")
                .auto(FixPlan::Replace {
                    path: path.clone(),
                    old: line.clone(),
                    new: format!("LABEL io.airbyte.version=\"{}\"", p.version),
                    reason: "set the image version label to the crate version".into(),
                }),
            );
        }
    }
    let problems = readiness_problems(&facts);
    if !problems.is_empty() {
        out.push(
            Finding::error("P006", "The Dockerfile is not Airbyte-ready")
                .key(format!("unmanaged:{}", problems.join(";")))
                .evidence(problems.join("; "))
                .location(Some(Location { file: p.relative(&path), line: None }))
                .decide(Decision {
                    question: "Replace the Dockerfile with the doctor template? The template keeps itself in sync on later runs.".into(),
                    kind: DecisionKind::Choose(vec![
                        Choice {
                            label: "Yes, replace it with the template".into(),
                            plan: Some(write(path, expected, "Airbyte-ready Dockerfile from the template")),
                        },
                        Choice {
                            label: "No, I will fix it by hand".into(),
                            plan: None,
                        },
                    ]),
                }),
        );
    }
    out
}
