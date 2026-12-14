use forge_core::Core;
use std::path::PathBuf;
use std::sync::Arc;

pub struct AppState {
    pub core: Arc<Core>,
    pub root: PathBuf,
}
