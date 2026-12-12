import { cn } from "@/lib/cn";
import Pill from "@/components/ui/Pill";
import type { DirEntry } from "@/types/protocol";
import { useAppStore } from "@/store/useAppStore";

function icon(entry: DirEntry): { label: string; tone: string } {
  if (entry.isDir) return { label: "▤", tone: "text-warn" };
  if (entry.name.endsWith(".ts")) return { label: "TS", tone: "text-info" };
  if (entry.name.endsWith(".json")) return { label: "{}", tone: "text-warn" };
  if (entry.name.endsWith(".md")) return { label: "M↓", tone: "text-primary" };
  if (entry.name.endsWith(".rs")) return { label: "RS", tone: "text-info" };
  return { label: "•", tone: "text-muted" };
}

export default function FileTreeNode({
  entry,
  depth,
  expanded,
  childrenMap,
  onToggle,
}: {
  entry: DirEntry;
  depth: number;
  expanded: Set<string>;
  childrenMap: Record<string, DirEntry[]>;
  onToggle: (path: string) => void;
}) {
  const pending = useAppStore((s) => s.pending.find((p) => p.path === entry.path));
  const activeFile = useAppStore((s) => s.activeFile);
  const openFile = useAppStore((s) => s.openFile);
  const setMainTab = useAppStore((s) => s.setMainTab);
  const isOpen = expanded.has(entry.path);
  const iconInfo = icon(entry);
  const isActive = activeFile === entry.path;

  const row = (
    <div
      className={cn(
        "flex items-center gap-1.5 px-2 py-[3px] rounded cursor-pointer",
        isActive ? "bg-primary/15 text-white" : "text-[#c8c8c8] hover:bg-white/5",
      )}
      style={{ paddingLeft: 8 + depth * 12 }}
      onClick={() => {
        if (entry.isDir) onToggle(entry.path);
        else {
          void openFile(entry.path);
          setMainTab("files");
        }
      }}
    >
      {entry.isDir ? (
        <span className="text-faint w-3">{isOpen ? "▾" : "▸"}</span>
      ) : (
        <span className="w-3" />
      )}
      <span className={cn("text-[11px]", iconInfo.tone)}>{iconInfo.label}</span>
      <span className="text-[12px] truncate">{entry.name}</span>
      {pending?.kind === "new" && (
        <Pill tone="secondary" className="ml-auto">
          NEW
        </Pill>
      )}
      {pending?.kind === "modified" && (
        <Pill tone="warn" className="ml-auto">
          M
        </Pill>
      )}
      {pending?.kind === "deleted" && (
        <Pill tone="error" className="ml-auto">
          D
        </Pill>
      )}
    </div>
  );

  return (
    <>
      {row}
      {entry.isDir && isOpen && (
        <div>
          {(childrenMap[entry.path] ?? []).map((child) => (
            <FileTreeNode
              key={child.path}
              entry={child}
              depth={depth + 1}
              expanded={expanded}
              childrenMap={childrenMap}
              onToggle={onToggle}
            />
          ))}
        </div>
      )}
    </>
  );
}