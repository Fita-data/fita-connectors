//! One [`Fixer`](super::fixer::Fixer) per kind of plan.

mod enum_variants;
mod files;
mod sequence;
mod serde_rename;
mod spec_value;
mod workspace_member;

pub use enum_variants::{add_variants, EnumVariantsFixer};
pub use files::{ReplaceTextFixer, WriteFileFixer};
pub use sequence::SequenceFixer;
pub use serde_rename::{rename_key, SerdeRenameFixer};
pub use spec_value::SpecValueFixer;
pub use workspace_member::WorkspaceMemberFixer;
