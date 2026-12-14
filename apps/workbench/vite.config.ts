import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import importMetaUrlPlugin from "@codingame/esbuild-import-meta-url-plugin";
import path from "node:path";

export default defineConfig({
  build: { target: "esnext" },
  worker: { format: "es" },
  plugins: [react()],
  resolve: {
    alias: { "@": path.resolve(__dirname, "src/forge") },
  },
  optimizeDeps: {
    // `@vscode/diff` uses `new URL('worker.js?esm', import.meta.url)`; the
    // import-meta-url plugin cannot resolve the query, so skip pre-bundling it.
    exclude: ["@vscode/diff"],
    esbuildOptions: {
      plugins: [importMetaUrlPlugin],
    },
  },
  server: { port: 5174, strictPort: true, fs: { allow: ["../.."] } },
});
