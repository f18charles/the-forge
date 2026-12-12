import { useCallback, useEffect, useRef, useState } from "react";
import { getBridge } from "@/bridge";
import type { DirEntry } from "@/types/protocol";
import { useAppStore } from "@/store/useAppStore";
import FileTreeNode from "./FileTreeNode";

export default function FileTree() {
  const projectRoot = useAppStore((s) => s.projectRoot);
  const pending = useAppStore((s) => s.pending);
  const [rootChildren, setRootChildren] = useState<DirEntry[]>([]);
  const [children, setChildren] = useState<Record<string, DirEntry[]>>({});
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const reloadRoot = useCallback(async () => {
    if (!projectRoot) {
      setRootChildren([]);
      return;
    }
    try {
      const entries = await getBridge().listDir("");
      setRootChildren(entries);
    } catch {
      setRootChildren([]);
    }
  }, [projectRoot]);

  useEffect(() => {
    void reloadRoot();
  }, [reloadRoot]);

  useEffect(() => {
    if (!projectRoot) return;
    if (debounceRef.current) clearTimeout(debounceRef.current);
    debounceRef.current = setTimeout(() => {
      void reloadRoot();
      // Refresh expanded folders.
      for (const path of expanded) {
        void getBridge().listDir(path).then((entries) =>
          setChildren((c) => ({ ...c, [path]: entries })),
        );
      }
    }, 200);
    return () => {
      if (debounceRef.current) clearTimeout(debounceRef.current);
    };
  }, [pending, projectRoot, expanded]);

  const toggle = useCallback(
    async (path: string) => {
      setExpanded((prev) => {
        const next = new Set(prev);
        if (next.has(path)) next.delete(path);
        else next.add(path);
        return next;
      });
      if (!children[path]) {
        try {
          const entries = await getBridge().listDir(path);
          setChildren((c) => ({ ...c, [path]: entries }));
        } catch {
          /* ignore */
        }
      }
    },
    [children],
  );

  if (!projectRoot) {
    return <div className="px-3 py-2 text-[12px] text-faint">Open a project to begin</div>;
  }

  return (
    <div className="flex-1 overflow-auto px-1 pb-2 select-none">
      {rootChildren.map((entry) => (
        <FileTreeNode
          key={entry.path}
          entry={entry}
          depth={0}
          expanded={expanded}
          childrenMap={children}
          onToggle={toggle}
        />
      ))}
    </div>
  );
}