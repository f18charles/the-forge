import { useAppStore } from "@/store/useAppStore";
import Pill from "@/components/ui/Pill";

export default function RunOrderStrip() {
  const context = useAppStore((s) => s.context);

  return (
    <div className="flex items-center gap-2 px-4 py-2 bg-panel2 border-b border-line overflow-x-auto shrink-0 text-[12px]">
      <span className="text-muted">Run order:</span>
      {context.files.map((f) => (
        <Pill key={f.name} tone={f.loaded ? "primary" : "error"} className="py-1 text-[11px]">
          {f.order + 1} {f.name}
        </Pill>
      ))}
      <span className="text-faint">→ code</span>
      <Pill tone={context.mode === "hard" ? "secondary" : "warn"} className="py-1 text-[11px] ml-2">
        {context.mode === "hard" ? "hard gate" : "warn only"}
      </Pill>
      <span className="ml-auto text-muted">Enforced on every agent run</span>
    </div>
  );
}