import { DiffEditor } from "@monaco-editor/react";
import { useEffect } from "react";
import { languageFor } from "@/lib/language";
import { ensureMonaco } from "@/lib/monaco";
import { useAppStore } from "@/store/useAppStore";

export default function DiffPane() {
  const activeFile = useAppStore((s) => s.activeFile);
  const diff = useAppStore((s) => (s.activeFile ? s.diffCache[s.activeFile] : undefined));
  const drafts = useAppStore((s) => s.drafts);
  const settings = useAppStore((s) => s.settings);

  useEffect(() => {
    void ensureMonaco();
  }, []);

  if (!activeFile || !diff) {
    return (
      <div className="flex-1 flex items-center justify-center text-faint">
        No diff loaded.
      </div>
    );
  }

  const modified = drafts[activeFile] ?? diff.proposed;
  const hasChanges = diff.additions > 0 || diff.deletions > 0;

  if (!hasChanges) {
    return (
      <div className="p-6 text-faint">No changes from the original.</div>
    );
  }

  return (
    <div className="flex flex-col h-full min-h-0">
      <div className="px-3 py-1 text-[11px] text-muted flex gap-3 bg-[#161616] border-b border-line">
        <span className="text-secondary">added</span>
        <span className="text-error">removed</span>
      </div>
      <div className="flex-1 min-h-0">
        <DiffEditor
          theme="forge-dark"
          language={languageFor(activeFile).monaco}
          original={diff.original}
          modified={modified}
          options={{
            readOnly: true,
            renderSideBySide: false,
            minimap: { enabled: false },
            fontSize: settings.editor.fontSize,
            wordWrap: settings.editor.wordWrap ? "on" : "off",
            scrollBeyondLastLine: false,
            automaticLayout: true,
            fontFamily: "Consolas, Menlo, monospace",
            tabSize: 2,
          }}
        />
      </div>
    </div>
  );
}