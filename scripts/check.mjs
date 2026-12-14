#!/usr/bin/env node
// One test entry point, same on Ubuntu and Windows (spec 14 §3).
// Usage: pnpm check            (or node scripts/check.mjs)
//        pnpm check:os         (also records the result in docs/PLATFORM_MATRIX.md)

import { spawnSync } from "node:child_process";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const isWin = process.platform === "win32";
const record = process.argv.includes("--record");

function bin(name) {
  if (!isWin) return name;
  return name === "pnpm" ? "pnpm.cmd" : name;
}

const node = process.execPath;
const steps = [
  ["check-case", node, ["scripts/check-case.mjs"]],
  ["cargo fmt --check", bin("cargo"), ["fmt", "--check"]],
  [
    "cargo clippy",
    bin("cargo"),
    ["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
  ],
  ["cargo test", bin("cargo"), ["test", "--workspace"]],
  ["tsc desktop", bin("pnpm"), ["--filter", "desktop", "exec", "tsc", "--noEmit"]],
  ["tsc workbench", bin("pnpm"), ["--filter", "workbench", "exec", "tsc", "--noEmit"]],
  ["UI unit tests", bin("pnpm"), ["--filter", "desktop", "test:ui"]],
  ["build workbench UI", bin("pnpm"), ["--filter", "workbench", "build:ui"]],
  ["Playwright (Chromium)", bin("pnpm"), ["--filter", "workbench", "test:ui"]],
];

const results = [];
const startedAll = Date.now();
for (const [name, cmd, args] of steps) {
  const started = Date.now();
  console.log(`\n=== ${name} ===`);
  const r = spawnSync(cmd, args, {
    cwd: ROOT,
    stdio: "inherit",
    env: process.env,
    shell: isWin,
  });
  const ok = r.status === 0;
  const seconds = ((Date.now() - started) / 1000).toFixed(1);
  results.push({ name, ok, seconds, code: r.status });
  if (!ok && (r.error || r.status === null)) {
    console.error(`failed to run ${cmd}: ${r.error?.message ?? "unknown error"}`);
  }
}

const failed = results.filter((r) => !r.ok);
console.log("\n=== check summary ===");
for (const r of results) {
  console.log(`  ${r.ok ? "PASS" : "FAIL"}  ${r.name} (${r.seconds}s)`);
}
console.log(
  `\n${failed.length === 0 ? "PASS" : "FAIL"} — ${results.length - failed.length}/${results.length} steps passed in ` +
    `${((Date.now() - startedAll) / 1000).toFixed(1)}s`,
);

if (record) {
  const rec = spawnSync(
    node,
    ["scripts/record-platform.mjs", "--auto", "--result", failed.length === 0 ? "pass" : "fail"],
    { cwd: ROOT, stdio: "inherit" },
  );
  if (rec.status !== 0) process.exitCode = 1;
}

process.exit(failed.length === 0 ? 0 : 1);
