import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { formatCost, formatTokens } from "@/lib/format";
import { languageFor } from "@/lib/language";
import { selectErrorCounts, selectPendingCount } from "@/store/selectors";
import { useAppStore } from "@/store/useAppStore";

interface ItemProps {
  children: ReactNode;
  onClick?: () => void;
  title?: string;
  bold?: boolean;
  warn?: boolean;
}

function Item({ children, onClick, title, bold, warn }: ItemProps) {
  const cls = cn(
    "px-[10px] h-full flex items-center whitespace-nowrap",
    onClick && "cursor-pointer hover:bg-black/15",
    bold && "font-bold",
    warn && "bg-black/25",
  );
  if (onClick) {
    return (
      <button type="button" title={title} onClick={onClick} className={cls}>
        {children}
      </button>
    );
  }
  return (
    <span title={title} className={cls}>
      {children}
    </span>
  );
}

export default function StatusBar() {
  const projectRoot = useAppStore((s) => s.projectRoot);
  const git = useAppStore((s) => s.git);
  const context = useAppStore((s) => s.context);
  const statusMessage = useAppStore((s) => s.statusMessage);
  const cursor = useAppStore((s) => s.cursor);
  const activeFile = useAppStore((s) => s.activeFile);
  const usage = useAppStore((s) => s.usage);
  const architectModel = useAppStore((s) => s.settings.models.architect);
  const activeModel = useAppStore(
    (s) => s.sessions.find((x) => x.id === s.activeSessionId)?.model,
  );
  // Select primitives (not objects) so the component only re-renders on change.
  const errors = useAppStore((s) => selectErrorCounts(s).errors);
  const warnings = useAppStore((s) => selectErrorCounts(s).warnings);
  const pendingCount = useAppStore(selectPendingCount);
  const runningAgents = useAppStore(
    (s) => s.sessions.filter((x) => x.state === "running").length,
  );
  const setMainTab = useAppStore((s) => s.setMainTab);
  const toggleTerminal = useAppStore((s) => s.toggleTerminal);

  const enabled = context.files.filter((f) => f.enabled);
  const loaded = enabled.filter((f) => f.loaded).length;
  const contextWarn = projectRoot !== null && enabled.length > 0 && loaded < enabled.length;

  const branch = projectRoot ? `${git.branch || "(no git)"}${git.dirty ? "*" : ""}` : "no project";
  const language = activeFile ? languageFor(activeFile).label : null;
  const model = activeModel ?? architectModel;

  return (
    <footer className="h-6 flex items-center justify-between bg-primary text-black text-[11px] shrink-0 select-none">
      <div className="flex h-full items-center shrink-0">
        <Item title="Git branch">⎇ {branch}</Item>
        <Item title="Errors and warnings (open terminal)" onClick={() => toggleTerminal(true)}>
          ✕ {errors}&nbsp;&nbsp;⚠ {warnings}
        </Item>
        <Item
          title={contextWarn ? "Some context files are missing" : "Context files loaded"}
          onClick={() => setMainTab("arch")}
          warn={contextWarn}
        >
          ◇ Context {loaded}/{enabled.length}
        </Item>
        <Item title="Running agents" onClick={() => setMainTab("agents")}>
          ⚡ {runningAgents} {runningAgents === 1 ? "agent" : "agents"}
        </Item>
        <Item
          title="Files waiting for your review"
          onClick={() => setMainTab("files")}
          bold={pendingCount > 0}
        >
          {pendingCount} to review
        </Item>
      </div>

      <span className="flex-1 min-w-0 px-2 text-center truncate" title={statusMessage}>
        {statusMessage || "Ready"}
      </span>

      <div className="flex h-full items-center shrink-0">
        {activeFile && (
          <Item title="Cursor position">
            Ln {cursor.line}, Col {cursor.col}
          </Item>
        )}
        <Item title="Indentation">Spaces: 2</Item>
        <Item title="Encoding">UTF-8</Item>
        {language && <Item title="Language">{language}</Item>}
        <Item title="Model" onClick={() => setMainTab("settings")}>
          {model}
        </Item>
        <Item title="Tokens used and cost this project">
          {formatTokens(usage.inputTokens + usage.outputTokens)} tok · {formatCost(usage.costUsd)}
        </Item>
        <Item title="Settings" onClick={() => setMainTab("settings")}>
          ⚙
        </Item>
      </div>
    </footer>
  );
}