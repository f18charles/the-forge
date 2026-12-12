import Editor, { type OnMount } from "@monaco-editor/react";
import { useEffect, useRef } from "react";
import { languageFor } from "@/lib/language";
import { ensureMonaco } from "@/lib/monaco";
import { useAppStore } from "@/store/useAppStore";

export default function EditorPane() {
  const activeFile = useAppStore((s) => s.activeFile);
  const fileCache = useAppStore((s) => s.fileCache);
  const drafts = useAppStore((s) => s.drafts);
  const diffCache = useAppStore((s) => s.diffCache);
  const pending = useAppStore((s) =>
    s.activeFile ? s.pending.find((p) => p.path === s.activeFile) : undefined,
  );
  const setDraft = useAppStore((s) => s.setDraft);
  const setCursor = useAppStore((s) => s.setCursor);
  const settings = useAppStore((s) => s.settings);
  const editorRef = useRef<Parameters<OnMount>[0] | null>(null);
  const decorationsRef = useRef<string[]>([]);

  useEffect(() => {
    void ensureMonaco();
  }, []);

  if (!activeFile) return null;
  const cached = fileCache[activeFile];
  if (!cached) {
    return (
      <div className="flex-1 flex items-center justify-center text-faint">
        Loading {activeFile}…
      </div>
    );
  }
  const value = drafts[activeFile] ?? cached.content;
  const language = languageFor(activeFile).monaco;
  const readOnly = !pending;
  const diff = diffCache[activeFile];

  const onMount: OnMount = (editor) => {
    editorRef.current = editor;
    editor.onDidChangeCursorPosition((e) => {
      setCursor(e.position.lineNumber, e.position.column);
    });
    applyDecorations();
  };

  const applyDecorations = () => {
    const editor = editorRef.current;
    const monaco = (window as any).monaco;
    if (!editor || !monaco || !diff || !pending) return;
    const decos = diff.lines
      .filter((l) => l.op === "add" && l.newNo)
      .map((l) => ({
        range: new monaco.Range(l.newNo!, 1, l.newNo!, 1),
        options: { isWholeLine: true, linesDecorationsClassName: "border-l-2 border-secondary" },
      }));
    decorationsRef.current = editor.deltaDecorations(decorationsRef.current, decos);
  };

  useEffect(() => {
    applyDecorations();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [diff?.proposedHash, activeFile]);

  return (
    <Editor
      theme="forge-dark"
      language={language}
      value={value}
      onChange={(v) => setDraft(activeFile, v ?? "")}
      onMount={onMount}
      options={{
        readOnly,
        minimap: { enabled: false },
        fontSize: settings.editor.fontSize,
        wordWrap: settings.editor.wordWrap ? "on" : "off",
        scrollBeyondLastLine: false,
        automaticLayout: true,
        renderLineHighlight: "line",
        fontFamily: "Consolas, Menlo, monospace",
        tabSize: 2,
      }}
    />
  );
}