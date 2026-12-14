//! Tauri commands: the shared protocol surface from `forge-core` plus the
//! read-only filesystem bridge used by the workbench `file:` provider.

use crate::AppState;
use forge_overlay::safe_join;
use forge_protocol::{
    AcceptFileArgs, ArchGraph, ClearApiKeyArgs, Conflict, ConflictDecision, ContextStatus,
    CreateSessionArgs, DirEntry as CoreDirEntry, FileContent, FileDiff, ForgeError, ListDirArgs,
    ListModelsArgs, ModelInfo, OpenProjectArgs, PendingFile, ProcessInfo, ProviderTestResult,
    ReadContextFileArgs, ReadFileArgs, ReorderContextFilesArgs, ResolveConflictArgs,
    SaveSettingsArgs, SendPromptArgs, SessionIdArgs, SessionInfo, SetApiKeyArgs, Settings,
    Snapshot, TermCloseArgs, TermInputArgs, TermOpenArgs, TermResizeArgs, TestProviderArgs,
    UpdatePendingFileArgs, WriteContextFileArgs,
};
use serde::Serialize;
use std::path::{Path, PathBuf};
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

fn resolve(root: &Path, path: &str) -> Result<PathBuf, ForgeError> {
    safe_join(root, path)
}

/// `safe_join` rejects an empty path; the workspace root is the one allowed
/// exception (providers stat/read the folder itself).
fn resolve_dir(root: &Path, path: &str) -> Result<PathBuf, ForgeError> {
    if path.is_empty() {
        Ok(root.to_path_buf())
    } else {
        safe_join(root, path)
    }
}

#[tauri::command]
pub fn report_error(message: String) {
    println!("FORGE_ERROR {message}");
}

#[tauri::command]
pub fn report_ready(ms: u64) {
    println!("FORGE_READY {ms}");
}

#[tauri::command]
pub fn workspace_root(state: State<'_, AppState>) -> String {
    state.root.to_string_lossy().replace('\\', "/")
}

#[tauri::command]
pub fn fs_stat(state: State<'_, AppState>, path: String) -> Result<Stat, ForgeError> {
    let abs = resolve_dir(&state.root, &path)?;
    let meta =
        std::fs::metadata(&abs).map_err(|e| ForgeError::not_found(format!("stat {path}: {e}")))?;
    Ok(Stat {
        is_dir: meta.is_dir(),
        size: meta.len(),
    })
}

#[tauri::command]
pub fn fs_read_dir(state: State<'_, AppState>, path: String) -> Result<Vec<DirEntry>, ForgeError> {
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
pub fn fs_read_file(state: State<'_, AppState>, path: String) -> Result<String, ForgeError> {
    let abs = resolve(&state.root, &path)?;
    std::fs::read_to_string(&abs).map_err(|e| ForgeError::io(format!("read {path}: {e}")))
}

// ---------- protocol commands (same names/shapes as apps/desktop) ----------

#[tauri::command(rename_all = "camelCase")]
pub async fn get_snapshot(state: State<'_, AppState>) -> Result<Snapshot, ForgeError> {
    state.core.snapshot()
}

#[tauri::command(rename_all = "camelCase")]
pub async fn open_project(
    state: State<'_, AppState>,
    args: OpenProjectArgs,
) -> Result<Snapshot, ForgeError> {
    state.core.open_project(&args.path).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn list_dir(
    state: State<'_, AppState>,
    args: ListDirArgs,
) -> Result<Vec<CoreDirEntry>, ForgeError> {
    state.core.list_dir(&args.path).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn read_file(
    state: State<'_, AppState>,
    args: ReadFileArgs,
) -> Result<FileContent, ForgeError> {
    state.core.read_file(&args.path).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn create_session(
    state: State<'_, AppState>,
    args: CreateSessionArgs,
) -> Result<SessionInfo, ForgeError> {
    state.core.create_session(args.role, &args.name).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn send_prompt(
    state: State<'_, AppState>,
    args: SendPromptArgs,
) -> Result<(), ForgeError> {
    state.core.send_prompt(&args.session_id, &args.text).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn stop_session(
    state: State<'_, AppState>,
    args: SessionIdArgs,
) -> Result<(), ForgeError> {
    state.core.stop_session(&args.session_id).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn stop_all(state: State<'_, AppState>) -> Result<(), ForgeError> {
    state.core.stop_all().await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_file_diff(
    state: State<'_, AppState>,
    args: forge_protocol::PathArgs,
) -> Result<FileDiff, ForgeError> {
    state.core.get_file_diff(&args.path).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn update_pending_file(
    state: State<'_, AppState>,
    args: UpdatePendingFileArgs,
) -> Result<PendingFile, ForgeError> {
    state
        .core
        .update_pending_file(&args.path, &args.content)
        .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn accept_file(
    state: State<'_, AppState>,
    args: AcceptFileArgs,
) -> Result<(), ForgeError> {
    state.core.accept_file(&args.path, &args.content_hash).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn reject_file(
    state: State<'_, AppState>,
    args: forge_protocol::PathArgs,
) -> Result<(), ForgeError> {
    state.core.reject_file(&args.path).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn resolve_conflict(
    state: State<'_, AppState>,
    args: ResolveConflictArgs,
) -> Result<Conflict, ForgeError> {
    let d: ConflictDecision = args.decision;
    state.core.resolve_conflict(&args.conflict_id, d).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn read_context_file(
    state: State<'_, AppState>,
    args: ReadContextFileArgs,
) -> Result<String, ForgeError> {
    state.core.read_context_file(&args.name).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn write_context_file(
    state: State<'_, AppState>,
    args: WriteContextFileArgs,
) -> Result<(), ForgeError> {
    state
        .core
        .write_context_file(&args.name, &args.content)
        .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn reorder_context_files(
    state: State<'_, AppState>,
    args: ReorderContextFilesArgs,
) -> Result<ContextStatus, ForgeError> {
    state.core.reorder_context_files(&args.order).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_arch_graph(state: State<'_, AppState>) -> Result<ArchGraph, ForgeError> {
    state.core.get_arch_graph().await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn term_open(
    state: State<'_, AppState>,
    args: TermOpenArgs,
) -> Result<ProcessInfo, ForgeError> {
    state
        .core
        .term_open(&args.label, &args.command, args.profile_id.as_deref())
        .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn term_input(state: State<'_, AppState>, args: TermInputArgs) -> Result<(), ForgeError> {
    state.core.term_input(&args.process_id, &args.data).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn term_resize(
    state: State<'_, AppState>,
    args: TermResizeArgs,
) -> Result<(), ForgeError> {
    state
        .core
        .term_resize(&args.process_id, args.cols, args.rows)
        .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn term_close(state: State<'_, AppState>, args: TermCloseArgs) -> Result<(), ForgeError> {
    state.core.term_close(&args.process_id).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn list_shell_profiles(
    state: State<'_, AppState>,
) -> Result<Vec<forge_protocol::ShellProfile>, ForgeError> {
    Ok(state.core.list_shell_profiles())
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings, ForgeError> {
    Ok(state.core.get_settings().await)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn save_settings(
    state: State<'_, AppState>,
    args: SaveSettingsArgs,
) -> Result<Settings, ForgeError> {
    state.core.save_settings(args.settings).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_api_key(
    state: State<'_, AppState>,
    args: SetApiKeyArgs,
) -> Result<Settings, ForgeError> {
    state.core.set_api_key(&args.provider_id, &args.key)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn clear_api_key(
    state: State<'_, AppState>,
    args: ClearApiKeyArgs,
) -> Result<Settings, ForgeError> {
    state.core.clear_api_key(&args.provider_id)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn test_provider(
    state: State<'_, AppState>,
    args: TestProviderArgs,
) -> Result<ProviderTestResult, ForgeError> {
    state
        .core
        .test_provider(&args.provider_id, &args.model_id)
        .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn list_models(
    state: State<'_, AppState>,
    args: ListModelsArgs,
) -> Result<Vec<ModelInfo>, ForgeError> {
    state.core.list_models(&args.provider_id).await
}

macro_rules! handler {
    () => {
        tauri::generate_handler![
            report_error,
            report_ready,
            workspace_root,
            fs_stat,
            fs_read_dir,
            fs_read_file,
            get_snapshot,
            open_project,
            list_dir,
            read_file,
            create_session,
            send_prompt,
            stop_session,
            stop_all,
            get_file_diff,
            update_pending_file,
            accept_file,
            reject_file,
            resolve_conflict,
            read_context_file,
            write_context_file,
            reorder_context_files,
            get_arch_graph,
            term_open,
            term_input,
            term_resize,
            term_close,
            list_shell_profiles,
            get_settings,
            save_settings,
            set_api_key,
            clear_api_key,
            test_provider,
            list_models,
        ]
    };
}

pub fn handler<R: tauri::Runtime>() -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static
{
    handler!()
}
