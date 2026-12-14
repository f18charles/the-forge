import { cn } from "@/lib/cn";
import { useAppStore } from "@/store/useAppStore";
import { getBridge } from "@/bridge";

export default function ContextFileList() {
  const context = useAppStore((s) => s.context);
  const selected = useAppStore((s) => s.selectedContextFile);
  const setSelected = useAppStore((s) => s.setSelectedContextFile);
  const applyEvent = useAppStore((s) => s.applyEvent);

  const move = async (index: number, dir: -1 | 1) => {
    const next = [...context.files];
    const target = index + dir;
    if (target < 0 || target >= next.length) return;
    const tmp = next[index];
    next[index] = next[target];
    next[target] = tmp;
    try {
      const status = await getBridge().reorderContextFiles(next.map((f) => f.name));
      applyEvent("forge://context_status_changed", status);
    } catch {
      /* ignore */
    }
  };

  return (
    <div className="w-56 shrink-0 bg-panel border-r border-line flex flex-col">
      <div className="px-3 py-2 text-[11px] tracking-widest text-muted">
        PROJECT CONTEXT
      </div>
      <div className="flex-1 overflow-auto px-1 pb-2">
        {context.files.map((f, i) => (
          <div
            key={f.name}
            className={cn(
              "flex items-center gap-2 px-2 py-1.5 rounded cursor-pointer",
              selected === f.name ? "bg-primary/15 text-white" : "text-[#c8c8c8] hover:bg-white/5",
            )}
            onClick={() => setSelected(f.name)}
          >
            <span className="text-faint text-[11px] w-3">{f.order + 1}</span>
            <span className="font-mono text-[12px] truncate">{f.name}</span>
            <span
              className={cn(
                "w-2 h-2 rounded-full ml-auto",
                f.loaded ? "bg-secondary" : "bg-error",
              )}
            />
            <div className="flex flex-col leading-none">
              <button
                className="text-[9px] text-faint hover:text-white"
                onClick={(e) => {
                  e.stopPropagation();
                  void move(i, -1);
                }}
                aria-label="Move up"
              >
                ▲
              </button>
              <button
                className="text-[9px] text-faint hover:text-white"
                onClick={(e) => {
                  e.stopPropagation();
                  void move(i, 1);
                }}
                aria-label="Move down"
              >
                ▼
              </button>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}