//! Understanding Rust sources well enough to edit them in place.
//!
//! - [`source`]: a file with its text and span-to-offset mapping.
//! - [`text_edit`]: byte-range edits that keep the rest of the file as it is.
//! - [`case`]: serde's case conventions, one strategy per `rename_all` value.
//! - [`serde_attrs`]: what a `#[serde(...)]` attribute says about names.
//! - [`model`]: the fields and enums of a file with the JSON names serde gives them.
//! - [`test_code`]: which parts of a file are test code, and JSON keys written in it.

pub mod case;
pub mod model;
pub mod serde_attrs;
pub mod source;
pub mod test_code;
pub mod text_edit;
