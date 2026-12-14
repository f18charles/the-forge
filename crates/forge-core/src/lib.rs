//! The façade: one object the app talks to. No Tauri here.

pub mod bus;
pub mod core;
pub mod git;
pub mod layers;
pub mod project;
pub mod search;
pub mod settings;
pub mod shell_profiles;
pub mod userfs;
pub mod watcher;

pub use core::Core;
