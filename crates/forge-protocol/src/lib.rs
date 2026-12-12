//! Shared protocol for Forge: types, command args, event payloads, and errors.
//! No I/O, no logic. Every other crate depends on this one.

pub mod commands;
pub mod error;
pub mod events;
pub mod types;

pub use commands::*;
pub use error::{ErrorCode, ForgeError, ForgeResult};
pub use events::*;
pub use types::*;