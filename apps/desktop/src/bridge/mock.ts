import type {
  ArchGraph,
  Conflict,
  ConflictDecision,
  ContextStatus,
  DirEntry,
  FileContent,
  FileDiff,
  ForgeError,
  ModelInfo,
  PendingFile,
  ProcessInfo,
  ProviderTestResult,
  Role,
  SessionInfo,
  Settings,
  Snapshot,
} from "@/types/protocol";
import { EVENT } from "@/types/protocol";
import type { Bridge } from "./index";
import {
  conflictArch,
  fileContents,
  initialSnapshot,
  mockDiffFor,
  settings as seedSettings,
} from "./mockData";

type Listener = (payload: any) => void;

function hash(s: string): string {
  let h = 0;
  for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0;
  return (h >>> 0).toString(16);
}

function clone<T>(v: T): T {
  return JSON.parse(JSON.stringify(v));
}

export function createMockBridge(): Bridge {
  const listeners = new Map<string, Set<Listener>>();
  let snap: Snapshot = initialSnapshot();
  const streaming = new Map<string, string>();

  function emit(event: string, payload: any) {
    const set = listeners.get(event);
    if (set) for (const l of set) l(payload);
  }

  async function delay(ms = 30) {
    await new Promise((r) => setTimeout(r, ms));
  }

  return {
    async getSnapshot() {
      await delay();
      return clone(snap);
    },
    async pickProjectFolder() {
      return snap.projectRoot;
    },
    async openProject(path: string) {
      await delay();
      snap.projectRoot = path;
      snap.projectName = path.split("/").pop() || "project";
      return clone(snap);
    },
    async listDir(path: string) {
      await delay(10);
      const all = Object.keys(fileContents);
      const prefix = path ? `${path}/` : "";
      const seen = new Set<string>();
      const out: DirEntry[] = [];
      for (const p of all) {
        if (!p.startsWith(prefix)) continue;
        const rest = p.slice(prefix.length);
        const [head] = rest.split("/");
        if (seen.has(head)) continue;
        seen.add(head);
        const isDir = rest.includes("/");
        out.push({
          name: head,
          path: `${prefix}${head}`,
          isDir,
        });
      }
      // Merge pending new files at the top level of this directory.
      for (const pf of snap.pending) {
        if (pf.kind !== "new") continue;
        const parent = pf.path.includes("/") ? pf.path.slice(0, pf.path.lastIndexOf("/")) : "";
        if (parent === path && !out.some((e) => e.path === pf.path)) {
          out.push({ name: pf.path.split("/").pop()!, path: pf.path, isDir: false });
        }
      }
      out.sort((a, b) =>
        a.isDir === b.isDir ? a.name.localeCompare(b.name) : a.isDir ? -1 : 1,
      );
      return out;
    },
    async readFile(path: string) {
      await delay(10);
      const content = fileContents[path] ?? "";
      return {
        path,
        content,
        hash: hash(content),
        language: path.endsWith(".ts") ? "typescript" : "plaintext",
      } as FileContent;
    },
    async createSession(role: Role, name: string) {
      const info: SessionInfo = {
        id: `s-${Date.now()}`,
        name,
        role,
        state: "idle",
        model: seedSettings.models.builder.model,
        provider: seedSettings.models.builder.provider,
        progress: 0,
        stepLabel: "",
        startedAt: Date.now(),
      };
      snap.sessions = [...snap.sessions, info];
      snap.transcripts[info.id] = [];
      emit(EVENT.sessionUpdated, info);
      return info;
    },
    async sendPrompt(sessionId: string, text: string) {
      const item = { type: "userMessage" as const, id: `u-${Date.now()}`, text, ts: Date.now() };
      snap.transcripts[sessionId] = [...(snap.transcripts[sessionId] ?? []), item];
      emit(EVENT.transcriptAppended, { sessionId, item });
      // Simulated reply.
      const agentId = `a-${Date.now()}`;
      const full = "Understood. I'll plan this and stage files for your review.";
      streaming.set(agentId, "");
      const chunks = full.match(/.{1,4}/g) ?? [];
      for (const chunk of chunks) {
        await delay(50);
        const cur = (streaming.get(agentId) ?? "") + chunk;
        streaming.set(agentId, cur);
        emit(EVENT.streamDelta, { sessionId, itemId: agentId, text: chunk });
      }
      const final = { type: "agentMessage" as const, id: agentId, text: full, ts: Date.now() };
      snap.transcripts[sessionId] = [...(snap.transcripts[sessionId] ?? []), final];
      emit(EVENT.transcriptAppended, { sessionId, item: final });
      streaming.delete(agentId);
    },
    async stopSession(sessionId: string) {
      const s = snap.sessions.find((x) => x.id === sessionId);
      if (s) {
        s.state = "idle";
        emit(EVENT.sessionUpdated, s);
      }
    },
    async stopAll() {
      for (const s of snap.sessions) {
        s.state = "idle";
        emit(EVENT.sessionUpdated, s);
      }
    },
    async getFileDiff(path: string) {
      await delay(10);
      return mockDiffFor(path);
    },
    async updatePendingFile(path: string, content: string) {
      const pf = snap.pending.find((p) => p.path === path);
      if (!pf) {
        const err: ForgeError = { code: "notFound", message: `no staged file: ${path}` };
        throw err;
      }
      fileContents[path] = content;
      pf.proposedHash = hash(content);
      pf.status = "pending";
      emit(EVENT.pendingChanged, clone(snap.pending));
      return clone(pf);
    },
    async acceptFile(path: string, contentHash: string) {
      await delay(20);
      const pf = snap.pending.find((p) => p.path === path);
      if (!pf) {
        const err: ForgeError = { code: "notFound", message: `no pending file: ${path}` };
        throw err;
      }
      if (pf.proposedHash !== contentHash) {
        pf.status = "stale";
        emit(EVENT.pendingChanged, clone(snap.pending));
        const err: ForgeError = {
          code: "hashMismatch",
          message: "content changed since review",
        };
        throw err;
      }
      snap.pending = snap.pending.filter((p) => p.path !== path);
      emit(EVENT.pendingChanged, clone(snap.pending));
    },
    async rejectFile(path: string) {
      await delay(10);
      snap.pending = snap.pending.filter((p) => p.path !== path);
      emit(EVENT.pendingChanged, clone(snap.pending));
    },
    async resolveConflict(conflictId: string, decision: ConflictDecision) {
      await delay(10);
      const c = snap.conflicts.find((x) => x.id === conflictId) ?? { ...conflictArch };
      c.status =
        decision === "approve" ? "approved" : decision === "keep" ? "kept" : "discussing";
      if (!snap.conflicts.find((x) => x.id === conflictId)) snap.conflicts.push(c);
      emit(EVENT.conflictUpdated, c);
      return c as Conflict;
    },
    async readContextFile(name: string) {
      return fileContents[name] ?? "";
    },
    async writeContextFile(name: string, content: string) {
      fileContents[name] = content;
    },
    async reorderContextFiles(order: string[]) {
      const idx = (n: string) => order.indexOf(n);
      snap.context = {
        ...snap.context,
        files: [...snap.context.files]
          .sort((a, b) => idx(a.name) - idx(b.name))
          .map((f, i) => ({ ...f, order: i })),
      } as ContextStatus;
      emit(EVENT.contextStatusChanged, clone(snap.context));
      return snap.context;
    },
    async getArchGraph() {
      return clone(snap.arch);
    },
    async listShellProfiles() {
      return [
        { id: "bash", name: "Bash", path: "/bin/bash", args: [] },
        { id: "zsh", name: "Zsh", path: "/bin/zsh", args: [] },
      ];
    },
    async fsCreateFile(path: string) {
      fileContents[path] = "";
    },
    async fsCreateDir(_path: string) {},
    async fsRename(from: string, to: string) {
      if (from in fileContents) {
        fileContents[to] = fileContents[from];
        delete fileContents[from];
      }
    },
    async fsDelete(path: string) {
      delete fileContents[path];
    },
    async fsCopy(from: string, to: string) {
      if (from in fileContents) fileContents[to] = fileContents[from];
    },
    async fsWriteFile(path: string, content: string) {
      fileContents[path] = content;
      return hash(content);
    },
    async fsReveal(_path: string) {},
    async searchFiles(query: string, limit = 200) {
      const q = query.toLowerCase();
      const files = Object.keys(snap.pending.length ? { ...fileContents, ...Object.fromEntries(snap.pending.map((p) => [p.path, ""])) } : fileContents)
        .filter((p) => p.toLowerCase().includes(q))
        .slice(0, limit)
        .map((path) => ({ path, staged: snap.pending.some((p) => p.path === path) }));
      return { files, truncated: false };
    },
    async searchText(args: { pattern: string; regex?: boolean; caseSensitive?: boolean; limit?: number }) {
      const limit = args.limit ?? 200;
      const needle = args.pattern;
      const re = new RegExp(args.regex ? needle : needle.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), args.caseSensitive ? "" : "i");
      const matches: { path: string; line: number; column: number; text: string; staged: boolean }[] = [];
      for (const [path, content] of Object.entries(fileContents)) {
        content.split("\n").forEach((text, i) => {
          const m = re.exec(text);
          if (m) matches.push({ path, line: i + 1, column: m.index + 1, text, staged: snap.pending.some((p) => p.path === path) });
        });
      }
      return { matches: matches.slice(0, limit), truncated: matches.length > limit };
    },
    async termOpen(label: string, command: string, profileId?: string) {
      void profileId;
      const p: ProcessInfo = {
        id: `p-${Date.now()}`,
        label,
        command,
        state: "running",
        port: null,
        errorCount: 0,
        startedAt: Date.now(),
      };
      snap.processes = [...snap.processes, p];
      emit(EVENT.processUpdated, p);
      setTimeout(() => emit(EVENT.terminalOutput, { processId: p.id, data: "mock> " }), 50);
      return p;
    },
    async termInput(processId: string, data: string) {
      emit(EVENT.terminalOutput, { processId, data });
    },
    async termResize() {},
    async termClose(processId: string) {
      snap.processes = snap.processes.filter((p) => p.id !== processId);
    },
    async getSettings() {
      return clone(snap.settings);
    },
    async saveSettings(s: Settings) {
      snap.settings = {
        ...s,
        providers: s.providers.map((p) => ({
          ...p,
          apiKeySet:
            snap.settings.providers.find((q) => q.id === p.id)?.apiKeySet ?? p.apiKeySet,
        })),
      };
      return clone(snap.settings);
    },
    async setApiKey(providerId: string, key: string) {
      snap.settings = {
        ...snap.settings,
        providers: snap.settings.providers.map((p) =>
          p.id === providerId ? { ...p, apiKeySet: key.trim().length > 0 } : p,
        ),
      };
      return clone(snap.settings);
    },
    async clearApiKey(providerId: string) {
      snap.settings = {
        ...snap.settings,
        providers: snap.settings.providers.map((p) =>
          p.id === providerId ? { ...p, apiKeySet: false } : p,
        ),
      };
      return clone(snap.settings);
    },
    async testProvider(providerId: string, _modelId: string) {
      const provider = snap.settings.providers.find((p) => p.id === providerId);
      const result: ProviderTestResult = !provider
        ? {
            ok: false,
            latencyMs: 1,
            error: { kind: "badRequest", message: "unknown provider", hint: "Add the provider first." },
          }
        : provider.apiKeySet || ["ollama", "lmstudio"].includes(provider.id)
          ? { ok: true, latencyMs: 42 }
          : {
              ok: false,
              latencyMs: 5,
              error: {
                kind: "auth",
                message: "HTTP 401: invalid api key",
                hint: "Check the API key for this provider in Settings.",
              },
            };
      await delay(120);
      return result;
    },
    async listModels(providerId: string): Promise<ModelInfo[]> {
      await delay(80);
      const provider = snap.settings.providers.find((p) => p.id === providerId);
      if (!provider) {
        const err: ForgeError = { code: "notFound", message: `unknown provider: ${providerId}` };
        throw err;
      }
      if (provider.models.length > 0) return clone(provider.models);
      return [
        {
          id: "demo-model",
          name: "demo-model",
          contextWindow: null,
          supportsTools: true,
          supportsReasoning: false,
        },
      ];
    },
    async on(event: string, handler: (payload: any) => void) {
      let set = listeners.get(event);
      if (!set) {
        set = new Set();
        listeners.set(event, set);
      }
      set.add(handler);
      return () => set!.delete(handler);
    },
  };
}

// Keep ArchGraph imported for callers that narrow on it.
export type _Arch = ArchGraph;
export type _FileDiff = FileDiff;
export type _PendingFile = PendingFile;