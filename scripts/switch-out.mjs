#!/usr/bin/env node
// Print what to handle before leaving this machine (spec 14 §6).

import { execFileSync } from "node:child_process";
import process from "node:process";
import { ROOT, currentOs, ensureDocs, osColumn, unverifiedForOtherOs } from "./platform-matrix.mjs";

function git(args) {
  try {
    return execFileSync("git", args, { cwd: ROOT, encoding: "utf8" }).trim();
  } catch (e) {
    return `(git error: ${e.message.split("\n")[0]})`;
  }
}

ensureDocs();
const os = currentOs();
const other = os === "linux" ? "win32" : os === "win32" ? "linux" : null;
const branch = git(["rev-parse", "--abbrev-ref", "HEAD"]);
const upstream = git(["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]);
const base = upstream.startsWith("(git error") ? "origin/main" : upstream;
const unpushed = git(["log", "--oneline", `${base}..HEAD`]);
const dirty = git(["status", "--porcelain"]);

console.log(`== switch:out (${branch}, ${osColumn(os) ?? os}) ==`);
console.log("\nUnpushed commits:");
console.log(unpushed ? unpushed.replace(/^/gm, "  ") : "  (none)");
console.log("\nDirty files:");
console.log(dirty ? dirty.replace(/^/gm, "  ") : "  (clean)");

const otherLabel = other ? osColumn(other) : "other OS";
const unverified = other ? unverifiedForOtherOs(os) : [];
console.log(`\nUnverified on ${otherLabel}: ${unverified.length} row(s)`);
for (const r of unverified) console.log(`  - ${r.id}: ${r.cell}`);
if (unverified.length === 0) console.log("  (all verified)");

if (unpushed && !unpushed.startsWith("(git error")) {
  console.log("\nPush before switching: git push");
}
