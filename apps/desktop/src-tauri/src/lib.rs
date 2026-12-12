mod commands;
mod events;
mod state;

use forge_core::Core;
use state::AppState;
use std::sync::Arc;
use tauri::Manager;

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("forge=info")),
        )
        .init();

    let core = Core::new();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup({
            let core = core.clone();
            move |app| {
                app.manage(AppState { core: core.clone() });
                let handle = app.handle().clone();
                events::spawn_forwarder(handle, &core);
                Ok(())
            }
        })
        .invoke_handler(commands::handler())
        .on_window_event({
            let core = core.clone();
            move |_window, event| {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    core.shutdown();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Forge");
}