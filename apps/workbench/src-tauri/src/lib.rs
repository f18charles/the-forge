//! Forge workbench Tauri shell: the primary desktop app.
//! Uses `forge-core` for all protocol commands; the VS Code workbench UI
//! talks to the same core as `apps/desktop`.

use forge_core::Core;
use state::AppState;
use std::path::PathBuf;
use tauri::Manager;

mod commands;
mod events;
mod state;

fn root_from_env() -> PathBuf {
    std::env::var("FORGE_WORKSPACE")
        .map(PathBuf::from)
        .ok()
        .filter(|p| p.is_dir())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn run() {
    // Spec 14 §4: opt-in WebKitGTK workaround for blank windows.
    if std::env::var("FORGE_WEBKIT_COMPAT").as_deref() == Ok("1") {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("forge=info")),
        )
        .init();

    println!("FORGE_BOOT starting");
    let core = Core::new();
    let root = root_from_env();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup({
            let core = core.clone();
            let root = root.clone();
            move |app| {
                match tauri::async_runtime::block_on(core.open_project(&root.to_string_lossy())) {
                    Ok(_) => {}
                    Err(e) => println!("FORGE_ERROR open_project: {}", e.message),
                }
                app.manage(AppState {
                    core: core.clone(),
                    root: root.clone(),
                });
                if std::env::var("FORGE_NATIVE_FRAME").as_deref() == Ok("1") {
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = win.set_decorations(true);
                    }
                }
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
