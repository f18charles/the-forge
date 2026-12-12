import Editor from "@monaco-editor/react";
import { useEffect, useRef, useState } from "react";
import { getBridge } from "@/bridge";
import { ensureMonaco } from "@/lib/monaco";
import { useAppStore } from "@/store/useAppStore";

export default function ContextFileEditor() {
  const selected = useAppStore((s) => s.selectedContextFile);
  const [content, setContent] = useState("");
  const [status, setStatus] = useState<"idle" | "saving" | "saved" | "error">("idle");
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    void ensureMonaco();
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
        <Editor
          theme="forge-dark"
          language="markdown"
          value={content}
          onChange={(v) => onChange(v ?? "")}
          options={{
            minimap: { enabled: false },
            fontSize: 13,
            wordWrap: "on",
            scrollBeyondLastLine: false,
            automaticLayout: true,
            fontFamily: "Consolas, Menlo, monospace",
            tabSize: 2,
          }}
        />
      </div>
      {content === "" && (
        <div className="px-3 py-1 text-[11px] text-faint border-t border-line">
          File is empty. Saving will create it.
        </div>
      )}
    </div>
  );
}