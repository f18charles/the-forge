import Editor, { type OnMount } from "@monaco-editor/react";
import { Range, type editor as MonacoEditor } from "monaco-editor";
import { useCallback, useEffect, useRef } from "react";
import { languageFor } from "@/lib/language";
import { ensureMonaco } from "@/lib/monaco";
import { useAppStore } from "@/store/useAppStore";
import { selectFileKind } from "@/store/selectors";

export default function EditorPane() {
  const activeFile = useAppStore((s) => s.activeFile);
  const fileCache = useAppStore((s) => s.fileCache);
  const drafts = useAppStore((s) => s.drafts);
  const diffCache = useAppStore((s) => s.diffCache);
  const kind = useAppStore((s) => selectFileKind(s, s.activeFile));
  const setDraft = useAppStore((s) => s.setDraft);
  const setCursor = useAppStore((s) => s.setCursor);
  const settings = useAppStore((s) => s.settings);
  const editorRef = useRef<Parameters<OnMount>[0] | null>(null);
  const decorationsRef = useRef<string[]>([]);

  const diff = activeFile ? diffCache[activeFile] : undefined;

  useEffect(() => {
    void ensureMonaco();
  }, []);

  const applyDecorations = useCallback(() => {
    const editor = editorRef.current;
    const model = editor?.getModel();
    if (!editor || !model) return;
    const full = model.getFullModelRange();
    let decos: MonacoEditor.IModelDeltaDecoration[] = [];
    if (kind === "new") {
      decos = [
        {
          range: full,
          options: {
            isWholeLine: true,
            className: "forge-added-line",
            linesDecorationsClassName: "forge-added-gutter",
          },
        },
      ];
    } else if (kind === "deleted") {
      decos = [
        {
          range: full,
          options: {
            isWholeLine: true,
            className: "forge-removed-line",
            linesDecorationsClassName: "forge-removed-gutter",
          },
        },
      ];
    } else if (kind === "modified" && diff) {
      decos = diff.lines
        .filter((l) => l.op === "add" && l.newNo)
        .map((l) => ({
          range: new Range(l.newNo!, 1, l.newNo!, 1),
          options: {
            isWholeLine: true,
            className: "forge-added-line",
            linesDecorationsClassName: "forge-added-gutter",
          },
        }));
    }
    decorationsRef.current = editor.deltaDecorations(decorationsRef.current, decos);
  }, [diff, kind]);

  useEffect(() => {
    applyDecorations();
  }, [applyDecorations, activeFile]);

  const onMount: OnMount = (editor) => {
    editorRef.current = editor;
    editor.onDidChangeCursorPosition((e) => {
      setCursor(e.position.lineNumber, e.position.column);
    });
    applyDecorations();
  };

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
  const readOnly = kind === "deleted" || kind === "plain";

  return (
    <Editor
      key={`${activeFile}:${kind}`}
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
