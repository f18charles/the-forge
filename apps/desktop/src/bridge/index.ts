import type {
  ArchGraph,
  Conflict,
  ConflictDecision,
  ContextStatus,
  DirEntry,
  FileContent,
  FileDiff,
  PendingFile,
  ProcessInfo,
  ModelInfo,
  ProviderTestResult,
  Role,
  SessionInfo,
  Settings,
  ShellProfile,
  SearchFilesResult,
  SearchTextResult,
  Snapshot,
} from "@/types/protocol";
import { createTauriBridge } from "./tauri";
import { createMockBridge } from "./mock";

export interface Bridge {
  getSnapshot(): Promise<Snapshot>;
  pickProjectFolder(): Promise<string | null>;
  openProject(path: string): Promise<Snapshot>;
  listDir(path: string): Promise<DirEntry[]>;
  readFile(path: string): Promise<FileContent>;
  createSession(role: Role, name: string): Promise<SessionInfo>;
  sendPrompt(sessionId: string, text: string): Promise<void>;
  stopSession(sessionId: string): Promise<void>;
  stopAll(): Promise<void>;
  getFileDiff(path: string): Promise<FileDiff>;
  updatePendingFile(path: string, content: string): Promise<PendingFile>;
  acceptFile(path: string, contentHash: string): Promise<void>;
  rejectFile(path: string): Promise<void>;
  resolveConflict(conflictId: string, decision: ConflictDecision): Promise<Conflict>;
  readContextFile(name: string): Promise<string>;
  writeContextFile(name: string, content: string): Promise<void>;
  reorderContextFiles(order: string[]): Promise<ContextStatus>;
  getArchGraph(): Promise<ArchGraph>;
  termOpen(label: string, command: string, profileId?: string): Promise<ProcessInfo>;
  listShellProfiles(): Promise<ShellProfile[]>;
  fsCreateFile(path: string): Promise<void>;
  fsCreateDir(path: string): Promise<void>;
  fsRename(from: string, to: string): Promise<void>;
  fsDelete(path: string, permanent?: boolean): Promise<void>;
  fsCopy(from: string, to: string): Promise<void>;
  fsWriteFile(path: string, content: string, expectedHash?: string): Promise<string>;
  fsReveal(path: string): Promise<void>;
  searchFiles(query: string, limit?: number): Promise<SearchFilesResult>;
  searchText(args: {
    pattern: string;
    regex?: boolean;
    caseSensitive?: boolean;
    include?: string;
    exclude?: string;
    limit?: number;
  }): Promise<SearchTextResult>;
  termInput(processId: string, data: string): Promise<void>;
  termResize(processId: string, cols: number, rows: number): Promise<void>;
  termClose(processId: string): Promise<void>;
  getSettings(): Promise<Settings>;
  saveSettings(s: Settings): Promise<Settings>;
  setApiKey(providerId: string, key: string): Promise<Settings>;
  clearApiKey(providerId: string): Promise<Settings>;
  testProvider(providerId: string, modelId: string): Promise<ProviderTestResult>;
  listModels(providerId: string): Promise<ModelInfo[]>;
  on(event: string, handler: (payload: any) => void): Promise<() => void>;
}

let cached: Bridge | null = null;

export function getBridge(): Bridge {
  if (cached) return cached;
  const inTauri =
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window);
  cached = inTauri ? createTauriBridge() : createMockBridge();
  return cached;
}