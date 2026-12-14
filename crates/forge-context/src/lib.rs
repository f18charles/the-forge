//! Context gate: loads the project's context files in order and issues the only
//! token that unlocks code access for agents.

pub mod gate;
pub mod loader;
pub mod manifest;

pub use gate::{ContextBundle, ContextGate, ContextToken};
pub use loader::{
    estimate_tokens, load_all, read_context_file, write_context_file, LoadResult, LoadedFile,
};
pub use manifest::{load_manifest, save_manifest, ContextManifest, ContextSpec};
