import { useAppStore } from "@/store/useAppStore";
import { formatCost, formatTokens } from "@/lib/format";
import type { UsageBreakdown } from "@/types/protocol";

const EMPTY: UsageBreakdown = {
  systemPrompt: 0,
  contextBundle: 0,
  history: 0,
  toolOutputs: 0,
  fileReads: 0,
  userMessages: 0,
  output: 0,
  reasoning: 0,
  estimated: false,
};

const ROWS: [keyof UsageBreakdown, string][] = [
  ["systemPrompt", "System prompt"],
  ["contextBundle", "Context bundle"],
  ["history", "History"],
  ["toolOutputs", "Tool outputs"],
  ["fileReads", "File reads"],
  ["userMessages", "User messages"],
  ["output", "Output"],
  ["reasoning", "Reasoning"],
];

export default function ForgeUsage() {
  const usage = useAppStore((s) => s.usage);
  const b = { ...EMPTY, ...(usage.breakdown ?? {}) };
  return (
    <aside
      data-testid="forge-usage"
      className="w-56 shrink-0 bg-panel border-l border-line overflow-auto text-[11px] text-text"
    >
      <div className="px-3 py-2 border-b border-line font-bold text-[12px]">Usage</div>
      <table className="w-full">
        <tbody>
          {ROWS.map(([key, label]) => (
            <tr key={key} className="border-b border-line/40">
              <td className="px-3 py-1 text-muted">{label}</td>
              <td className="px-3 py-1 text-right font-mono">{b[key] as number}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="px-3 py-2 border-t border-line">
        <div className="flex justify-between">
          <span className="text-muted">Total tokens</span>
          <span className="font-mono">{formatTokens(usage.inputTokens + usage.outputTokens)}</span>
        </div>
        <div className="flex justify-between">
          <span className="text-muted">Total cost</span>
          <span className="font-mono">{formatCost(usage.costUsd)}</span>
        </div>
        {b.estimated && <div className="mt-1 text-warn">estimated tokens</div>}
      </div>
    </aside>
  );
}
