import type { ReactNode } from "react";
import { useAppStore } from "@/store/useAppStore";
import {
  selectActiveSession,
  selectErrorCounts,
  selectPendingCount,
  selectRunningAgents,
} from "@/store/selectors";
import { languageFor } from "@/lib/language";
import { formatCost, formatTokens } from "@/lib/format";

function Item({
  children,
  onClick,
  className,
}: {
  children: ReactNode;
  onClick?: () => void;
  className?: string;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={
        "h-full px-[10px] hover:bg-black/15 whitespace-nowrap " +
        (className ?? "")
      }
    >
      {children}
    </button>
  );
}

export default function StatusBar() {
  const git = useAppStore((s) => s.git);
  const errors = useAppStore(selectErrorCounts);
  const context = useAppStore((s) => s.context);
  const agents = useAppStore(selectRunningAgents);
  const pendingCount = useAppStore(selectPendingCount);
  const statusMessage = useAppStore((s) => s.statusMessage);
  const cursor = useAppStore((s) => s.cursor);
  const activeFile = useAppStore((s) => s.activeFile);
  const usage = useAppStore((s) => s.usage);
  const settings = useAppStore((s) => s.settings);
  const activeSession = useAppStore(selectActiveSession);
  const setMainTab = useAppStore((s) => s.setMainTab);
  const toggleTerminal = useAppStore((s) => s.toggleTerminal);

  const loaded = context.files.filter((f) => f.loaded).length;
  const total = context.files.filter((f) => f.enabled).length;
  const lang = activeFile ? languageFor(activeFile).label : "Plain Text";
  const model = activeSession?.model ?? settings.models.architect.model;

  return (
    <footer className="flex items-center justify-between h-6 bg-primary text-black text-[11px] shrink-0 select-none">
      <div className="flex items-center h-full">
        <Item>
          ⎇ {git.branch}
          {git.dirty ? "*" : ""}
        </Item>
        <Item onClick={() => toggleTerminal(true)}>
          ✕ {errors.errors} ⚠ {errors.warnings}
        </Item>
        <Item
          onClick={() => setMainTab("arch")}
          className={context.allLoaded ? "" : "bg-black/20"}
        >
          ◇ Context {loaded}/{total}
        </Item>
        <Item onClick={() => setMainTab("agents")}>⚡ {agents.length} agents</Item>
        <Item onClick={() => setMainTab("files")}>
          <span className="font-bold">{pendingCount} to review</span>
        </Item>
      </div>
      <div className="flex-1 text-center truncate px-3">{statusMessage || "Ready"}</div>
      <div className="flex items-center h-full">
        <span className="px-[10px]">
          Ln {cursor.line}, Col {cursor.col}
        </span>
        <span className="px-[10px]">Spaces: 2</span>
        <span className="px-[10px]">UTF-8</span>
        <span className="px-[10px]">{lang}</span>
        <span className="px-[10px]">{model}</span>
        <span className="px-[10px]">
          {formatTokens(usage.inputTokens + usage.outputTokens)} tok ·{" "}
          {usage.estimated ? "~" : ""}
          {formatCost(usage.costUsd)}
        </span>
        <Item onClick={() => setMainTab("settings")} className="pr-3">
          ⚙
        </Item>
      </div>
    </footer>
  );
}
