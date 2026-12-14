/**
 * In-page mock of the Tauri IPC layer used by the Playwright tests.
 * Mirrors the shared `forge-core` protocol plus the workbench filesystem
 * commands. Installed with `page.addInitScript(installMockTauri)`.
 */

export function installMockTauri(): void {
  const w = window as unknown as Record<string, any>;

  const disk = new Map<string, string>([
    ["AGENTS.md", "# Agents\n\nContext gate rules for the spike.\n"],
    ["README.md", "# Demo project\n\nUsed by the workbench Playwright tests.\n"],
    ["package.json", '{ "name": "demo", "private": true }\n'],
    ["src/main.ts", "export const answer: number = 42\nconsole.log(answer)\n"],
    ["src/notes.md", "# Notes\n\nAn existing editable file.\n"],
    [".forge/rules.toml", "mode = \"hard\"\n"],
    [".forge/context/AGENTS.md", "# Rule\n"],
  ]);

  type Kind = "new" | "modified" | "deleted";
  interface Staged {
    path: string;
    kind: Kind;
    original: string | null;
    originalHash: string | null;
    content: string;
  }
  const staged = new Map<string, Staged>();
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  const callbacks = new Map<number, (arg: any) => void>();
  const listeners = new Map<string, Map<number, number>>(); // event -> handlerId -> eventId
  let callbackId = 0;
  let eventIdSeq = 0;
  let failNextAccept = false;
  let lastTerminalId = "";

  const hash = (text: string): string => {
    let h = 0x811c9dc5;
    for (let i = 0; i < text.length; i++) {
      h ^= text.charCodeAt(i);
      h = Math.imul(h, 0x01000193) >>> 0;
    }
    return h.toString(16).padStart(8, "0").repeat(8);
  };

  const clone = <T,>(v: T): T => JSON.parse(JSON.stringify(v));
  const now = () => Date.now();
  const pending = (entry: Staged) => ({
    path: entry.path,
    kind: entry.kind,
    status: "pending",
    sessionId: "spike",
    originalHash: entry.originalHash,
    proposedHash: hash(entry.content),
    additions: Math.max(1, entry.content.split("\n").length),
    deletions: entry.original ? entry.original.split("\n").length : 0,
    mentionedInSummary: true,
  });

  const settings = {
    provider: "deepseek",
    providers: [
      {
        id: "deepseek",
        name: "DeepSeek",
        kind: "openai",
        baseUrl: "https://api.deepseek.com",
        headers: {},
        apiKeySet: false,
        models: [
          { id: "deepseek-v4-pro", name: "DeepSeek V4 Pro", contextWindow: 128000, supportsTools: true, supportsReasoning: true },
          { id: "deepseek-flash", name: "DeepSeek Flash", contextWindow: 128000, supportsTools: true, supportsReasoning: false },
        ],
      },
    ],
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

  const contextFiles = ["AGENTS.md", "skills.md", "ARCHITECTURE.md", "conventions.md"].map((name, i) => ({
    name,
    path: `context/${name}`,
    order: i,
    enabled: true,
    loaded: true,
  }));

  const snap: any = {
    projectRoot: "/workspace",
    projectName: "workspace",
    git: { branch: "main", dirty: false },
    sessions: [],
    transcripts: {},
    pending: [],
    conflicts: [],
    processes: [],
    errors: [],
    usage: {
      inputTokens: 0,
      outputTokens: 0,
      costUsd: 0,
      estimated: false,
      breakdown: {
        systemPrompt: 0,
        contextBundle: 0,
        history: 0,
        toolOutputs: 0,
        fileReads: 0,
        userMessages: 0,
        output: 0,
        reasoning: 0,
        estimated: false,
      },
    },
    usageBreakdown: {
      systemPrompt: 0,
      contextBundle: 0,
      history: 0,
      toolOutputs: 0,
      fileReads: 0,
      userMessages: 0,
      output: 0,
      reasoning: 0,
      estimated: false,
    },
    context: { files: contextFiles, allLoaded: true, tokens: 512, mode: "hard" },
    settings,
    arch: { nodes: [], edges: [] },
  };

  const emit = (event: string, payload: unknown) => {
    const set = listeners.get(event);
    if (!set) return;
    for (const [handlerId, eventId] of set) {
      const cb = callbacks.get(handlerId);
      if (cb) cb({ event, id: eventId, payload });
    }
  };

  const notFound = (message: string) => {
    throw { code: "notFound", message };
  };
  const hashMismatch = (message: string) => {
    throw { code: "hashMismatch", message };
  };

  const dirEntries = (path: string) => {
    const rel = path.replace(/^\/+/, "");
    const prefix = rel ? rel + "/" : "";
    const names = new Map<string, boolean>();
    for (const key of disk.keys()) {
      if (!key.startsWith(prefix)) continue;
      const rest = key.slice(prefix.length);
      const slash = rest.indexOf("/");
      const name = slash === -1 ? rest : rest.slice(0, slash);
      names.set(name, names.get(name) === true || slash !== -1);
    }
    if (!rel) names.set("src", true);
    names.delete(".forge");
    names.delete(".git");
    return [...names.entries()]
      .map(([name, isDir]) => ({ name, isDir }))
      .sort((a, b) => Number(b.isDir) - Number(a.isDir) || a.name.localeCompare(b.name));
  };

  const listPending = () => [...staged.values()].map(pending);

  const invoke = async (cmd: string, args: Record<string, any> = {}) => {
    calls.push({ cmd, args });
    const rawPath = String(args.path ?? args.args?.path ?? "").replace(/^\/+/, "");
    const a = args.args ?? args;

    if (cmd === "__test_fail_next_accept") {
      failNextAccept = true;
      return null;
    }
    if (cmd === "report_ready") {
      console.log(`FORGE_READY ${args.ms}`);
      return null;
    }
    if (cmd === "report_error") {
      console.log(`FORGE_ERROR ${args.message}`);
      return null;
    }
    if (cmd.startsWith("plugin:event|listen")) {
      const event = String(args.event);
      const handlerId = Number(args.handler);
      const eventId = ++eventIdSeq;
      if (!listeners.has(event)) listeners.set(event, new Map());
      listeners.get(event)!.set(handlerId, eventId);
      return eventId;
    }
    if (cmd.startsWith("plugin:event|unlisten")) {
      for (const set of listeners.values()) {
        for (const [h, e] of [...set]) if (e === args.eventId) set.delete(h);
      }
      return null;
    }
    if (cmd.startsWith("plugin:window|")) {
      if (cmd.endsWith("is_decorated")) return false;
      if (cmd.endsWith("is_maximized")) return false;
      return null;
    }
    if (cmd.startsWith("plugin:dialog|")) {
      return "/workspace";
    }

    switch (cmd) {
      case "workspace_root":
        return "/workspace";
      case "get_snapshot":
        return clone({ ...snap, pending: listPending() });
      case "open_project":
        snap.projectRoot = String(a.path);
        snap.projectName = String(a.path).split("/").pop() || "project";
        return clone({ ...snap, pending: listPending() });
      case "list_dir":
        return dirEntries(String(a.path ?? "")).map((e) => ({
          name: e.name,
          path: `${a.path ? `${a.path}/` : ""}${e.name}`,
          isDir: e.isDir,
        }));
      case "read_file": {
        const content = disk.get(rawPath);
        if (content === undefined) notFound(`read ${rawPath}`);
        return { path: rawPath, content, hash: hash(content), language: "plaintext" };
      }
      case "fs_stat": {
        if (rawPath === ".forge" || rawPath.startsWith(".forge/")) {
          throw { code: "protectedPath", message: "Edit project rules in the Architecture tab" };
        }
        if (rawPath === "") return { isDir: true, size: 0 };
        if (disk.has(rawPath)) return { isDir: false, size: disk.get(rawPath)!.length };
        if (dirEntries(rawPath).length > 0) return { isDir: true, size: 0 };
        throw { code: "notFound", message: `stat ${rawPath}` };
      }
      case "fs_read_dir":
        return dirEntries(rawPath);
      case "fs_read_file": {
        if (rawPath === ".forge" || rawPath.startsWith(".forge/")) {
          throw { code: "protectedPath", message: "Edit project rules in the Architecture tab" };
        }
        const content = disk.get(rawPath);
        if (content === undefined) notFound(`read ${rawPath}`);
        return { content, hash: hash(content) };
      }
      case "fs_create_file": {
        if (disk.has(rawPath)) throw { code: "invalid", message: `file already exists: ${rawPath}` };
        disk.set(rawPath, "");
        emit("forge://fs_changed", { paths: [rawPath] });
        return null;
      }
      case "fs_create_dir":
        emit("forge://fs_changed", { paths: [rawPath] });
        return null;
      case "fs_rename": {
        const from = String(a.from ?? "");
        const to = String(a.to ?? "");
        if (!disk.has(from)) notFound(`rename source missing: ${from}`);
        disk.set(to, disk.get(from)!);
        disk.delete(from);
        emit("forge://fs_changed", { paths: [from, to] });
        return null;
      }
      case "fs_delete": {
        const permanent = Boolean(a.permanent);
        const target = rawPath;
        const keys = [...disk.keys()].filter((k) => k === target || k.startsWith(target + "/"));
        if (keys.length === 0) notFound(`delete target missing: ${target}`);
        // Mock trash succeeds unless the path is marked permanent-only.
        if (target.includes("trash-unavailable") && !permanent) {
          throw { code: "io", message: `could not move ${target} to the OS trash; confirm permanent delete` };
        }
        for (const k of keys) disk.delete(k);
        emit("forge://fs_changed", { paths: [target] });
        return null;
      }
      case "fs_copy": {
        const from = String(a.from ?? "");
        const to = String(a.to ?? "");
        const keys = [...disk.keys()].filter((k) => k === from || k.startsWith(from + "/"));
        if (keys.length === 0) notFound(`copy source missing: ${from}`);
        for (const k of keys) disk.set(to + k.slice(from.length), disk.get(k)!);
        emit("forge://fs_changed", { paths: [to] });
        return null;
      }
      case "fs_write_file": {
        const content = String(a.content ?? "");
        const expected = a.expectedHash as string | null | undefined;
        if (expected) {
          const current = disk.get(rawPath);
          if (current === undefined || hash(current) !== expected) {
            hashMismatch(`disk content for ${rawPath} changed since it was opened`);
          }
        }
        disk.set(rawPath, content);
        emit("forge://fs_changed", { paths: [rawPath] });
        return hash(content);
      }
      case "fs_reveal":
        return null;
      case "search_files": {
        const q = String(a.query ?? "").toLowerCase();
        const limit = Number(a.limit ?? 200);
        const stagedPaths = new Set(staged.keys());
        const all = new Set([...disk.keys(), ...staged.keys()]);
        const visible = [...all].filter(
          (p) => !p.startsWith(".forge/") && !p.startsWith(".git/") && !p.startsWith("node_modules/") && !p.startsWith("target/"),
        );
        const files = visible
          .filter((p) => p.toLowerCase().includes(q))
          .sort()
          .slice(0, limit)
          .map((path) => ({ path, staged: stagedPaths.has(path) }));
        return { files, truncated: visible.filter((p) => p.toLowerCase().includes(q)).length > limit };
      }
      case "search_text": {
        const pattern = String(a.pattern ?? "");
        const limit = Number(a.limit ?? 200);
        const flags = a.caseSensitive ? "" : "i";
        let re: RegExp;
        try {
          re = new RegExp(a.regex ? pattern : pattern.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), flags);
        } catch (e) {
          throw { code: "invalid", message: String(e) };
        }
        const matches: any[] = [];
        const all = new Set([...disk.keys(), ...staged.keys()]);
        for (const path of [...all].sort()) {
          if (
            path.startsWith(".forge/") ||
            path.startsWith(".git/") ||
            path.startsWith("node_modules/") ||
            path.startsWith("target/")
          ) {
            continue;
          }
          const entry = staged.get(path);
          const content = entry ? entry.content : disk.get(path)!;
          const isStaged = Boolean(entry);
          content.split("\n").forEach((line, i) => {
            const m = re.exec(line);
            if (m) {
              matches.push({
                path,
                line: i + 1,
                column: m.index + 1,
                text: line,
                staged: isStaged,
              });
            }
          });
        }
        return { matches: matches.slice(0, limit), truncated: matches.length > limit };
      }
      case "create_session": {
        const info = {
          id: `s-${++callbackId}`,
          name: String(a.name ?? "Session"),
          role: a.role ?? "architect",
          state: "idle",
          model: settings.models.builder.model,
          provider: settings.models.builder.provider,
          progress: 0,
          stepLabel: "",
          startedAt: now(),
        };
        snap.sessions = [...snap.sessions, info];
        snap.transcripts[info.id] = [];
        emit("forge://session_updated", info);
        return info;
      }
      case "send_prompt": {
        const sid = String(a.sessionId);
        const item = { type: "userMessage", id: `u-${now()}`, text: String(a.text), ts: now() };
        snap.transcripts[sid] = [...(snap.transcripts[sid] ?? []), item];
        emit("forge://transcript_appended", { sessionId: sid, item });
        return null;
      }
      case "stop_session":
      case "stop_all":
        for (const s of snap.sessions) {
          s.state = "idle";
          emit("forge://session_updated", s);
        }
        return null;
      case "list_staged":
        return listPending();
      case "get_staged_content": {
        const entry = staged.get(rawPath);
        if (!entry) notFound(`not staged: ${rawPath}`);
        return entry.content;
      }
      case "get_file_diff": {
        const entry = staged.get(rawPath);
        if (!entry) notFound(`no staged file: ${rawPath}`);
        return {
          path: entry.path,
          original: entry.original ?? "",
          proposed: entry.content,
          proposedHash: hash(entry.content),
          lines: [],
          additions: 1,
          deletions: 0,
        };
      }
      case "update_pending_file": {
        const entry = staged.get(rawPath);
        if (!entry) notFound(`no staged file: ${rawPath}`);
        entry.content = String(a.content ?? "");
        return pending(entry);
      }
      case "accept_file": {
        if (failNextAccept) {
          failNextAccept = false;
          hashMismatch(`staged content hash != reviewed ${a.contentHash}`);
        }
        const entry = staged.get(rawPath);
        if (!entry) notFound(`no staged file: ${rawPath}`);
        if (hash(entry.content) !== a.contentHash) {
          hashMismatch(`staged content hash != reviewed ${a.contentHash}`);
        }
        if (entry.kind === "deleted") disk.delete(rawPath);
        else disk.set(rawPath, entry.content);
        staged.delete(rawPath);
        return null;
      }
      case "reject_file":
        if (!staged.delete(rawPath)) notFound(`no staged file: ${rawPath}`);
        return null;
      case "dev_stage_file": {
        const existing = disk.get(rawPath);
        const entry: Staged = {
          path: rawPath,
          kind: existing === undefined ? "new" : "modified",
          original: existing ?? null,
          originalHash: existing === undefined ? null : hash(existing),
          content: String(args.content ?? ""),
        };
        staged.set(rawPath, entry);
        return pending(entry);
      }
      case "read_context_file":
        return `# ${a.name}\n\nContext content.\n`;
      case "write_context_file":
        return null;
      case "reorder_context_files":
        return clone(snap.context);
      case "get_arch_graph":
        return clone(snap.arch);
      case "get_settings":
        return clone(settings);
      case "save_settings":
        Object.assign(settings, a.settings);
        emit("forge://snapshot", clone({ ...snap, pending: listPending() }));
        return clone(settings);
      case "set_api_key":
        return clone({ ...settings, providers: settings.providers.map((p) => ({ ...p, apiKeySet: true })) });
      case "clear_api_key":
        return clone(settings);
      case "test_provider":
        return { ok: true, latencyMs: 12 };
      case "list_models":
        return clone(settings.providers[0].models);
      case "list_shell_profiles":
        return [
          { id: "bash", name: "Bash", path: "/bin/bash", args: [] },
          { id: "zsh", name: "Zsh", path: "/bin/zsh", args: [] },
        ];
      case "term_open": {
        const info = {
          id: `term-${++callbackId}`,
          label: String(a.label ?? "shell"),
          command: String(a.profileId ?? a.command ?? ""),
          state: "running",
          port: null,
          errorCount: 0,
          startedAt: now(),
        };
        lastTerminalId = info.id;
        snap.processes = [...snap.processes, info];
        emit("forge://process_updated", info);
        return info;
      }
      case "term_input": {
        emit("forge://terminal_output", {
          processId: a.processId,
          data: String(a.data ?? "") === "\u0003" ? "^C\r\n" : `echo:${String(a.data ?? "")}`,
        });
        return null;
      }
      case "term_resize":
        return null;
      case "term_close": {
        const proc = snap.processes.find((p: any) => p.id === a.processId);
        if (proc) {
          proc.state = "exited";
          emit("forge://process_updated", proc);
        }
        return null;
      }
      default:
        throw { code: "invalid", message: `unmocked command: ${cmd}` };
    }
  };

  w.__TAURI_INTERNALS__ = {
    invoke,
    transformCallback: (cb: (arg: any) => void) => {
      const id = ++callbackId;
      callbacks.set(id, cb);
      w[`_${id}`] = cb;
      return id;
    },
    unregisterCallback: (id: number) => {
      callbacks.delete(id);
      delete w[`_${id}`];
    },
    convertFileSrc: (p: string) => p,
    metadata: {
      currentWindow: { label: "main" },
      currentWebview: { label: "main", windowLabel: "main" },
    },
  };
  w.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: () => undefined,
    emit: () => undefined,
  };
  w.__FORGE_MOCK__ = {
    calls,
    disk,
    staged,
    hash,
    emit,
    get lastTerminalId() {
      return lastTerminalId;
    },
    reset: () => {
      staged.clear();
      failNextAccept = false;
    },
  };
}
