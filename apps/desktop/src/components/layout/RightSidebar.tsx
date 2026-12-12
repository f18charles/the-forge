import ProcessesPanel from "@/components/processes/ProcessesPanel";
import { useAppStore } from "@/store/useAppStore";
import { formatCost, formatTokens } from "@/lib/format";

export default function RightSidebar() {
  const usage = useAppStore((s) => s.usage);
  return (
    <aside className="w-72 shrink-0 bg-panel border-l border-line flex flex-col overflow-auto">
      <ProcessesPanel />
      <div className="mt-auto p-3 text-[11px] text-faint border-t border-line">
        Tokens: {formatTokens(usage.inputTokens + usage.outputTokens)} · Cost:{" "}
        {formatCost(usage.costUsd)}
      </div>
    </aside>
  );
}