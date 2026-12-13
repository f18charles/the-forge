import type {
  Conflict,
  ErrorItem,
  PendingFile,
  SessionInfo,
  TranscriptItem,
} from "@/types/protocol";
import type { AppState } from "./useAppStore";
import { fileKind, type FileKind } from "@/lib/fileKind";

export function selectPendingCount(s: AppState): number {
  return s.pending.length;
}
export function selectFileKind(s: AppState, path: string | null): FileKind {
  if (!path) return "plain";
  return fileKind(s.pending.find((p) => p.path === path));
}
export function selectPendingByPath(s: AppState, path: string): PendingFile | undefined {
  return s.pending.find((p) => p.path === path);
}
export function selectActiveSession(s: AppState): SessionInfo | null {
  if (!s.activeSessionId) return null;
  return s.sessions.find((x) => x.id === s.activeSessionId) ?? null;
}
export function selectActiveTranscript(s: AppState): TranscriptItem[] {
  if (!s.activeSessionId) return [];
  return s.transcripts[s.activeSessionId] ?? [];
}
export function selectOpenConflict(s: AppState, sessionId: string): Conflict | undefined {
  return s.conflicts.find((c) => c.sessionId === sessionId && c.status === "open");
}
export function selectErrorCounts(s: AppState): { errors: number; warnings: number } {
  const live = s.errors.filter((e) => !s.dismissedErrors.includes(e.id));
  const errors = live.filter((e) => e.source !== "core").length;
  const warnings = s.conflicts.filter((c) => c.status === "open").length;
  return { errors, warnings };
}
export function selectRunningAgents(s: AppState): SessionInfo[] {
  return s.sessions.filter((x) => x.state === "running");
}
export function selectChangedFiles(
  s: AppState,
): { path: string; kind: PendingFile["kind"]; additions: number; deletions: number }[] {
  return s.pending.map((p) => ({
    path: p.path,
    kind: p.kind,
    additions: p.additions,
    deletions: p.deletions,
  }));
}

export function selectUndismissedErrors(s: AppState): ErrorItem[] {
  return s.errors.filter((e) => !s.dismissedErrors.includes(e.id));
}