//! S rules: the SPEC message and the config schema inside it.
//!
//! - [`properties`]: rules for each config field, one [`properties::PropertyRule`] each.
//! - [`options`]: `oneOf` options need a discriminator.
//! - [`local_paths`]: input files must be reachable from the container.
//! - [`names`]: secret-looking names and human titles.

pub mod local_paths;
pub mod names;
pub mod options;
pub mod properties;

use serde_json::Value;

use super::support::skipped;
use super::{Check, Layer, RuleDoc};
use crate::execution::context::Context;
use crate::finding::Finding;
use crate::spec_source::{self, SpecLocator};
use properties::{PropertyView, PROPERTY_RULES};

const RULES: &[RuleDoc] = &[
    rule!("S001", Spec, Manual, "spec emits exactly one SPEC message and exits 0",
        "The platform runs spec to register the connector. Anything else fails the registration."),
    rule!("S002", Spec, Manual, "The spec is a valid JSON Schema of an object",
        "The UI renders the config form from it and the platform validates configs against it."),
    rule!("S003", Spec, Manual, "Required fields exist in properties",
        "A required field that is not a property can never be filled in the UI."),
    rule!("S004", Spec, Decision, "Secret-looking fields are marked airbyte_secret",
        "Unmarked secrets are stored in plain text in the Airbyte database, shown in the UI and written to logs."),
    rule!("S005", Spec, Manual, "airbyte_secret only marks values that can hold a secret",
        "The platform masks strings and numbers. A mark on an object or boolean protects nothing."),
    rule!("S006", Spec, Auto, "Every config field has a title",
        "The UI shows the title as the field label."),
    rule!("S007", Spec, Decision, "Every config field has a description",
        "The UI shows the description as help text. Without it users guess."),
    rule!("S008", Spec, Manual, "oneOf options share a constant discriminator",
        "The UI tells options apart by a property with a const value present in every option."),
    rule!("S009", Spec, Manual, "Defaults are valid for their field",
        "An invalid default is put in the form and then rejected by validation."),
    rule!("S010", Spec, Manual, "Input files are reachable from the connector container",
        "In Airbyte the connector runs in a container where only the config is mounted. A local path on the user's machine does not exist there."),
    rule!("S011", Spec, Manual, "The spec links to documentation",
        "The UI shows documentationUrl next to the config form."),
];

pub struct SpecCheck;

impl Check for SpecCheck {
    fn layer(&self) -> Layer {
        Layer::Spec
    }

    fn rules(&self) -> &'static [RuleDoc] {
        RULES
    }

    fn run(&self, ctx: &Context) -> Vec<Finding> {
        run(ctx)
    }
}

/// S001, S011 and S002 on the message, then the schema walk.
fn run(ctx: &Context) -> Vec<Finding> {
    let Some(run) = ctx.spec_run() else {
        return vec![skipped("S001", &ctx.missing_config_reason())];
    };
    let mut out = Vec::new();
    let specs = run.of_type("SPEC");
    if specs.len() != 1 || !run.success() {
        out.push(
            Finding::error(
                "S001",
                format!(
                    "spec emitted {} SPEC messages ({})",
                    specs.len(),
                    run.outcome()
                ),
            )
            .key("count")
            .evidence(crate::finding::truncate(&run.stdout, 400))
            .manual("Make `spec` print exactly one SPEC message and exit with code 0."),
        );
    }
    let Some(message) = specs.first() else {
        return out;
    };
    if message["spec"]["documentationUrl"]
        .as_str()
        .is_none_or(str::is_empty)
    {
        out.push(
            Finding::warning("S011", "The SPEC message has no documentationUrl")
                .key("missing")
                .manual("Set documentationUrl in the SPEC message to the connector README or docs page."),
        );
    }
    let Some(spec) = ctx.spec() else {
        out.push(
            Finding::error(
                "S002",
                "The SPEC message has no connectionSpecification object",
            )
            .key("missing")
            .manual("Put the JSON Schema of the config under spec.connectionSpecification."),
        );
        return out;
    };
    if let Err(e) = jsonschema::draft7::meta::validate(spec) {
        out.push(
            Finding::error("S002", "connectionSpecification is not a valid JSON Schema")
                .key("invalid")
                .evidence(e.to_string())
                .location(spec_source::locate(&ctx.project, spec, ""))
                .manual("Fix the schema so it validates against JSON Schema draft 7."),
        );
    }
    if spec["type"] != "object" {
        out.push(
            Finding::error("S002", "connectionSpecification is not of type object")
                .key("type")
                .manual("Set \"type\": \"object\" at the top of the config schema."),
        );
    }
    walk(&SpecLocator::new(&ctx.project, spec), spec, "", &mut out);
    out.extend(local_paths::check(&ctx.project, spec));
    out
}

/// S003 on objects, the property rules on each field, and S008 on `oneOf` options.
fn walk(locator: &SpecLocator, node: &Value, pointer: &str, out: &mut Vec<Finding>) {
    let Some(props) = node.get("properties").and_then(Value::as_object) else {
        if let Some(variants) = node.get("oneOf").and_then(Value::as_array) {
            out.extend(options::check(locator, variants, pointer));
            for (i, v) in variants.iter().enumerate() {
                walk(locator, v, &format!("{pointer}/oneOf/{i}"), out);
            }
        }
        return;
    };
    let required = node["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str);
    for name in required.filter(|n| !props.contains_key(*n)) {
        out.push(
            Finding::error(
                "S003",
                format!("`{name}` is required but is not a property"),
            )
            .key(format!("{pointer}/required/{name}"))
            .location(locator.at(pointer))
            .manual(format!(
                "Add `{name}` to properties or remove it from required."
            )),
        );
    }
    let siblings: Vec<&str> = props.keys().map(String::as_str).collect();
    for (name, prop) in props {
        let p = format!(
            "{pointer}/properties/{}",
            name.replace('~', "~0").replace('/', "~1")
        );
        let view = PropertyView {
            name,
            schema: prop,
            pointer: &p,
            siblings: &siblings,
            location: locator.at(&p),
        };
        out.extend(PROPERTY_RULES.iter().filter_map(|rule| rule.check(&view)));
        walk(locator, prop, &p, out);
    }
}
