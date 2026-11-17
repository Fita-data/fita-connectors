use super::{Renderer, Report};

/// The whole report as pretty JSON, for tools.
pub struct JsonRenderer;

impl Renderer for JsonRenderer {
    fn render(&self, report: &Report) -> String {
        serde_json::to_string_pretty(report).expect("a report always serializes")
    }
}
