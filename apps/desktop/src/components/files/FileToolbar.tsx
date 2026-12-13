import { cn } from "@/lib/cn";
import { languageFor } from "@/lib/language";
import { useAppStore } from "@/store/useAppStore";
import type { FileKind } from "@/lib/fileKind";

export default function FileToolbar({ kind }: { kind: FileKind }) {
  const activeFile = useAppStore((s) => s.activeFile);
  const fileView = useAppStore((s) =>
    s.activeFile ? (s.fileViewByPath[s.activeFile] ?? "edit") : "edit",
  );
  const setFileView = useAppStore((s) => s.setFileView);
  const diff = useAppStore((s) =>
    s.activeFile ? s.diffCache[s.activeFile] : undefined,
  );
  const pending = useAppStore((s) =>
    s.activeFile ? s.pending.find((p) => p.path === s.activeFile) : undefined,
  );

  if (!activeFile) return null;
  const lang = languageFor(activeFile).label;
  const additions = diff?.additions ?? pending?.additions ?? 0;
  const deletions = diff?.deletions ?? pending?.deletions ?? 0;

  const caption =
    kind === "modified"
      ? "vs. original"
      : kind === "new"
        ? "every line is an addition"
        : kind === "deleted"
          ? "file will be removed"
          : "no pending changes";

  return (
    <div className="flex items-center gap-3 px-4 py-1 bg-[#161616] border-b border-line text-[12px] shrink-0">
      {kind === "modified" ? (
        <div className="flex rounded overflow-hidden border border-[#383838]">
          <button
            className={cn(
              "px-3 py-1",
              fileView === "edit" ? "bg-primary/20 text-primary" : "text-muted",
            )}
            onClick={() => setFileView(activeFile, "edit")}
          >
            Edit
          </button>
          <button
            className={cn(
              "px-3 py-1",
              fileView === "changes" ? "bg-primary/20 text-primary" : "text-muted",
            )}
            onClick={() => setFileView(activeFile, "changes")}
          >
            Changes
          </button>
        </div>
      ) : kind === "new" ? (
        <span className="rounded-full bg-secondary/20 text-secondary px-2 text-[10px] leading-4">
          NEW FILE
        </span>
      ) : kind === "deleted" ? (
        <span className="rounded-full bg-error/20 text-error px-2 text-[10px] leading-4">
          DELETED
        </span>
      ) : null}

      {kind !== "plain" && (
        <>
          <span className="font-mono text-secondary">+{additions}</span>
          <span className="font-mono text-error">−{deletions}</span>
        </>
      )}
      <span className="text-faint">{caption}</span>
      <span className="ml-auto text-faint font-mono">{lang}</span>
    </div>
  );
}