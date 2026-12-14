#!/usr/bin/env node
// Record a manual checklist result or an automated check result in
// docs/PLATFORM_MATRIX.md for the current OS.
//
// Usage:
//   pnpm record <item> pass|fail ["note"]
//   node scripts/record-platform.mjs --auto --result pass|fail
// Options for tests: --matrix <path> --os linux|win32

import process from "node:process";
import { MATRIX_PATH, currentOs, ensureDocs, initialMatrix, updateMatrix } from "./platform-matrix.mjs";

function arg(flag) {
  const i = process.argv.indexOf(flag);
  return i >= 0 ? process.argv[i + 1] : undefined;
}

const os = arg("--os") ?? currentOs();
const file = arg("--matrix") ?? MATRIX_PATH;
const isAuto = process.argv.includes("--auto");

if (file !== MATRIX_PATH) {
  // Test mode: create an initial matrix at the custom path.
  const fs = await import("node:fs");
  if (!fs.existsSync(file)) fs.writeFileSync(file, initialMatrix());
} else {
  ensureDocs();
}

let id;
let status;
let note = "";

if (isAuto) {
  id = "auto.check";
  status = arg("--result") ?? "fail";
} else {
  const positional = process.argv.slice(2).filter((a, i, all) => !a.startsWith("--") && !(i > 0 && all[i - 1].startsWith("--")));
  id = positional[0];
  status = positional[1];
  note = positional.slice(2).join(" ");
}

if (!id || !["pass", "fail"].includes(status)) {
  console.error('usage: pnpm record <item> pass|fail ["note"]   |   pnpm check:os');
  process.exit(2);
}

try {
  const res = updateMatrix(id, status, note, os, file);
  console.log(`${res.colName}: ${id} ${status}${note ? ` — ${note}` : ""} (${res.commit} ${res.date})`);
} catch (e) {
  console.error(String(e.message ?? e));
  process.exit(1);
}
