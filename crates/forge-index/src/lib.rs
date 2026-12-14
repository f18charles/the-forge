//! Project index: scans source files, extracts imports via tree-sitter, applies
//! `.forge/rules.toml`, and detects architecture violations.

pub mod conflict;
pub mod graph;
pub mod parser;
pub mod rules;
pub mod scanner;

pub use conflict::{check_staged, violation_to_conflict, Violation};
pub use graph::{ProjectIndex, ResolvedImport};
pub use rules::{Layer, Rules};
pub use scanner::Lang;
