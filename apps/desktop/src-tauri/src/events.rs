use forge_core::Core;
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast::error::RecvError;

pub fn spawn_forwarder(app: AppHandle, core: &Core) {
    let mut rx = core.subscribe();
    tauri::async_runtime::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(event) => {
                    let name = event.name();
                    let payload = event.payload();
                    if let Err(e) = app.emit(name, payload) {
                        tracing::warn!("emit {name} failed: {e}");
                    }
                }
                Err(RecvError::Lagged(n)) => {
                    tracing::warn!("event bus lagged by {n}, requesting snapshot");
                    let _ = app.emit("forge://resync", serde_json::json!({ "lagged": n }));
                }
                Err(RecvError::Closed) => break,
            }
        }
    });
}