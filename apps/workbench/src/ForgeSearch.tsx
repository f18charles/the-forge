import { useEffect, useRef, useState } from "react";
import * as vscode from "vscode";
import { getBridge } from "@/bridge";
import type { SearchFile, TextMatch } from "@/types/protocol";
import { workspaceRoot } from "./bridge";
import { openStagedDiff } from "./workbench";

export type SearchMode = "files" | "text";

export function openSearch(mode: SearchMode): void {
  window.dispatchEvent(new CustomEvent("forge-search", { detail: mode }));
}

async function openPath(path: string, staged: boolean): Promise<void> {
  if (staged) {
    try {
      await openStagedDiff(path);
      return;
    } catch {
      /* fall through to the plain file */
    }
  }
  const root = (await workspaceRoot()).replace(/\/+$/, "");
  const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(`${root}/${path}`));
  await vscode.window.showTextDocument(doc);
}

export default function ForgeSearch({ mode, onClose }: { mode: SearchMode; onClose: () => void }) {
  const [query, setQuery] = useState("");
  const [regex, setRegex] = useState(false);
  const [caseSensitive, setCaseSensitive] = useState(false);
  const [files, setFiles] = useState<SearchFile[]>([]);
  const [matches, setMatches] = useState<TextMatch[]>([]);
  const [truncated, setTruncated] = useState(false);
  const [error, setError] = useState("");
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    inputRef.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  useEffect(() => {
    let cancelled = false;
    if (!query.trim()) {
      setFiles([]);
      setMatches([]);
      setTruncated(false);
      setError("");
      return;
    }
    const timer = window.setTimeout(async () => {
      try {
        const bridge = getBridge();
        if (mode === "files") {
          const res = await bridge.searchFiles(query.trim(), 200);
          if (cancelled) return;
          setFiles(res.files);
          setTruncated(res.truncated);
          setError("");
        } else {
          const res = await bridge.searchText({
            pattern: query,
            regex,
            caseSensitive,
            limit: 200,
          });
          if (cancelled) return;
          setMatches(res.matches);
          setTruncated(res.truncated);
          setError("");
        }
      } catch (e) {
        if (!cancelled) {
          setError(String((e as { message?: string })?.message ?? e));
          setFiles([]);
          setMatches([]);
        }
      }
    }, 100);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [query, mode, regex, caseSensitive]);

  return (
    <div
      className="fixed inset-0 z-[200] bg-black/40 flex items-start justify-center pt-24"
      onMouseDown={onClose}
    >
      <div
        data-testid={mode === "files" ? "forge-quick-open" : "forge-text-search"}
        className="w-[680px] max-h-[70vh] flex flex-col rounded-md border border-line bg-card text-text shadow-2xl"
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2 px-3 py-2 border-b border-line">
          <span className="text-[11px] text-faint uppercase">
            {mode === "files" ? "Quick Open" : "Search Text"}
          </span>
          <input
            ref={inputRef}
            className="flex-1 bg-transparent outline-none text-[13px] text-text"
            placeholder={mode === "files" ? "Search files by name…" : "Search text…"}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          {mode === "text" && (
            <>
              <label className="text-[11px] flex items-center gap-1">
                <input type="checkbox" checked={regex} onChange={(e) => setRegex(e.target.checked)} />
                .*
              </label>
              <label className="text-[11px] flex items-center gap-1">
                <input
                  type="checkbox"
                  checked={caseSensitive}
                  onChange={(e) => setCaseSensitive(e.target.checked)}
                />
                Aa
              </label>
            </>
          )}
        </div>
        <div className="overflow-auto p-1 max-h-[60vh]">
          {error && <div className="px-2 py-1 text-error text-[12px]">{error}</div>}
          {mode === "files" &&
            files.map((f) => (
              <button
                key={f.path}
                type="button"
                className="w-full text-left px-2 py-1 rounded hover:bg-white/10 text-[12px] font-mono flex items-center gap-2"
                onClick={() => void openPath(f.path, f.staged).then(onClose)}
              >
                <span className="flex-1 truncate">{f.path}</span>
                {f.staged && (
                  <span className="text-[10px] px-1 rounded bg-primary/30 text-primary">staged</span>
                )}
              </button>
            ))}
          {mode === "text" &&
            matches.map((m, i) => (
              <button
                key={`${m.path}:${m.line}:${m.column}:${i}`}
                type="button"
                className="w-full text-left px-2 py-1 rounded hover:bg-white/10 text-[12px] font-mono"
                onClick={() => void openPath(m.path, m.staged).then(onClose)}
              >
                <div className="flex items-center gap-2">
                  <span className="text-info">
                    {m.path}:{m.line}:{m.column}
                  </span>
                  {m.staged && (
                    <span className="text-[10px] px-1 rounded bg-primary/30 text-primary">staged</span>
                  )}
                </div>
                <div className="text-muted truncate">{m.text}</div>
              </button>
            ))}
          {truncated && (
            <div className="px-2 py-1 text-[11px] text-warn">Results truncated — refine the query.</div>
          )}
          {!error && query.trim() && files.length === 0 && matches.length === 0 && (
            <div className="px-2 py-2 text-faint text-[12px]">No results.</div>
          )}
        </div>
      </div>
    </div>
  );
}
