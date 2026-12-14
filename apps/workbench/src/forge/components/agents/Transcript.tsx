import { useEffect, useRef } from "react";
import { cn } from "@/lib/cn";
import { useAppStore } from "@/store/useAppStore";
import { selectActiveSession, selectActiveTranscript } from "@/store/selectors";
import TranscriptItemView from "./TranscriptItemView";

export default function Transcript() {
  const items = useAppStore(selectActiveTranscript);
  const session = useAppStore(selectActiveSession);
  const streaming = useAppStore((s) => s.streaming);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const lastLenRef = useRef(0);

  const streamingText = Object.values(streaming).join("");

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const itemsLen = items.length + (streamingText.length > 0 ? 1 : 0);
    if (itemsLen !== lastLenRef.current) {
      const nearBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
      if (nearBottom || lastLenRef.current === 0) {
        el.scrollTop = el.scrollHeight;
      }
      lastLenRef.current = itemsLen;
    }
  }, [items, streamingText]);

  return (
    <div
      ref={scrollRef}
      className="flex-1 min-h-0 overflow-auto p-4 space-y-3"
    >
      <div className="max-w-3xl mx-auto space-y-3">
        {items.map((item) => (
          <TranscriptItemView key={item.id} item={item} />
        ))}
        {streamingText && (
          <div className="bg-card border border-line rounded-lg p-3">
            <div className="text-[11px] text-secondary mb-1 uppercase">
              {session?.name ?? "Agent"}
            </div>
            <div className="whitespace-pre-wrap text-[#bdbdbd]">{streamingText}</div>
          </div>
        )}
        {session && (
          <div className="text-muted flex items-center gap-2 pt-1">
            {session.state === "running" && (
              <>
                <span className="inline-block w-2 h-2 rounded-full bg-secondary animate-pulse" />
                {session.stepLabel || "running"}
              </>
            )}
            {session.state === "waitingForUser" && (
              <>
                <span className="inline-block w-2 h-2 rounded-full bg-warn animate-pulse" />
                Waiting for your decision…
              </>
            )}
            {session.state === "error" && (
              <>
                <span className="inline-block w-2 h-2 rounded-full bg-error" />
                Error
              </>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

// cn kept for consumers that re-export; no-op guard.
void cn;