import { cn } from "@/lib/cn";
import { languageFor } from "@/lib/language";
import { useAppStore } from "@/store/useAppStore";

export default function FileToolbar() {
  const activeFile = useAppStore((s) => s.activeFile);
  const fileView = useAppStore((s) => s.fileView);
  const setFileView = useAppStore((s) => s.setFileView);
  const diff = useAppStore((s) =>
    s.activeFile ? s.diffCache[s.activeFile] : undefined,
  );
  const pending = useAppStore((s) =>
    s.activeFile ? s.pending.find((p) => p.path === s.activeFile) : undefined,
  );

  if (!activeFile) return null;
  const changesEnabled = !!pending;
  const lang = languageFor(activeFile).label;

  return (
    <div className="flex items-center gap-3 px-4 py-1 bg-[#161616] border-b border-line text-[12px] shrink-0">
      <div className="flex rounded overflow-hidden border border-[#383838]">
        <button
          className={cn(
            "px-3 py-1",
            fileView === "edit" ? "bg-primary/20 text-primary" : "text-muted",
          )}
          onClick={() => setFileView("edit")}
        >
          Edit
        </button>
        <button
          className={cn(
            "px-3 py-1",
            fileView === "changes"
              ? "bg-primary/20 text-primary"
              : changesEnabled
                ? "text-muted"
                : "text-faint cursor-not-allowed",
          )}
          disabled={!changesEnabled}
          title={changesEnabled ? "" : "No pending changes"}
          onClick={() => changesEnabled && setFileView("changes")}
        >
          Changes
        </button>
      </div>
      {diff && (
        <>
          <span className="font-mono text-secondary">+{diff.additions}</span>
          <span className="font-mono text-error">−{diff.deletions}</span>
          <span className="text-faint">vs. original</span>
        </>
      )}
      <span className="ml-auto text-faint font-mono">{lang}</span>
    </div>
  );
}