use crate::state::AppState;
use forge_protocol::{
    AcceptFileArgs, ArchGraph, ClearApiKeyArgs, Conflict, ConflictDecision, ContextStatus,
    CreateSessionArgs, DirEntry, FileContent, FileDiff, ForgeError, FsCopyArgs, FsCreateDirArgs,
    FsCreateFileArgs, FsDeleteArgs, FsRenameArgs, FsRevealArgs, FsWriteFileArgs, ListDirArgs,
    ListModelsArgs, ModelInfo, OpenProjectArgs, PendingFile, ProcessInfo, ProviderTestResult,
    ReadContextFileArgs, ReadFileArgs, ReorderContextFilesArgs, ResolveConflictArgs,
    SaveSettingsArgs, SearchFilesArgs, SearchTextArgs, SendPromptArgs, SessionIdArgs, SessionInfo,
    SetApiKeyArgs, Settings, Snapshot, TermCloseArgs, TermInputArgs, TermOpenArgs, TermResizeArgs,
    TestProviderArgs, UpdatePendingFileArgs, WriteContextFileArgs,
};
use tauri::State;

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
) -> Result<Vec<DirEntry>, ForgeError> {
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

#[tauri::command(rename_all = "camelCase")]
pub async fn fs_create_file(
    state: State<'_, AppState>,
    args: FsCreateFileArgs,
) -> Result<(), ForgeError> {
    state.core.fs_create_file(&args.path).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn fs_create_dir(
    state: State<'_, AppState>,
    args: FsCreateDirArgs,
) -> Result<(), ForgeError> {
    state.core.fs_create_dir(&args.path).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn fs_rename(state: State<'_, AppState>, args: FsRenameArgs) -> Result<(), ForgeError> {
    state.core.fs_rename(&args.from, &args.to).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn fs_delete(state: State<'_, AppState>, args: FsDeleteArgs) -> Result<(), ForgeError> {
    state.core.fs_delete(&args.path, args.permanent).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn fs_copy(state: State<'_, AppState>, args: FsCopyArgs) -> Result<(), ForgeError> {
    state.core.fs_copy(&args.from, &args.to).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn fs_write_file(
    state: State<'_, AppState>,
    args: FsWriteFileArgs,
) -> Result<String, ForgeError> {
    state
        .core
        .fs_write_file(&args.path, &args.content, args.expected_hash.as_deref())
        .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn fs_reveal(state: State<'_, AppState>, args: FsRevealArgs) -> Result<(), ForgeError> {
    state.core.fs_reveal(&args.path).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn search_files(
    state: State<'_, AppState>,
    args: SearchFilesArgs,
) -> Result<forge_protocol::SearchFilesResult, ForgeError> {
    state.core.search_files(&args.query, args.limit).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn search_text(
    state: State<'_, AppState>,
    args: SearchTextArgs,
) -> Result<forge_protocol::SearchTextResult, ForgeError> {
    state
        .core
        .search_text(
            &args.pattern,
            args.regex,
            args.case_sensitive,
            args.include.as_deref(),
            args.exclude.as_deref(),
            args.limit,
        )
        .await
}

macro_rules! handler {
    () => {
        tauri::generate_handler![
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
            fs_create_file,
            fs_create_dir,
            fs_rename,
            fs_delete,
            fs_copy,
            fs_write_file,
            fs_reveal,
            search_files,
            search_text,
        ]
    };
}

pub fn handler<R: tauri::Runtime>() -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static
{
    handler!()
}
