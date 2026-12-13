import type { ErrorItem } from "@/types/protocol";
import { useAppStore } from "@/store/useAppStore";

export default function ErrorCard({ error }: { error: ErrorItem }) {
  const dismissError = useAppStore((s) => s.dismissError);
  const sessions = useAppStore((s) => s.sessions);
  const processes = useAppStore((s) => s.processes);
  const setMainTab = useAppStore((s) => s.setMainTab);
  const setActiveSession = useAppStore((s) => s.setActiveSession);
  const toggleTerminal = useAppStore((s) => s.toggleTerminal);

  const sessionName = sessions.find((s) => s.id === error.sessionId)?.name;
  const processLabel = processes.find((p) => p.id === error.processId)?.label;

  const title =
    error.source === "agent"
      ? `Agent error · ${sessionName ?? "unknown"}`
      : error.source === "terminal"
        ? `Terminal · ${processLabel ?? "unknown"}`
        : "Core error";

  const action =
    error.source === "agent" && error.sessionId ? (
      <div className="flex items-center gap-3">
        <button
          className="text-[11px] text-primary hover:underline"
          onClick={() => {
            setActiveSession(error.sessionId!);
            setMainTab("agents");
          }}
        >
          Open session →
        </button>
        <button
          className="text-[11px] text-primary hover:underline"
          onClick={() => setMainTab("settings")}
        >
          Open settings →
        </button>
      </div>
    ) : error.source === "terminal" && error.processId ? (
      <button
        className="text-[11px] text-primary hover:underline"
        onClick={() => {
          useAppStore.setState({ activeTerminalId: error.processId });
          toggleTerminal(true);
        }}
      >
        Open terminal →
      </button>
    ) : null;

  return (
    <div className="bg-card border border-error/50 rounded-lg p-2">
      <div className="flex items-start justify-between">
        <div className="text-error font-bold text-[12px]">{title}</div>
        <button
          className="text-faint hover:text-white text-[11px]"
          onClick={() => dismissError(error.id)}
          aria-label="Dismiss"
        >
          ✕
        </button>
      </div>
      <div className="text-[11px] text-[#bdbdbd] mt-1">{error.detail}</div>
      {action && <div className="mt-2">{action}</div>}
    </div>
  );
}