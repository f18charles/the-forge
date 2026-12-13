import SessionTabs from "./SessionTabs";
import Transcript from "./Transcript";
import PromptBox from "./PromptBox";
import Button from "@/components/ui/Button";
import { useAppStore } from "@/store/useAppStore";

export default function AgentsTab() {
  const sessions = useAppStore((s) => s.sessions);
  const createSession = useAppStore((s) => s.createSession);
  const activeSessionId = useAppStore((s) => s.activeSessionId);
  const errors = useAppStore((s) => s.errors);
  const dismissedErrors = useAppStore((s) => s.dismissedErrors);
  const dismissError = useAppStore((s) => s.dismissError);
  const setMainTab = useAppStore((s) => s.setMainTab);

  if (sessions.length === 0) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center gap-3 text-muted">
        <div className="text-[13px]">No sessions yet.</div>
        <Button variant="primary" onClick={() => createSession("architect", "Architect")}>
          Create Architect session
        </Button>
      </div>
    );
  }

  const activeSession = sessions.find((s) => s.id === activeSessionId);
  // The banner describes the last run: it disappears as soon as the session
  // leaves the error state.
  const lastError =
    activeSession?.state === "error"
      ? [...errors]
          .reverse()
          .find(
            (e) => e.sessionId === activeSessionId && !dismissedErrors.includes(e.id),
          )
      : undefined;

  return (
    <div className="flex flex-col h-full min-h-0">
      <SessionTabs />
      {lastError && (
        <div className="flex items-start gap-3 mx-4 mt-3 rounded border border-error/60 bg-card px-3 py-2 text-[12px]">
          <span className="text-error font-bold shrink-0">Run failed</span>
          <span className="flex-1 text-[#bdbdbd]">{lastError.detail}</span>
          <button
            className="text-[11px] text-primary hover:underline shrink-0"
            onClick={() => setMainTab("settings")}
          >
            Open settings →
          </button>
          <button
            className="text-faint hover:text-white shrink-0"
            onClick={() => dismissError(lastError.id)}
            aria-label="Dismiss error banner"
          >
            ✕
          </button>
        </div>
      )}
      <Transcript />
      <PromptBox />
    </div>
  );
}
