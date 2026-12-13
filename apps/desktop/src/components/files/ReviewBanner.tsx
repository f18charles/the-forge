import { useState } from "react";
import Button from "@/components/ui/Button";
import Pill from "@/components/ui/Pill";
import { getBridge } from "@/bridge";
import { useAppStore } from "@/store/useAppStore";

export default function ReviewBanner() {
  const activeFile = useAppStore((s) => s.activeFile);
  const pending = useAppStore((s) =>
    s.activeFile ? s.pending.find((p) => p.path === s.activeFile) : undefined,
  );
  const acceptFile = useAppStore((s) => s.acceptFile);
  const rejectFile = useAppStore((s) => s.rejectFile);
  const setStatus = useAppStore((s) => s.setStatus);
  const diffLoaded = useAppStore((s) =>
    s.activeFile ? !!s.diffCache[s.activeFile] : false,
  );
  const setDiffCache = useAppStore.setState;
  const [busy, setBusy] = useState(false);

  if (!activeFile || !pending) return null;
  const stale = pending.status === "stale";

  const message =
    pending.kind === "new"
      ? "Agent created this file. Edit freely, then accept or reject."
      : pending.kind === "modified"
        ? "Agent modified this file. Review the changes, then accept or reject."
        : "Agent deleted this file. Accept to remove it from disk, or reject to keep it.";

  const reloadDiff = async () => {
    try {
      const diff = await getBridge().getFileDiff(activeFile);
      setDiffCache((s) => ({ diffCache: { ...s.diffCache, [activeFile]: diff } }));
      setStatus("Diff reloaded");
    } catch (e) {
      setStatus((e as Error).message);
    }
  };

  const accept = async () => {
    setBusy(true);
    try {
      await acceptFile(activeFile);
    } finally {
      setBusy(false);
    }
  };
  const reject = async () => {
    setBusy(true);
    try {
      await rejectFile(activeFile);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex items-center gap-3 px-4 py-2 bg-primary/10 border-b border-primary/30">
      <span className="text-primary">●</span>
      <span>{message}</span>
      {!pending.mentionedInSummary && (
        <Pill tone="warn">Not mentioned in agent's summary</Pill>
      )}
      <div className="ml-auto flex items-center gap-2">
        {stale ? (
          <>
            <span className="text-warn text-[12px]">File changed since you opened it</span>
            <Button variant="outline" size="sm" onClick={reloadDiff}>
              Reload diff
            </Button>
          </>
        ) : (
          <>
            <Button
              variant="secondary"
              size="sm"
              disabled={busy || !diffLoaded}
              onClick={accept}
            >
              {diffLoaded ? "✓ Accept" : "Loading diff…"}
            </Button>
            <Button
              variant="outline"
              size="sm"
              className="border-error text-error"
              disabled={busy}
              onClick={reject}
            >
              ✕ Reject
            </Button>
          </>
        )}
      </div>
    </div>
  );
}