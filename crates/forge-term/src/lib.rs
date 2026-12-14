//! Terminals and tasks: PTY-backed processes with streaming output,
//! error detection, and port discovery.

pub mod manager;
pub mod task;

pub use manager::TermManager;
pub use task::{CommandResult, OutputAnalyzer};
