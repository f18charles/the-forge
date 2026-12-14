import { useCallback, useEffect, useState } from "react";
import { getBridge } from "@/bridge";
import type { PendingFile } from "@/types/protocol";
import { openStagedDiff } from "./workbench";
import { formatError } from "./bridge";

/**
 * Agent review list for the workbench (spec 13 W7).
 * Accept stays disabled until the diff has been opened; Accept uses the hash
 * captured when the diff was opened, so editing the staged side afterwards
 * invalidates the old review (hashMismatch) until the diff is reopened.
 */
export default function ForgeReview() {
  const [pending, setPending] = useState<PendingFile[]>([]);
  const [reviewed, setReviewed] = useState<Record<string, string>>({});
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const snap = await getBridge().getSnapshot();
      setPending(snap.pending);
      setReviewed((cur) => {
        // Keep the hash the user actually reviewed even if the staged side
        // changed; Accept then fails with hashMismatch until the diff is reopened.
        const next: Record<string, string> = {};
        for (const p of snap.pending) {
          if (cur[p.path]) next[p.path] = cur[p.path];
        }
        return next;
      });
    } catch {
      /* bridge not ready yet */
    }
  }, []);

  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => void refresh(), 700);
    return () => window.clearInterval(timer);
  }, [refresh]);

  const openDiff = async (file: PendingFile) => {
    try {
      await openStagedDiff(file.path);
      const diff = await getBridge().getFileDiff(file.path);
      setReviewed((r) => ({ ...r, [file.path]: diff.proposedHash }));
      setStatus(`Opened diff for ${file.path}`);
      setError("");
    } catch (e) {
      setError(`Open diff failed: ${formatError(e)}`);
    }
  };

  const accept = async (file: PendingFile) => {
    const hash = reviewed[file.path];
    if (!hash) return;
    setBusy(file.path);
    try {
      await getBridge().acceptFile(file.path, hash);
      setStatus(`Accepted ${file.path}`);
      setError("");
      setReviewed((r) => {
        const next = { ...r };
        delete next[file.path];
        return next;
      });
      await refresh();
    } catch (e) {
      const msg = formatError(e);
      setError(`Accept failed (${file.path}): ${msg} — reopen the diff if the file changed`);
      if (msg.includes("hashMismatch")) {
        setReviewed((r) => {
          const next = { ...r };
          delete next[file.path];
          return next;
        });
      }
    } finally {
      setBusy(null);
    }
  };

  const reject = async (file: PendingFile) => {
    setBusy(file.path);
    try {
      await getBridge().rejectFile(file.path);
      setStatus(`Rejected ${file.path}`);
      setError("");
      await refresh();
    } catch (e) {
      setError(`Reject failed: ${formatError(e)}`);
    } finally {
      setBusy(null);
    }
  };

  return (
    <div data-testid="forge-review" className="forge-review">
      <div className="flex items-center gap-2 px-3 py-1 border-b border-line bg-panel2 text-[12px]">
        <strong>Agent review</strong>
        <span className="text-muted">{pending.length} staged</span>
        {status && <span className="text-secondary">{status}</span>}
        {error && (
          <span className="text-error" data-testid="review-error">
            {error}
          </span>
        )}
      </div>
      <div className="flex flex-col gap-1 p-2 max-h-32 overflow-auto text-[12px]">
        {pending.length === 0 && <span className="text-faint">Nothing staged.</span>}
        {pending.map((file) => {
          const canAccept = Boolean(reviewed[file.path]) && busy !== file.path;
          return (
            <div key={file.path} data-testid="review-row" className="flex items-center gap-2">
              <span className="uppercase text-[10px] px-1 rounded bg-panel2 text-info">{file.kind}</span>
              <button
                type="button"
                className="flex-1 text-left font-mono text-info hover:underline"
                onClick={() => void openDiff(file)}
              >
                {file.path}
              </button>
              <span className="font-mono text-faint">{file.proposedHash.slice(0, 7)}</span>
              <button
                type="button"
                className="px-2 rounded bg-primary text-black font-bold disabled:opacity-40"
                disabled={!canAccept}
                title={canAccept ? "Accept reviewed bytes" : "Open the diff first"}
                onClick={() => void accept(file)}
              >
                {reviewed[file.path] ? "Accept" : "Loading diff…"}
              </button>
              <button
                type="button"
                className="px-2 rounded border border-line text-muted"
                disabled={busy === file.path}
                onClick={() => void reject(file)}
              >
                Reject
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}
