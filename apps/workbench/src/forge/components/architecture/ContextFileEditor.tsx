import { useEffect, useRef, useState } from "react";
import { getBridge } from "@/bridge";
import { useAppStore } from "@/store/useAppStore";

// Plain textarea editor for context files (styling out of scope for P2).
export default function ContextFileEditor() {
  const selected = useAppStore((s) => s.selectedContextFile);
  const [content, setContent] = useState("");
  const [status, setStatus] = useState<"idle" | "saving" | "saved" | "error">("idle");
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    let cancelled = false;
    getBridge()
      .readContextFile(selected)
      .then((c) => {
        if (!cancelled) {
          setContent(c);
          setStatus("idle");
        }
      })
      .catch(() => {
        if (!cancelled) {
          setContent("");
          setStatus("error");
        }
      });
    return () => {
      cancelled = true;
    };
  }, [selected]);

  const onChange = (v: string) => {
    setContent(v);
    setStatus("saving");
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(async () => {
      try {
        await getBridge().writeContextFile(selected, v);
        setStatus("saved");
      } catch {
        setStatus("error");
      }
    }, 600);
  };

  return (
    <div className="flex flex-col border-t border-line flex-1 min-h-0">
      <div className="flex items-center justify-between px-3 py-1 bg-panel2 text-[12px]">
        <span className="font-mono text-info">{selected}</span>
        <span className="text-muted text-[11px]">
          {status === "saving" ? "Saving…" : status === "saved" ? "Saved" : status === "error" ? "Error" : ""}
        </span>
      </div>
      <div className="flex-1 min-h-0">
        <textarea
          aria-label="Context file content"
          className="w-full h-full resize-none bg-bg text-text p-3 font-mono text-[12px] outline-none"
          value={content}
          onChange={(e) => onChange(e.target.value)}
        />
      </div>
    </div>
  );
}
