import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  ArchGraph,
  Conflict,
  ConflictDecision,
  ContextStatus,
  DirEntry,
  FileContent,
  FileDiff,
  ForgeError,
  PendingFile,
  ModelInfo,
  ProcessInfo,
  ProviderTestResult,
  Role,
  SessionInfo,
  Settings,
  Snapshot,
} from "@/types/protocol";
import type { Bridge } from "./index";

function normalize(err: unknown): ForgeError {
  if (err && typeof err === "object" && "code" in err && "message" in err) {
    return err as ForgeError;
  }
  return { code: "internal", message: String(err) };
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw normalize(e);
  }
}

export function createTauriBridge(): Bridge {
  return {
    getSnapshot: () => call("get_snapshot"),
    async pickProjectFolder() {
      const selected = await openDialog({ directory: true });
      return typeof selected === "string" ? selected : null;
    },
    openProject: (path) => call("open_project", { args: { path } }),
    listDir: (path) => call("list_dir", { args: { path } }),
    readFile: (path) => call("read_file", { args: { path } }),
    createSession: (role: Role, name: string) =>
      call("create_session", { args: { role, name } }),
    sendPrompt: (sessionId, text) => call("send_prompt", { args: { sessionId, text } }),
    stopSession: (sessionId) => call("stop_session", { args: { sessionId } }),
    stopAll: () => call("stop_all"),
    getFileDiff: (path) => call("get_file_diff", { args: { path } }),
    updatePendingFile: (path, content) =>
      call("update_pending_file", { args: { path, content } }),
    acceptFile: (path, contentHash) =>
      call("accept_file", { args: { path, contentHash } }),
    rejectFile: (path) => call("reject_file", { args: { path } }),
    resolveConflict: (conflictId, decision: ConflictDecision) =>
      call("resolve_conflict", { args: { conflictId, decision } }),
    readContextFile: (name) => call("read_context_file", { args: { name } }),
    writeContextFile: (name, content) =>
      call("write_context_file", { args: { name, content } }),
    reorderContextFiles: (order) => call("reorder_context_files", { args: { order } }),
    getArchGraph: () => call("get_arch_graph"),
    termOpen: (label, command, profileId) =>
      call("term_open", { args: { label, command, profileId } }),
    listShellProfiles: () => call("list_shell_profiles"),
    fsCreateFile: (path) => call("fs_create_file", { args: { path } }),
    fsCreateDir: (path) => call("fs_create_dir", { args: { path } }),
    fsRename: (from, to) => call("fs_rename", { args: { from, to } }),
    fsDelete: (path, permanent = false) => call("fs_delete", { args: { path, permanent } }),
    fsCopy: (from, to) => call("fs_copy", { args: { from, to } }),
    fsWriteFile: (path, content, expectedHash) =>
      call("fs_write_file", { args: { path, content, expectedHash } }),
    fsReveal: (path) => call("fs_reveal", { args: { path } }),
    searchFiles: (query, limit = 200) => call("search_files", { args: { query, limit } }),
    searchText: (args) =>
      call("search_text", {
        args: {
          pattern: args.pattern,
          regex: args.regex ?? false,
          caseSensitive: args.caseSensitive ?? false,
          include: args.include,
          exclude: args.exclude,
          limit: args.limit ?? 200,
        },
      }),
    termInput: (processId, data) => call("term_input", { args: { processId, data } }),
    termResize: (processId, cols, rows) =>
      call("term_resize", { args: { processId, cols, rows } }),
    termClose: (processId) => call("term_close", { args: { processId } }),
    getSettings: () => call("get_settings"),
    saveSettings: (settings: Settings) => call("save_settings", { args: { settings } }),
    setApiKey: (providerId, key) => call("set_api_key", { args: { providerId, key } }),
    clearApiKey: (providerId) => call("clear_api_key", { args: { providerId } }),
    testProvider: (providerId, modelId) =>
      call("test_provider", { args: { providerId, modelId } }),
    listModels: (providerId) => call("list_models", { args: { providerId } }),
    async on(event: string, handler: (payload: any) => void) {
      const unlisten = await listen(event, (e) => handler(e.payload));
      return unlisten;
    },
  };
}

// Type exports the tauri module uses are silenced via this tuple of used names.
export const _phantom: [Snapshot?, SessionInfo?, PendingFile?, FileDiff?, FileContent?, DirEntry?, Conflict?, ArchGraph?, ContextStatus?, ProcessInfo?, ModelInfo?, ProviderTestResult?] = [];