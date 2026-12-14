/**
 * In-page mock of the Tauri IPC layer, backed by the same command semantics as
 * `apps/workbench/src-tauri/src/commands.rs` (in-memory disk + overlay).
 *
 * Installed with `page.addInitScript(installMockTauri)`, so it must be
 * self-contained: Playwright serialises the function body into the page.
 */

export function installMockTauri(): void {
  const w = window as unknown as Record<string, any>;

  const disk = new Map<string, string>([
    ["AGENTS.md", "# Agents\n\nContext gate rules for the spike.\n"],
    ["README.md", "# Demo project\n\nUsed by the workbench Playwright tests.\n"],
    ["package.json", '{ "name": "demo", "private": true }\n'],
    ["src/main.ts", 'export const answer: number = 42\nconsole.log(answer)\n'],
    ["src/notes.md", "# Notes\n\nAn existing editable file.\n"],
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
  let failNextAccept = false;
  let callbackId = 0;

  const hash = (text: string): string => {
    // FNV-1a; the real overlay uses SHA-256, tests only compare equality.
    let h = 0x811c9dc5;
    for (let i = 0; i < text.length; i++) {
      h ^= text.charCodeAt(i);
      h = Math.imul(h, 0x01000193) >>> 0;
    }
    return h.toString(16).padStart(8, "0").repeat(8);
  };

  const pending = (entry: Staged) => {
    const lines = entry.content.split("\n").length;
    const originalLines = (entry.original ?? "").split("\n").length;
    return {
      path: entry.path,
      kind: entry.kind,
      status: "pending",
      sessionId: "spike",
      originalHash: entry.originalHash,
      proposedHash: hash(entry.content),
      additions: entry.kind === "deleted" ? 0 : Math.max(1, lines - originalLines),
      deletions: entry.kind === "deleted" ? originalLines : 0,
      mentionedInSummary: false,
    };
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
    if (!rel) {
      names.set("src", true);
    }
    return [...names.entries()]
      .map(([name, isDir]) => ({ name, isDir }))
      .sort((a, b) => Number(b.isDir) - Number(a.isDir) || a.name.localeCompare(b.name));
  };

  const invoke = async (cmd: string, args: Record<string, any> = {}) => {
    calls.push({ cmd, args });
    const path = String(args.path ?? "").replace(/^\/+/, "");
    switch (cmd) {
      case "report_ready":
        console.log(`FORGE_READY ${args.ms}`);
        return null;
      case "report_error":
        console.log(`FORGE_ERROR ${args.message}`);
        return null;
      case "workspace_root":
        return "/workspace";
      case "fs_stat": {
        if (path === "") return { isDir: true, size: 0 };
        if (disk.has(path)) return { isDir: false, size: disk.get(path)!.length };
        if (dirEntries(path).length > 0) return { isDir: true, size: 0 };
        throw { code: "notFound", message: `stat ${path}` };
      }
      case "fs_read_dir":
        return dirEntries(path);
      case "fs_read_file": {
        const content = disk.get(path);
        if (content === undefined) notFound(`read ${path}`);
        return content;
      }
      case "list_staged":
        return [...staged.values()].map(pending);
      case "get_staged_content": {
        const entry = staged.get(path);
        if (!entry) notFound(`not staged: ${path}`);
        return entry.content;
      }
      case "update_pending_file": {
        const entry = staged.get(path);
        if (!entry) notFound(`no staged file: ${path}`);
        entry.content = String(args.content ?? "");
        return pending(entry);
      }
      case "accept_file": {
        if (failNextAccept) {
          failNextAccept = false;
          hashMismatch(`staged content hash ${hash(staged.get(path)?.content ?? "")} != reviewed ${args.contentHash}`);
        }
        const entry = staged.get(path);
        if (!entry) notFound(`no staged file: ${path}`);
        if (hash(entry.content) !== args.contentHash) {
          hashMismatch(`staged content hash != reviewed ${args.contentHash}`);
        }
        if (entry.kind === "deleted") disk.delete(path);
        else disk.set(path, entry.content);
        staged.delete(path);
        return null;
      }
      case "reject_file":
        if (!staged.delete(path)) notFound(`no staged file: ${path}`);
        return null;
      case "dev_stage_file": {
        const existing = disk.get(path);
        const entry: Staged = {
          path,
          kind: existing === undefined ? "new" : "modified",
          original: existing ?? null,
          originalHash: existing === undefined ? null : hash(existing),
          content: String(args.content ?? ""),
        };
        staged.set(path, entry);
        return pending(entry);
      }
      case "__test_fail_next_accept":
        failNextAccept = true;
        return null;
      case "__test_write_disk":
        disk.set(path, String(args.content ?? ""));
        return null;
      case "__test_edit_staged":
        return invoke("update_pending_file", args);
      default:
        throw { code: "invalid", message: `unmocked command: ${cmd}` };
    }
  };

  w.__TAURI_INTERNALS__ = {
    invoke,
    transformCallback: (cb: unknown) => {
      const id = ++callbackId;
      w[`_${id}`] = cb;
      return id;
    },
    unregisterCallback: (id: number) => {
      delete w[`_${id}`];
    },
    convertFileSrc: (p: string) => p,
  };
  w.__FORGE_MOCK__ = {
    calls,
    disk,
    staged,
    hash,
    reset: () => {
      staged.clear();
      failNextAccept = false;
    },
  };
}
