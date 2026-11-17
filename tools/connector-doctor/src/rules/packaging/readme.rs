//! P004 and P005: the README covers configuration, permissions and limits, and its config table
//! matches the spec.

use crate::execution::context::Context;
use crate::finding::Finding;
use crate::fix::plan::FixPlan;
use crate::templates::{self, PLACEHOLDER_PREFIX};

pub fn check(ctx: &Context) -> Vec<Finding> {
    let p = &ctx.project;
    let path = p.dir.join("README.md");
    let spec = ctx.spec();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return vec![Finding::error("P004", "The connector has no README.md")
            .key("missing")
            .auto(FixPlan::WriteFile {
                path: path.clone(),
                contents: templates::readme(p, spec),
                reason: "README from the template, with the config table from the spec".into(),
            })];
    };
    let mut out = Vec::new();
    let lower = text.to_lowercase();
    let mut append = String::new();
    let mut missing = Vec::new();
    if !lower.contains("## configuration") {
        missing.push("Configuration");
        append.push_str(&format!(
            "\n## Configuration\n\n{}\n{}\n{}\n",
            templates::TABLE_START,
            spec.map(templates::config_table).unwrap_or_default(),
            templates::TABLE_END
        ));
    }
    if !lower.contains("## permissions") {
        missing.push("Permissions");
        append.push_str(&format!(
            "\n## Permissions\n\n{PLACEHOLDER_PREFIX}: list the access the connector needs, for example read access to the file or the API roles.\n"
        ));
    }
    if !lower.contains("## known limits") {
        missing.push("Known limits");
        append.push_str(&format!(
            "\n## Known limits\n\n{PLACEHOLDER_PREFIX}: list what the connector does not support or does differently from the source.\n"
        ));
    }
    if !missing.is_empty() {
        out.push(
            Finding::warning(
                "P004",
                format!("README.md has no {} section", missing.join(", ")),
            )
            .key(missing.join(","))
            .auto(FixPlan::WriteFile {
                path: path.clone(),
                contents: format!("{}\n{}", text.trim_end(), append),
                reason: "add the missing sections".into(),
            }),
        );
    }
    if let Some(spec) = spec {
        if let Some(fresh) = templates::refresh_config_table(&text, spec) {
            if fresh != text {
                out.push(
                    Finding::warning(
                        "P005",
                        "The configuration table in README.md does not match the spec",
                    )
                    .key("table")
                    .auto(FixPlan::WriteFile {
                        path,
                        contents: fresh,
                        reason: "regenerate the configuration table from the spec".into(),
                    }),
                );
            }
        }
    }
    out
}
