//! Overlay: staging area for agent edits plus the accept/reject state machine.
//! The single write path from agent content to disk is `Overlay::accept`.

pub mod diff;
pub mod fsio;
pub mod hash;
pub mod overlay;
pub mod staged;

pub use diff::compute_diff;
pub use fsio::{atomic_write, read_to_string_opt, safe_join};
pub use hash::hash_content;
pub use overlay::Overlay;
pub use staged::StagedFile;
