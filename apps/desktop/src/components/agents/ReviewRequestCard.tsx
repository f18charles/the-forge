import Button from "@/components/ui/Button";
import Pill from "@/components/ui/Pill";
import type { ChangeKind } from "@/types/protocol";
import { useAppStore } from "@/store/useAppStore";

export default function ReviewRequestCard({
  path,
  additions,
  deletions,
  kind,
}: {
  path: string;
  additions: number;
  deletions: number;
  kind: ChangeKind;
}) {
  const isPending = useAppStore((s) => s.pending.some((p) => p.path === path));
  const openFile = useAppStore((s) => s.openFile);
  const setMainTab = useAppStore((s) => s.setMainTab);

  const glyph = kind === "new" ? "＋" : kind === "modified" ? "~" : "−";

  return (
    <div className="bg-card border border-primary/40 rounded-lg p-3">
      <div className="flex items-center gap-2">
        <span className="text-secondary">{glyph}</span>
        <span className="font-mono text-info">{path}</span>
        <span className="text-[12px] text-muted">
          <span className="text-secondary">+{additions}</span>{" "}
          <span className="text-error">−{deletions}</span>
        </span>
        {isPending ? (
          <Pill tone="primary">awaiting review</Pill>
        ) : (
          <Pill tone="neutral">resolved</Pill>
        )}
        <Button
          variant="primary"
          size="sm"
          className="ml-auto"
          onClick={() => {
            void openFile(path);
            setMainTab("files");
          }}
        >
          Review →
        </Button>
      </div>
    </div>
  );
}