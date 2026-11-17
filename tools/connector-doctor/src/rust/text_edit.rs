//! Byte-range replacements applied to a text, so the rest of the text keeps its formatting.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

impl TextEdit {
    pub fn insert(at: usize, text: impl Into<String>) -> Self {
        Self {
            start: at,
            end: at,
            text: text.into(),
        }
    }

    pub fn replace(start: usize, end: usize, text: impl Into<String>) -> Self {
        Self {
            start,
            end,
            text: text.into(),
        }
    }
}

/// Applies non-overlapping edits. Later edits are applied first so offsets stay valid.
pub fn apply_edits(text: &str, mut edits: Vec<TextEdit>) -> Result<String, String> {
    edits.sort_by(|a, b| b.start.cmp(&a.start).then(b.end.cmp(&a.end)));
    let mut out = text.to_string();
    let mut limit = usize::MAX;
    for e in edits {
        if e.end > limit {
            return Err("Two edits overlap in the same place".into());
        }
        out.replace_range(e.start..e.end, &e.text);
        limit = e.start;
    }
    Ok(out)
}
