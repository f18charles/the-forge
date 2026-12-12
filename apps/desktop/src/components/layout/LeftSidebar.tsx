import FileTree from "@/components/explorer/FileTree";
import { useAppStore } from "@/store/useAppStore";

export default function LeftSidebar() {
  const pending = useAppStore((s) => s.pending.length);
  return (
    <aside className="w-60 shrink-0 bg-panel border-r border-line flex flex-col">
      <div className="px-3 py-2 text-[11px] tracking-widest text-muted flex justify-between">
        <span>EXPLORER</span>
        <span className="text-muted">＋ ⟳</span>
      </div>
      <FileTree />
      <div className="border-t border-line px-3 py-2 text-[11px] text-muted">
        {pending} file{pending === 1 ? "" : "s"} awaiting review
      </div>
    </aside>
  );
}