#!/usr/bin/env node
// Case-sensitivity guard: catches tree differences that pass on Windows but
// fail on Linux (and vice versa).
//
// 1. Two tracked paths that differ only by ASCII case.
// 2. A relative JS/TS import whose specifier differs in case from the real
//    tracked file name.
//
// Usage: node scripts/check-case.mjs [--root <dir>]

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";

function argValue(name, fallback) {
  const i = process.argv.indexOf(name);
  return i >= 0 && process.argv[i + 1] ? process.argv[i + 1] : fallback;
}

const root = path.resolve(argValue("--root", process.cwd()));
const files = execFileSync("git", ["ls-files", "-z"], { cwd: root, encoding: "utf8" })
  .split("\0")
  .filter(Boolean);

const errors = [];

// 1. Duplicate case-insensitive paths.
const byLower = new Map();
for (const file of files) {
  const key = file.toLowerCase();
  const prev = byLower.get(key);
  if (prev && prev !== file) {
    errors.push(`tracked paths differ only by case: ${prev} vs ${file}`);
  } else {
    byLower.set(key, file);
  }
}

// 2. Relative imports with the wrong case.
const extensions = ["", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".json", ".css"];
const tracked = new Set(files);
const lowerToActual = new Map(files.map((f) => [f.toLowerCase(), f]));

function resolveExact(fromFile, spec) {
  const baseDir = path.posix.dirname(fromFile);
  const base = path.posix.normalize(path.posix.join(baseDir, spec));
  const candidates = [];
  for (const ext of extensions) candidates.push(base + ext);
  for (const ext of extensions.slice(1)) candidates.push(`${base}/index${ext}`);
  for (const candidate of candidates) {
    if (tracked.has(candidate)) return { ok: true };
    const wrong = lowerToActual.get(candidate.toLowerCase());
    if (wrong) return { ok: false, expected: wrong, candidate };
  }
  return { ok: true }; // external/unresolved is not a case bug
}

const importRe = /(?:from\s+|import\s*\(\s*|import\s+)(["'])(\.\.?\/[^"']+)\1/g;
for (const file of files) {
  if (!/\.(ts|tsx|js|jsx|mjs|cjs)$/.test(file)) continue;
  if (file.startsWith("apps/desktop/src-tauri/")) continue;
  const abs = path.join(root, file);
  if (!existsSync(abs)) continue; // deleted upstream, will disappear from git
  const text = readFileSync(abs, "utf8");
  let match;
  while ((match = importRe.exec(text))) {
    const spec = match[2];
    if (spec.includes("?") || spec.startsWith(".") === false) continue;
    const clean = spec.split("?")[0];
    const res = resolveExact(file, clean);
    if (!res.ok) {
      const line = text.slice(0, match.index).split("\n").length;
      errors.push(
        `${file}:${line}: import "${spec}" resolves to ${res.expected} on a case-sensitive FS`,
      );
    }
  }
}

if (errors.length > 0) {
  console.error(`check-case: ${errors.length} problem(s)`);
  for (const e of errors) console.error(`  - ${e}`);
  process.exit(1);
}
console.log(`check-case: ok (${files.length} tracked paths)`);
