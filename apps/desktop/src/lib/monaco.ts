import { loader } from "@monaco-editor/react";
import * as monaco from "monaco-editor";

import editorWorker from "monaco-editor/esm/vs/editor/editor.worker?worker";
import jsonWorker from "monaco-editor/esm/vs/language/json/json.worker?worker";
import cssWorker from "monaco-editor/esm/vs/language/css/css.worker?worker";
import htmlWorker from "monaco-editor/esm/vs/language/html/html.worker?worker";
import tsWorker from "monaco-editor/esm/vs/language/typescript/ts.worker?worker";

(self as any).MonacoEnvironment = {
  getWorker(_: unknown, label: string) {
    if (label === "json") return new jsonWorker();
    if (label === "css" || label === "scss" || label === "less") return new cssWorker();
    if (label === "html" || label === "handlebars" || label === "razor") return new htmlWorker();
    if (label === "typescript" || label === "javascript") return new tsWorker();
    return new editorWorker();
  },
};

let ensured = false;
export async function ensureMonaco(): Promise<void> {
  if (ensured) return;
  loader.config({ monaco });
  monaco.editor.defineTheme("forge-dark", {
    base: "vs-dark",
    inherit: true,
    rules: [
      { token: "keyword", foreground: "BB86FC" },
      { token: "string", foreground: "C3E88D" },
      { token: "number", foreground: "F78C6C" },
      { token: "type", foreground: "4FC3F7" },
      { token: "comment", foreground: "757575" },
    ],
    colors: {
      "editor.background": "#121212",
      "editor.foreground": "#e0e0e0",
      "editorLineNumber.foreground": "#616161",
      "editor.selectionBackground": "#bb86fc33",
      "editor.lineHighlightBackground": "#ffffff08",
      "editorCursor.foreground": "#e0e0e0",
      "editorIndentGuide.background1": "#2c2c2c",
    },
  });
  ensured = true;
}