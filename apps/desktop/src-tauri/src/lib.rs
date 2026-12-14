mod commands;
mod events;
mod state;

use forge_core::Core;
use state::AppState;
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
                // Safety net for platforms where the frameless window misbehaves.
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
