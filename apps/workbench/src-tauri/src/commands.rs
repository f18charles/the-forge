use crate::SpikeState;
use forge_overlay::safe_join;
use forge_protocol::{ForgeError, PendingFile};
use serde::Serialize;
use std::path::Path;
use tauri::State;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stat {
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    pub is_dir: bool,
}

fn resolve(root: &Path, path: &str) -> Result<std::path::PathBuf, ForgeError> {
    safe_join(root, path)
}

/// `safe_join` rejects an empty path; the workspace root is the one allowed
/// exception (providers stat/read the folder itself).
fn resolve_dir(root: &Path, path: &str) -> Result<std::path::PathBuf, ForgeError> {
    if path.is_empty() {
        Ok(root.to_path_buf())
    } else {
        safe_join(root, path)
    }
}

/// Prints a boot failure so a headless run can explain a blank window.
#[tauri::command]
pub fn report_error(message: String) {
    println!("FORGE_ERROR {message}");
}

/// Prints the ready marker the measurement scripts wait for.
#[tauri::command]
pub fn report_ready(ms: u64) {
    println!("FORGE_READY {ms}");
}

#[tauri::command]
pub fn workspace_root(state: State<'_, SpikeState>) -> String {
    state.root.to_string_lossy().replace('\\', "/")
}

#[tauri::command]
pub fn fs_stat(state: State<'_, SpikeState>, path: String) -> Result<Stat, ForgeError> {
    let abs = resolve_dir(&state.root, &path)?;
    let meta =
        std::fs::metadata(&abs).map_err(|e| ForgeError::not_found(format!("stat {path}: {e}")))?;
    Ok(Stat {
        is_dir: meta.is_dir(),
        size: meta.len(),
    })
}

#[tauri::command]
pub fn fs_read_dir(
    state: State<'_, SpikeState>,
    path: String,
) -> Result<Vec<DirEntry>, ForgeError> {
    let abs = resolve_dir(&state.root, &path)?;
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&abs)
        .map_err(|e| ForgeError::io(format!("read_dir {path}: {e}")))?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if matches!(name.as_str(), "node_modules" | "target" | ".git" | ".forge") {
            continue;
        }
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        out.push(DirEntry { name, is_dir });
    }
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.cmp(&b.name)));
    Ok(out)
}

#[tauri::command]
pub fn fs_read_file(state: State<'_, SpikeState>, path: String) -> Result<String, ForgeError> {
    let abs = resolve(&state.root, &path)?;
    std::fs::read_to_string(&abs).map_err(|e| ForgeError::io(format!("read {path}: {e}")))
}

#[tauri::command]
pub fn list_staged(state: State<'_, SpikeState>) -> Result<Vec<PendingFile>, ForgeError> {
    Ok(state
        .overlay
        .lock()
        .map_err(|_| ForgeError::internal("overlay poisoned"))?
        .list())
}

#[tauri::command]
pub fn get_staged_content(
    state: State<'_, SpikeState>,
    path: String,
) -> Result<String, ForgeError> {
    let overlay = state
        .overlay
        .lock()
        .map_err(|_| ForgeError::internal("overlay poisoned"))?;
    overlay
        .read_through(&path)?
        .ok_or_else(|| ForgeError::not_found(format!("not staged: {path}")))
}

#[tauri::command]
pub fn update_pending_file(
    state: State<'_, SpikeState>,
    path: String,
    content: String,
) -> Result<PendingFile, ForgeError> {
    state
        .overlay
        .lock()
        .map_err(|_| ForgeError::internal("overlay poisoned"))?
        .update_by_user(&path, content)
}

#[tauri::command]
pub fn accept_file(
    state: State<'_, SpikeState>,
    path: String,
    content_hash: String,
) -> Result<(), ForgeError> {
    state
        .overlay
        .lock()
        .map_err(|_| ForgeError::internal("overlay poisoned"))?
        .accept(&path, &content_hash)
}

#[tauri::command]
pub fn reject_file(state: State<'_, SpikeState>, path: String) -> Result<(), ForgeError> {
    state
        .overlay
        .lock()
        .map_err(|_| ForgeError::internal("overlay poisoned"))?
        .reject(&path)
}

/// Dev-only: stage content without an agent so Check 3 can be exercised.
#[cfg(feature = "spike")]
#[tauri::command]
pub fn dev_stage_file(
    state: State<'_, SpikeState>,
    path: String,
    content: String,
) -> Result<PendingFile, ForgeError> {
    state
        .overlay
        .lock()
        .map_err(|_| ForgeError::internal("overlay poisoned"))?
        .stage(&path, content, "spike")
}

#[cfg(feature = "spike")]
macro_rules! handler_list {
    () => {
        tauri::generate_handler![
            report_error,
            report_ready,
            workspace_root,
            fs_stat,
            fs_read_dir,
            fs_read_file,
            list_staged,
            get_staged_content,
            update_pending_file,
            accept_file,
            reject_file,
            dev_stage_file,
        ]
    };
}

#[cfg(not(feature = "spike"))]
macro_rules! handler_list {
    () => {
        tauri::generate_handler![
            report_error,
            report_ready,
            workspace_root,
            fs_stat,
            fs_read_dir,
            fs_read_file,
            list_staged,
            get_staged_content,
            update_pending_file,
            accept_file,
            reject_file,
        ]
    };
}

pub fn handler<R: tauri::Runtime>() -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static
{
    handler_list!()
}
