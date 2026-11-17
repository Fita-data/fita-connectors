//! P008: values only a person knows, left as `TODO(doctor)` placeholders in generated files,
//! become questions.

use std::path::PathBuf;

use regex::Regex;

use crate::finding::{Finding, Location};
use crate::fix::plan::{Decision, DecisionKind, TextTarget};
use crate::project::Project;
use crate::templates::{DOCS_URL_PLACEHOLDER, PLACEHOLDER_PREFIX, REPOSITORY_PLACEHOLDER};

pub fn check(p: &Project) -> Vec<Finding> {
    let files: Vec<PathBuf> = ["Dockerfile", "metadata.yaml", "README.md"]
        .iter()
        .map(|f| p.dir.join(f))
        .collect();
    let texts: Vec<(PathBuf, String)> = files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok().map(|t| (f.clone(), t)))
        .collect();
    let mut out = Vec::new();
    for (placeholder, question, hint) in [
        (
            REPOSITORY_PLACEHOLDER,
            "Which Docker repository will the image be published to?",
            "For example registry.example.com/fita/source-excel-multisheet, without a tag.",
        ),
        (
            DOCS_URL_PLACEHOLDER,
            "Where is the documentation of this connector?",
            "A URL users can open from the Airbyte UI.",
        ),
    ] {
        let paths: Vec<PathBuf> = texts
            .iter()
            .filter(|(_, t)| t.contains(placeholder))
            .map(|(f, _)| f.clone())
            .collect();
        if paths.is_empty() {
            continue;
        }
        out.push(
            Finding::warning(
                "P008",
                question.trim_end_matches('?').to_string() + " is not set",
            )
            .key(placeholder.to_string())
            .evidence(
                paths
                    .iter()
                    .map(|f| p.relative(f).display().to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
            )
            .decide(Decision {
                question: question.into(),
                kind: DecisionKind::Text {
                    hint: hint.into(),
                    target: TextTarget::Placeholder {
                        paths,
                        placeholder: placeholder.into(),
                    },
                },
            }),
        );
    }
    let line_re = Regex::new(&format!(r"{}: [^\n]+", regex::escape(PLACEHOLDER_PREFIX)))
        .expect("valid regex");
    for (path, text) in &texts {
        for m in line_re.find_iter(text) {
            let placeholder = m.as_str().to_string();
            let heading = text[..m.start()]
                .lines()
                .rev()
                .find(|l| l.starts_with('#'))
                .unwrap_or("");
            let line = text[..m.start()].lines().count() + 1;
            let what = if heading.starts_with("## ") {
                format!("the {} section", heading.trim_start_matches('#').trim())
            } else {
                "the introduction".to_string()
            };
            out.push(
                Finding::warning(
                    "P008",
                    format!(
                        "{} has placeholder text in {what}",
                        p.relative(path).display()
                    ),
                )
                .key(format!("{}:{placeholder}", p.relative(path).display()))
                .location(Some(Location {
                    file: p.relative(path),
                    line: Some(line),
                }))
                .decide(Decision {
                    question: format!("Write {what} of {}.", p.relative(path).display()),
                    kind: DecisionKind::Text {
                        hint: placeholder
                            .trim_start_matches(PLACEHOLDER_PREFIX)
                            .trim_start_matches(':')
                            .trim()
                            .to_string(),
                        target: TextTarget::Placeholder {
                            paths: vec![path.clone()],
                            placeholder,
                        },
                    },
                }),
            );
        }
    }
    out
}
