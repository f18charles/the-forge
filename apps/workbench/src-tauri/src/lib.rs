//! Spike-only Tauri shell for the VS Code workbench experiment.
//! Additive: reuses `forge-overlay` for the staged-file trust path. Read-only
//! filesystem access for the workbench; writes exist only through the overlay.

use forge_overlay::Overlay;
use std::path::PathBuf;
use std::sync::Mutex;

mod commands;

pub struct SpikeState {
    pub root: PathBuf,
    pub overlay: Mutex<Overlay>,
}

impl SpikeState {
    pub fn new(root: PathBuf) -> Self {
        Self {
            overlay: Mutex::new(Overlay::new(root.clone())),
            root,
        }
    }
}

fn root_from_env() -> PathBuf {
    std::env::var("FORGE_WORKSPACE")
        .map(PathBuf::from)
        .ok()
        .filter(|p| p.is_dir())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn run() {
    // Spec 14 §4: a blank WebKitGTK window on some Linux/Wayland setups is
    // worked around with these switches. Set FORGE_WEBKIT_COMPAT=1 to opt in.
    if std::env::var("FORGE_WEBKIT_COMPAT").as_deref() == Ok("1") {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
    }
    println!("FORGE_BOOT starting");
    let state = SpikeState::new(root_from_env());
    tauri::Builder::default()
        .manage(state)
        .invoke_handler(commands::handler())
        .run(tauri::generate_context!())
        .expect("error while running the workbench shell");
}
