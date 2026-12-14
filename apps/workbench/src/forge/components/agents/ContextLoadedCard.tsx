import Pill from "@/components/ui/Pill";

export default function ContextLoadedCard({
  files,
  tokens,
}: {
  files: string[];
  tokens: number;
}) {
  return (
    <div className="bg-card border border-secondary/40 rounded-lg p-3">
      <div className="text-[11px] text-secondary mb-1">
        CONTEXT LOADED BEFORE CODE (every run)
      </div>
      <div className="flex flex-wrap gap-2 font-mono text-[12px]">
        {files.map((f, i) => (
          <Pill key={f} tone="neutral" className="py-1 text-[12px]">
            {i + 1} ✓ {f}
          </Pill>
        ))}
      </div>
      <div className="text-muted text-[11px] mt-1">
        Code access unlocked after context was read · {tokens} tokens
      </div>
    </div>
  );
}