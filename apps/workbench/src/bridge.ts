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

export interface FileText {
  content: string;
  hash: string;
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

export async function fsReadFile(path: string): Promise<FileText> {
  return invoke<FileText>("fs_read_file", { path });
}

export async function fsCreateFile(path: string): Promise<void> {
  return invoke<void>("fs_create_file", { args: { path } });
}

export async function fsCreateDir(path: string): Promise<void> {
  return invoke<void>("fs_create_dir", { args: { path } });
}

export async function fsRename(from: string, to: string): Promise<void> {
  return invoke<void>("fs_rename", { args: { from, to } });
}

export async function fsDelete(path: string, permanent = false): Promise<void> {
  return invoke<void>("fs_delete", { args: { path, permanent } });
}

export async function fsCopy(from: string, to: string): Promise<void> {
  return invoke<void>("fs_copy", { args: { from, to } });
}

export async function fsWriteFile(
  path: string,
  content: string,
  expectedHash?: string,
): Promise<string> {
  return invoke<string>("fs_write_file", { args: { path, content, expectedHash } });
}

export async function fsReveal(path: string): Promise<void> {
  return invoke<void>("fs_reveal", { args: { path } });
}

export async function listStaged(): Promise<PendingFile[]> {
  const snap = await invoke<{ pending: PendingFile[] }>("get_snapshot");
  return snap.pending;
}

export async function getStagedContent(path: string): Promise<string> {
  const file = await invoke<{ content: string }>("read_file", { args: { path } });
  return file.content;
}

export async function updatePendingFile(
  path: string,
  content: string,
): Promise<PendingFile> {
  return invoke<PendingFile>("update_pending_file", { args: { path, content } });
}
