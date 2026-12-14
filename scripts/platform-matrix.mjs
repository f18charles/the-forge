// Shared definitions and markdown read/write for the platform matrix.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
export const MATRIX_PATH = path.join(ROOT, "docs", "PLATFORM_MATRIX.md");
export const CHECKLIST_PATH = path.join(ROOT, "docs", "MANUAL_CHECKLIST.md");

export const OS_COLUMNS = {
  linux: "Ubuntu",
  win32: "Windows 11",
};

export function currentOs() {
  if (process.platform === "linux") return "linux";
  if (process.platform === "win32") return "win32";
  return process.platform;
}

export function osColumn(os) {
  return OS_COLUMNS[os] ?? null;
}

export const ITEMS = [
  { id: "auto.check", area: "Automated", desc: "`pnpm check` (case, fmt, clippy, tests, tsc, unit, Playwright)" },
  { id: "common.app-starts", area: "Common", desc: "App starts and shows the Forge shell" },
  { id: "common.open-project", area: "Common", desc: "Open project; explorer shows files" },
  { id: "common.file-ops", area: "Common", desc: "Create, rename, delete files in the explorer" },
  { id: "common.save", area: "Common", desc: "Edit and save a file (Ctrl+S)" },
  { id: "common.search", area: "Common", desc: "Search files and text (Ctrl+P / Ctrl+Shift+F)" },
  { id: "common.terminal-default", area: "Common", desc: "Terminal opens the default shell profile" },
  { id: "common.accept-reject", area: "Common", desc: "Accept writes exact staged bytes; reject leaves disk untouched" },
  { id: "common.forge-hidden", area: "Common", desc: ".forge is hidden from explorer/quick open/search" },
  { id: "common.conflict-card", area: "Common", desc: "Conflict card appears and Stop all works" },
  { id: "ubuntu.keyring", area: "Ubuntu-only", desc: "Secret Service keyring available or clear fix shown" },
  { id: "ubuntu.webkit-render", area: "Ubuntu-only", desc: "WebKitGTK window renders (try FORGE_WEBKIT_COMPAT=1 if blank)" },
  { id: "ubuntu.resize-x11", area: "Ubuntu-only", desc: "Frameless resize edges work on X11" },
  { id: "ubuntu.resize-wayland", area: "Ubuntu-only", desc: "Frameless resize edges work on Wayland" },
  { id: "ubuntu.shells", area: "Ubuntu-only", desc: "bash/zsh/fish profiles detected" },
  { id: "windows.keyring", area: "Windows-only", desc: "Credential Manager keyring works" },
  { id: "windows.webview2", area: "Windows-only", desc: "WebView2 runtime present; installed app starts twice" },
  { id: "windows.snap-layout", area: "Windows-only", desc: "Known limit: custom maximize button has no Snap layouts" },
  { id: "windows.resize-edges", area: "Windows-only", desc: "Frameless resize edges work" },
  { id: "windows.shells", area: "Windows-only", desc: "PowerShell, pwsh, cmd, Git Bash, WSL detected" },
  { id: "windows.paths", area: "Windows-only", desc: "Drive/UNC/long/reserved paths handled" },
  { id: "windows.trash-reveal", area: "Windows-only", desc: "Delete uses Recycle Bin; reveal opens Explorer" },
];

const PENDING = "⬜ not yet verified";

export function initialMatrix() {
  const rows = ITEMS.map((it) => `| ${it.id} | ${it.area} | ${PENDING} | ${PENDING} |`).join("\n");
  return `# Platform matrix

Shared memory between the Ubuntu and Windows 11 machines (spec 14 §5).
Updated by \`pnpm check:os\` (automated rows) and \`pnpm record <item> pass|fail "note"\`
(manual rows). Cells are \`✅ <commit> <date>\`, \`❌ <commit> <date> <note>\`, or
\`⬜ not yet verified\`.

| Item | Area | Ubuntu | Windows 11 |
|---|---|---|---|
${rows}
`;
}

export function initialChecklist() {
  const groups = ["Common", "Ubuntu-only", "Windows-only"];
  let out = `# Manual checklist

Walk items on each machine and record them with \`pnpm record <id> pass|fail "note"\`.
IDs match \`docs/PLATFORM_MATRIX.md\`. CI does not replace this checklist.

`;
  for (const g of groups) {
    out += `## ${g}\n\n`;
    for (const it of ITEMS.filter((i) => i.area === g)) {
      out += `- [ ] \`${it.id}\` — ${it.desc}\n`;
    }
    out += "\n";
  }
  return out;
}

export function ensureDocs() {
  if (!existsSync(MATRIX_PATH)) writeFileSync(MATRIX_PATH, initialMatrix());
  if (!existsSync(CHECKLIST_PATH)) writeFileSync(CHECKLIST_PATH, initialChecklist());
}

export function readMatrix(file = MATRIX_PATH) {
  const text = readFileSync(file, "utf8");
  return text.split("\n").map((line) => {
    if (!line.startsWith("| ") || line.startsWith("| Item") || line.startsWith("|---")) return line;
    const cells = line.split("|").map((c) => c.trim());
    // cells: ["", id, area, Ubuntu, Windows 11, ""]
    return { line, id: cells[1], area: cells[2], cells };
  });
}

export function formatCell(status, note = "", commit, date) {
  const symbol = status === "pass" ? "✅" : "❌";
  const clean = note.replace(/\|/g, "/").trim();
  return `${symbol} ${commit} ${date}${clean ? ` ${clean}` : ""}`;
}

export function updateMatrix(id, status, note, os, file = MATRIX_PATH) {
  ensureDocs();
  const colName = osColumn(os);
  if (!colName) throw new Error(`unsupported OS for matrix: ${os}`);
  if (!ITEMS.some((i) => i.id === id)) throw new Error(`unknown checklist item: ${id}`);
  const commit = execFileSync("git", ["rev-parse", "--short", "HEAD"], { cwd: ROOT, encoding: "utf8" }).trim();
  const date = new Date().toISOString().slice(0, 10);
  const text = readFileSync(file, "utf8");
  const lines = text.split("\n");
  let changed = false;
  const updated = lines.map((line) => {
    if (!line.startsWith("| ")) return line;
    const parts = line.split("|");
    if (parts[1].trim() !== id) return line;
    const idx = colName === "Ubuntu" ? 3 : 4;
    parts[idx] = ` ${formatCell(status, note, commit, date)} `;
    changed = true;
    return parts.join("|");
  });
  if (!changed) throw new Error(`row not found in matrix: ${id}`);
  writeFileSync(file, updated.join("\n"));
  return { id, os, colName, commit, date, status, note };
}

export function unverifiedForOtherOs(os, file = MATRIX_PATH) {
  ensureDocs();
  const otherCol = osColumn(os === "linux" ? "win32" : "linux");
  const otherIdx = otherCol === "Ubuntu" ? 3 : 4;
  const text = readFileSync(file, "utf8");
  const rows = [];
  for (const line of text.split("\n")) {
    if (!line.startsWith("| ") || line.startsWith("| Item") || line.startsWith("|---")) continue;
    const parts = line.split("|");
    const cell = (parts[otherIdx] || "").trim();
    if (!cell.startsWith("✅")) rows.push({ id: parts[1].trim(), cell });
  }
  return rows;
}
