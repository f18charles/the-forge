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
                    // The protocol has no resync event; the UI re-fetches the
                    // snapshot through getSnapshot when it sees a gap.
                    tracing::warn!("event bus lagged by {n} events");
                }
                Err(RecvError::Closed) => break,
            }
        }
    });
}
