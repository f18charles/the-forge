import SessionTabs from "./SessionTabs";
import Transcript from "./Transcript";
import PromptBox from "./PromptBox";
import Button from "@/components/ui/Button";
import { useAppStore } from "@/store/useAppStore";

export default function AgentsTab() {
  const sessions = useAppStore((s) => s.sessions);
  const createSession = useAppStore((s) => s.createSession);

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

  return (
    <div className="flex flex-col h-full min-h-0">
      <SessionTabs />
      <Transcript />
      <PromptBox />
    </div>
  );
}