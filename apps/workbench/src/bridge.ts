import { invoke } from "@tauri-apps/api/core";

export interface PendingFile {
  path: string;
  kind: "new" | "modified" | "deleted";
  status: string;
  originalHash: string | null;
  proposedHash: string;
  additions: number;
  deletions: number;
}

export interface Stat {
  isDir: boolean;
  size: number;
}

export interface DirEntry {
  name: string;
  isDir: boolean;
}

/** Tauri rejects with the serialised `ForgeError` object; make it readable. */
export function formatError(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object") {
    const err = e as { code?: unknown; message?: unknown };
    if (typeof err.code === "string" && typeof err.message === "string") {
      return `${err.code}: ${err.message}`;
    }
    try {
      return JSON.stringify(e);
    } catch {
      /* fall through */
    }
  }
  return String(e);
}

export async function reportError(message: string): Promise<void> {
  return invoke<void>("report_error", { message });
}

export async function reportReady(ms: number): Promise<void> {
  return invoke<void>("report_ready", { ms });
}

export async function workspaceRoot(): Promise<string> {
  return invoke<string>("workspace_root");
}

export async function fsStat(path: string): Promise<Stat> {
  return invoke<Stat>("fs_stat", { path });
}

export async function fsReadDir(path: string): Promise<DirEntry[]> {
  return invoke<DirEntry[]>("fs_read_dir", { path });
}

export async function fsReadFile(path: string): Promise<string> {
  return invoke<string>("fs_read_file", { path });
}

export async function listStaged(): Promise<PendingFile[]> {
  return invoke<PendingFile[]>("list_staged");
}

export async function getStagedContent(path: string): Promise<string> {
  return invoke<string>("get_staged_content", { path });
}

export async function updatePendingFile(
  path: string,
  content: string,
): Promise<PendingFile> {
  return invoke<PendingFile>("update_pending_file", { path, content });
}

export async function acceptFile(
  path: string,
  contentHash: string,
): Promise<void> {
  return invoke<void>("accept_file", { path, contentHash });
}

export async function rejectFile(path: string): Promise<void> {
  return invoke<void>("reject_file", { path });
}

export async function devStageFile(
  path: string,
  content: string,
): Promise<PendingFile> {
  return invoke<PendingFile>("dev_stage_file", { path, content });
}
