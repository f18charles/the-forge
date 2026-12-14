import { create } from "zustand";
import type {
  ArchGraph,
  Conflict,
  ConflictDecision,
  ContextStatus,
  ErrorItem,
  FileContent,
  FileDiff,
  GitInfo,
  PendingFile,
  ProcessInfo,
  Role,
  SessionInfo,
  Settings,
  Snapshot,
  TranscriptItem,
  UsageInfo,
} from "@/types/protocol";
import { EVENT } from "@/types/protocol";
import { getBridge } from "@/bridge";
import type { ForgeError } from "@/types/protocol";

type MainTab = "agents" | "files" | "arch" | "settings";
type FileView = "edit" | "changes";

export interface AppState {
  // Server mirror.
  projectRoot: string | null;
  projectName: string;
  git: GitInfo;
  sessions: SessionInfo[];
  transcripts: Record<string, TranscriptItem[]>;
  pending: PendingFile[];
  conflicts: Conflict[];
  processes: ProcessInfo[];
  errors: ErrorItem[];
  usage: UsageInfo;
  context: ContextStatus;
  settings: Settings;
  arch: ArchGraph;

  // UI state.
  mainTab: MainTab;
  activeSessionId: string | null;
  openFiles: string[];
  activeFile: string | null;
  fileViewByPath: Record<string, FileView>;
  fileCache: Record<string, FileContent>;
  diffCache: Record<string, FileDiff>;
  drafts: Record<string, string>;
  terminalOpen: boolean;
  activeTerminalId: string | null;
  statusMessage: string;
  streaming: Record<string, string>;
  cursor: { line: number; col: number };
  selectedContextFile: string;
  dismissedErrors: string[];
  focusPrompt: number;

  // Actions.
  applySnapshot: (s: Snapshot) => void;
  applyEvent: (name: string, payload: any) => void;
  setMainTab: (t: MainTab) => void;
  setActiveSession: (id: string | null) => void;
  openFile: (path: string) => Promise<void>;
  closeFile: (path: string) => void;
  setDraft: (path: string, text: string) => void;
  setFileView: (path: string, v: FileView) => void;
  toggleTerminal: (open?: boolean) => void;
  setActiveTerminal: (id: string | null) => void;
  setStatus: (msg: string) => void;
  setCursor: (line: number, col: number) => void;
  setSelectedContextFile: (name: string) => void;
  dismissError: (id: string) => void;
  requestPromptFocus: () => void;

  sendPrompt: (text: string) => Promise<void>;
  createSession: (role: Role, name: string) => Promise<void>;
  acceptFile: (path: string) => Promise<void>;
  rejectFile: (path: string) => Promise<void>;
  resolveConflict: (id: string, decision: ConflictDecision) => Promise<void>;
  stopAll: () => Promise<void>;
  stopSession: (id: string) => Promise<void>;
  saveSettings: (s: Settings) => Promise<void>;
  openProject: (path: string) => Promise<void>;
  openProjectViaDialog: () => Promise<void>;
}

const emptySettings: Settings = {
  provider: "deepseek",
  providers: [],
  models: {
    architect: { provider: "deepseek", model: "deepseek-v4-pro" },
    builder: { provider: "deepseek", model: "deepseek-flash" },
  },
  reasoning: { architect: "high", builder: "off" },
  sessionBudgetUsd: 5,
  gateMode: "hard",
  rereadContext: true,
  approveShellCommands: true,
  protectedPaths: [],
  editor: { fontSize: 13, wordWrap: false, defaultView: "changes" },
  terminal: { defaultProfile: "" },
  theme: "materialDark",
};

const initialEmptyContext: ContextStatus = {
  files: [],
  allLoaded: false,
  tokens: 0,
  mode: "hard",
};

const draftTimers: Record<string, ReturnType<typeof setTimeout>> = {};

export const useAppStore = create<AppState>((set, get) => ({
  projectRoot: null,
  projectName: "",
  git: { branch: "", dirty: false },
  sessions: [],
  transcripts: {},
  pending: [],
  conflicts: [],
  processes: [],
  errors: [],
  usage: { inputTokens: 0, outputTokens: 0, costUsd: 0, estimated: false },
  context: initialEmptyContext,
  settings: emptySettings,
  arch: { nodes: [], edges: [] },

  mainTab: "agents",
  activeSessionId: null,
  openFiles: [],
  activeFile: null,
  fileViewByPath: {},
  fileCache: {},
  diffCache: {},
  drafts: {},
  terminalOpen: false,
  activeTerminalId: null,
  statusMessage: "Ready",
  streaming: {},
  cursor: { line: 1, col: 1 },
  selectedContextFile: "AGENTS.md",
  dismissedErrors: [],
  focusPrompt: 0,

  applySnapshot(s) {
    set({
      projectRoot: s.projectRoot,
      projectName: s.projectName,
      git: s.git,
      sessions: s.sessions,
      transcripts: s.transcripts,
      pending: s.pending,
      conflicts: s.conflicts,
      processes: s.processes,
      errors: s.errors,
      usage: s.usage,
      context: s.context,
      settings: s.settings,
      arch: s.arch,
      activeSessionId: s.sessions[0]?.id ?? null,
    });
  },

  applyEvent(name, payload) {
    switch (name) {
      case EVENT.snapshot:
        get().applySnapshot(payload as Snapshot);
        break;
      case EVENT.sessionUpdated: {
        const info = payload as SessionInfo;
        set((s) => ({
          sessions: s.sessions.some((x) => x.id === info.id)
            ? s.sessions.map((x) => (x.id === info.id ? info : x))
            : [...s.sessions, info],
        }));
        break;
      }
      case EVENT.transcriptAppended: {
        const p = payload as { sessionId: string; item: TranscriptItem };
        set((s) => {
          const arr = [...(s.transcripts[p.sessionId] ?? []), p.item];
          const streaming = { ...s.streaming };
          delete streaming[p.item.id];
          return { transcripts: { ...s.transcripts, [p.sessionId]: arr }, streaming };
        });
        break;
      }
      case EVENT.streamDelta: {
        const p = payload as { sessionId: string; itemId: string; text: string };
        set((s) => ({
          streaming: {
            ...s.streaming,
            [p.itemId]: (s.streaming[p.itemId] ?? "") + p.text,
          },
        }));
        break;
      }
      case EVENT.pendingChanged:
        set({ pending: payload as PendingFile[] });
        break;
      case EVENT.conflictRaised: {
        const c = payload as Conflict;
        set((s) => ({ conflicts: [...s.conflicts.filter((x) => x.id !== c.id), c] }));
        break;
      }
      case EVENT.conflictUpdated: {
        const c = payload as Conflict;
        set((s) => ({ conflicts: s.conflicts.map((x) => (x.id === c.id ? c : x)) }));
        break;
      }
      case EVENT.processUpdated: {
        const p = payload as ProcessInfo;
        set((s) => ({
          processes: s.processes.some((x) => x.id === p.id)
            ? s.processes.map((x) => (x.id === p.id ? p : x))
            : [...s.processes, p],
        }));
        break;
      }
      case EVENT.errorRaised: {
        const e = payload as ErrorItem;
        set((s) => ({ errors: [...s.errors.filter((x) => x.id !== e.id), e] }));
        break;
      }
      case EVENT.errorCleared: {
        const e = payload as { id: string };
        set((s) => ({ errors: s.errors.filter((x) => x.id !== e.id) }));
        break;
      }
      case EVENT.usageUpdated:
        set({ usage: payload as UsageInfo });
        break;
      case EVENT.contextStatusChanged:
        set({ context: payload as ContextStatus });
        break;
      case EVENT.archUpdated:
        set({ arch: payload as ArchGraph });
        break;
      case EVENT.gitUpdated:
        set({ git: payload as GitInfo });
        break;
      case EVENT.fsChanged: {
        // Trigger explorer refresh via pendingChanged consumer; no-op here.
        break;
      }
      case EVENT.terminalOutput:
        break; // handled by terminalBus in subscribe.ts
      default:
        break;
    }
  },

  setMainTab(t) {
    set({ mainTab: t });
  },
  setActiveSession(id) {
    set({ activeSessionId: id });
  },
  async openFile(path) {
    const bridge = getBridge();
    const nextOpen = get().openFiles.includes(path)
      ? get().openFiles
      : [...get().openFiles, path];
    const pending = get().pending.find((p) => p.path === path);
    const kind = pending?.kind;
    const remembered = get().fileViewByPath[path];
    const view: FileView =
      remembered ??
      (kind === "modified" ? get().settings.editor.defaultView : "edit");
    set({
      openFiles: nextOpen,
      activeFile: path,
      mainTab: "files",
      fileViewByPath: { ...get().fileViewByPath, [path]: view },
    });
    try {
      const content = await bridge.readFile(path);
      set((s) => ({ fileCache: { ...s.fileCache, [path]: content } }));
      if (pending) {
        const diff = await bridge.getFileDiff(path);
        set((s) => ({ diffCache: { ...s.diffCache, [path]: diff } }));
      }
    } catch (e) {
      const err = e as ForgeError;
      set({ statusMessage: err.message ?? "Could not open file" });
    }
  },
  closeFile(path) {
    const rest = get().openFiles.filter((p) => p !== path);
    set({
      openFiles: rest,
      activeFile: get().activeFile === path ? rest[rest.length - 1] ?? null : get().activeFile,
    });
  },
  setDraft(path, text) {
    set((s) => ({ drafts: { ...s.drafts, [path]: text } }));
    const pending = get().pending.find((p) => p.path === path);
    if (!pending) return;
    if (draftTimers[path]) clearTimeout(draftTimers[path]);
    draftTimers[path] = setTimeout(async () => {
      try {
        const bridge = getBridge();
        await bridge.updatePendingFile(path, text);
        const diff = await bridge.getFileDiff(path);
        set((s) => ({ diffCache: { ...s.diffCache, [path]: diff } }));
      } catch (e) {
        const err = e as ForgeError;
        set({ statusMessage: err.message });
      }
    }, 400);
  },
  setFileView(path, v) {
    set((s) => ({ fileViewByPath: { ...s.fileViewByPath, [path]: v } }));
  },
  toggleTerminal(open) {
    const next = open ?? !get().terminalOpen;
    set({ terminalOpen: next });
  },
  setActiveTerminal(id) {
    set({ activeTerminalId: id });
  },
  setStatus(msg) {
    set({ statusMessage: msg });
  },
  setCursor(line, col) {
    set({ cursor: { line, col } });
  },
  setSelectedContextFile(name) {
    set({ selectedContextFile: name });
  },
  dismissError(id) {
    set((s) => ({ dismissedErrors: [...s.dismissedErrors, id] }));
  },
  requestPromptFocus() {
    set((s) => ({ focusPrompt: s.focusPrompt + 1 }));
  },

  async sendPrompt(text) {
    const sid = get().activeSessionId;
    if (!sid) return;
    try {
      await getBridge().sendPrompt(sid, text);
      set({ statusMessage: "Sent" });
    } catch (e) {
      set({ statusMessage: (e as ForgeError).message });
    }
  },
  async createSession(role, name) {
    try {
      const info = await getBridge().createSession(role, name);
      set((s) => ({
        sessions: [...s.sessions, info],
        activeSessionId: info.id,
        transcripts: { ...s.transcripts, [info.id]: [] },
        mainTab: "agents",
      }));
    } catch (e) {
      set({ statusMessage: (e as ForgeError).message });
    }
  },
  async acceptFile(path) {
    const diff = get().diffCache[path];
    if (!diff) {
      set({ statusMessage: "Open the diff first" });
      return;
    }
    try {
      await getBridge().acceptFile(path, diff.proposedHash);
      set({ statusMessage: `Accepted ${path}` });
    } catch (e) {
      const err = e as ForgeError;
      if (err.code === "hashMismatch") {
        try {
          const fresh = await getBridge().getFileDiff(path);
          set((s) => ({ diffCache: { ...s.diffCache, [path]: fresh } }));
        } catch {
          /* ignore */
        }
        set({ statusMessage: "File changed since you opened it — review again" });
      } else {
        set({ statusMessage: err.message });
      }
    }
  },
  async rejectFile(path) {
    try {
      await getBridge().rejectFile(path);
      set({ statusMessage: `Rejected ${path}` });
    } catch (e) {
      set({ statusMessage: (e as ForgeError).message });
    }
  },
  async resolveConflict(id, decision) {
    try {
      await getBridge().resolveConflict(id, decision);
    } catch (e) {
      set({ statusMessage: (e as ForgeError).message });
    }
  },
  async stopAll() {
    try {
      await getBridge().stopAll();
    } catch (e) {
      set({ statusMessage: (e as ForgeError).message });
    }
  },
  async stopSession(id) {
    try {
      await getBridge().stopSession(id);
    } catch (e) {
      set({ statusMessage: (e as ForgeError).message });
    }
  },
  async saveSettings(s) {
    try {
      const next = await getBridge().saveSettings(s);
      set({ settings: next });
    } catch (e) {
      set({ statusMessage: (e as ForgeError).message });
    }
  },
  async openProject(path) {
    try {
      const snap = await getBridge().openProject(path);
      get().applySnapshot(snap);
    } catch (e) {
      set({ statusMessage: (e as ForgeError).message });
    }
  },
  async openProjectViaDialog() {
    try {
      const path = await getBridge().pickProjectFolder();
      if (path) await get().openProject(path);
    } catch (e) {
      set({ statusMessage: (e as ForgeError).message });
    }
  },
}));