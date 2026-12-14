import { useState } from "react";
import Button from "@/components/ui/Button";
import { useAppStore } from "@/store/useAppStore";

export default function ConflictCard({ conflictId }: { conflictId: string }) {
  const conflict = useAppStore((s) => s.conflicts.find((c) => c.id === conflictId));
  const resolveConflict = useAppStore((s) => s.resolveConflict);
  const setMainTab = useAppStore((s) => s.setMainTab);
  const setSelectedContextFile = useAppStore((s) => s.setSelectedContextFile);
  const requestPromptFocus = useAppStore((s) => s.requestPromptFocus);
  const [busy, setBusy] = useState(false);

  if (!conflict) return null;
  const isOpen = conflict.status === "open";

  const handle = async (decision: "approve" | "keep" | "discuss") => {
    setBusy(true);
    try {
      await resolveConflict(conflictId, decision);
      if (decision === "approve") {
        setSelectedContextFile("ARCHITECTURE.md");
        setMainTab("arch");
      } else if (decision === "discuss") {
        requestPromptFocus();
      }
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="bg-card border border-warn rounded-lg p-3">
      <div className="flex items-center gap-2">
        <span className="text-warn">⚠</span>
        <span className="font-bold text-warn">
          Architecture conflict · {isOpen ? "agent paused" : "resolved"}
        </span>
      </div>
      <div className="mt-2 text-[#bdbdbd]">
        <span className="text-[11px] text-muted mr-1">{conflict.ruleSource}:</span>
        <span className="font-mono text-[12px]">{conflict.rule}</span>
      </div>
      <div className="mt-1 text-[#bdbdbd]">{conflict.description}</div>
      {conflict.evidence.length > 0 && (
        <div className="mt-1 font-mono text-[11px] text-muted">
          {conflict.evidence.map((e) => (
            <div key={e}>{e}</div>
          ))}
        </div>
      )}
      <div className="mt-2 p-2 rounded bg-[#161616] text-[12px] text-[#bdbdbd]">
        <div className="text-[11px] text-muted mb-1">AGENT'S RECOMMENDED FLOW</div>
        <ol className="list-decimal ml-4">
          {conflict.proposedFlow.map((f, i) => (
            <li key={i}>{f}</li>
          ))}
        </ol>
        {conflict.reasoning && (
          <div className="text-muted mt-1">Why: {conflict.reasoning}</div>
        )}
      </div>
      {isOpen ? (
        <div className="flex gap-2 mt-3">
          <Button variant="primary" disabled={busy} onClick={() => handle("approve")}>
            Approve &amp; update doc
          </Button>
          <Button
            variant="outline"
            disabled={busy}
            className="border-secondary text-secondary"
            onClick={() => handle("keep")}
          >
            Keep architecture
          </Button>
          <Button variant="outline" disabled={busy} onClick={() => handle("discuss")}>
            Discuss
          </Button>
        </div>
      ) : (
        <div className="mt-3 text-[12px] text-secondary">
          ✓ Decision recorded: {conflict.status}
        </div>
      )}
    </div>
  );
}