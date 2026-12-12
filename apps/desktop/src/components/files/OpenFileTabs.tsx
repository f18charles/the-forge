import { cn } from "@/lib/cn";
import { fileName } from "@/lib/format";
import { useAppStore } from "@/store/useAppStore";

export default function OpenFileTabs() {
  const openFiles = useAppStore((s) => s.openFiles);
  const activeFile = useAppStore((s) => s.activeFile);
  const pending = useAppStore((s) => s.pending);
  const openFile = useAppStore((s) => s.openFile);
  const closeFile = useAppStore((s) => s.closeFile);

  return (
    <div className="flex bg-panel2 border-b border-line overflow-x-auto shrink-0">
      {openFiles.map((p) => {
        const isPending = pending.some((x) => x.path === p);
        const active = p === activeFile;
        return (
          <div
            key={p}
            className={cn(
              "flex items-center gap-1.5 px-3 py-2 text-[13px] border-b-2 border-transparent whitespace-nowrap cursor-pointer",
              active
                ? "text-primary border-primary"
                : "text-muted hover:text-text hover:bg-white/5",
            )}
            onClick={() => void openFile(p)}
          >
            <span>{fileName(p)}</span>
            {isPending && <span className="text-primary text-[10px]">●</span>}
            <button
              className="ml-2 text-faint hover:text-white"
              onClick={(e) => {
                e.stopPropagation();
                closeFile(p);
              }}
            >
              ✕
            </button>
          </div>
        );
      })}
    </div>
  );
}