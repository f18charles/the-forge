import { useState } from "react";
import { cn } from "@/lib/cn";
import Button from "@/components/ui/Button";
import type { Role, SessionState } from "@/types/protocol";
import { useAppStore } from "@/store/useAppStore";

function dotClass(state: SessionState): string {
  switch (state) {
    case "running":
      return "bg-secondary";
    case "queued":
    case "waitingForUser":
      return "bg-warn";
    case "error":
      return "bg-error";
    default:
      return "bg-faint";
  }
}

export default function SessionTabs() {
  const sessions = useAppStore((s) => s.sessions);
  const activeId = useAppStore((s) => s.activeSessionId);
  const setActiveSession = useAppStore((s) => s.setActiveSession);
  const createSession = useAppStore((s) => s.createSession);
  const [popover, setPopover] = useState(false);
  const [role, setRole] = useState<Role>("architect");
  const [name, setName] = useState("");

  const submit = () => {
    const trimmed = name.trim() || role.charAt(0).toUpperCase() + role.slice(1);
    void createSession(role, trimmed);
    setPopover(false);
    setName("");
    setRole("architect");
  };

  return (
    <div className="flex bg-panel2 border-b border-line overflow-x-auto shrink-0 relative">
      {sessions.map((s) => (
        <button
          key={s.id}
          className={cn(
            "flex items-center gap-1.5 px-3.5 py-2 text-[13px] border-b-2 border-transparent whitespace-nowrap",
            activeId === s.id
              ? "text-primary border-primary"
              : "text-muted hover:text-text hover:bg-white/5",
          )}
          onClick={() => setActiveSession(s.id)}
        >
          <span
            className={cn(
              "w-2 h-2 rounded-full",
              dotClass(s.state),
              s.state === "waitingForUser" && "animate-pulse",
            )}
          />
          {s.name}
        </button>
      ))}
      <button
        className="px-3.5 py-2 text-[13px] text-primary hover:bg-white/5 whitespace-nowrap"
        onClick={() => setPopover((p) => !p)}
      >
        ＋ New
      </button>
      {popover && (
        <div className="absolute right-2 top-9 z-20 bg-card border border-line rounded-lg p-3 w-64 shadow-lg">
          <div className="text-[11px] text-muted mb-1">Role</div>
          <select
            className="w-full bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 text-text mb-2"
            value={role}
            onChange={(e) => setRole(e.target.value as Role)}
          >
            <option value="architect">Architect</option>
            <option value="backend">Backend</option>
            <option value="tests">Tests</option>
            <option value="custom">Custom</option>
          </select>
          <div className="text-[11px] text-muted mb-1">Name</div>
          <input
            className="w-full bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 text-text mb-2"
            value={name}
            placeholder="Architect"
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") submit();
              if (e.key === "Escape") setPopover(false);
            }}
          />
          <div className="flex justify-end gap-2">
            <Button variant="ghost" size="sm" onClick={() => setPopover(false)}>
              Cancel
            </Button>
            <Button variant="primary" size="sm" onClick={submit}>
              Create
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}