//! Tamper-evident append-only action log with a SHA-256 hash chain.

pub mod entry;
pub mod log;

pub use entry::{AuditEntry, AuditKind};
pub use log::{AuditLog, VerifyReport};
