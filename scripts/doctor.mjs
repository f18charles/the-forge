#!/usr/bin/env node
// Cross-platform toolchain and OS prerequisite doctor.
// Usage: pnpm doctor  (node scripts/doctor.mjs)

import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

const results = [];
function pass(name, detail) {
  results.push({ status: "PASS", name, detail });
}
function fail(name, detail, fix) {
  results.push({ status: "FAIL", name, detail, fix });
}
function warn(name, detail, fix) {
  results.push({ status: "WARN", name, detail, fix });
}

function run(cmd, args = []) {
  const r = spawnSync(cmd, args, { encoding: "utf8", windowsHide: true });
  return { ok: r.status === 0, out: (r.stdout || r.stderr || "").trim() };
}

function versionOf(bin, args = ["--version"]) {
  const r = run(bin, args);
  return r.ok ? r.out.split("\n")[0].trim() : null;
}

const isWin = process.platform === "win32";
const isLinux = process.platform === "linux";
const isMac = process.platform === "darwin";

console.log(`Forge doctor — ${os.type()} ${os.release()} (${process.platform}/${process.arch})`);

// --- Tool versions against the pinned toolchain ---
const pins = {
  node: (readFileSync(path.join(ROOT, ".nvmrc"), "utf8").trim() || "24").split(".")[0],
  pnpm: (JSON.parse(readFileSync(path.join(ROOT, "package.json"), "utf8")).packageManager || "pnpm@12.23.0").split("@")[1],
  rust: (readFileSync(path.join(ROOT, "rust-toolchain.toml"), "utf8").match(/channel\s*=\s*"([^"]+)"/)?.[1] || "stable"),
};

const toolVersions = {
  rustc: versionOf("rustc", ["--version"]),
  cargo: versionOf("cargo", ["--version"]),
  node: versionOf("node", ["--version"]),
  pnpm: versionOf("pnpm", ["--version"]),
  git: versionOf("git", ["--version"]),
};
for (const [name, v] of Object.entries(toolVersions)) {
  console.log(`  ${name}: ${v ?? "missing"}`);
}

const nodeMajor = toolVersions.node ? Number(toolVersions.node.replace(/^v/, "").split(".")[0]) : 0;
if (nodeMajor >= 20) pass("Node >= 20", toolVersions.node);
else
  fail(
    "Node >= 20",
    toolVersions.node ?? "not found",
    isWin ? "winget install OpenJS.NodeJS.LTS" : "bash scripts/setup-ubuntu.sh",
  );

if (toolVersions.pnpm === pins.pnpm) pass(`pnpm ${pins.pnpm}`, toolVersions.pnpm);
else if (toolVersions.pnpm)
  fail(
    `pnpm ${pins.pnpm}`,
    `found ${toolVersions.pnpm}`,
    `corepack enable ; corepack prepare pnpm@${pins.pnpm} --activate`,
  );
else fail(`pnpm ${pins.pnpm}`, "not found", `corepack enable ; corepack prepare pnpm@${pins.pnpm} --activate`);

if (toolVersions.rustc && toolVersions.cargo) {
  const rustup = run("rustup", ["show", "active-toolchain"]);
  if (rustup.ok && pins.rust !== "stable" && !rustup.out.includes(pins.rust)) {
    warn(`Rust ${pins.rust}`, rustup.out, "rustup toolchain install stable");
  } else pass(`Rust (${pins.rust})`, toolVersions.rustc);
} else {
  fail("Rust", "rustc/cargo not found", isWin ? "winget install Rustlang.Rustup" : "bash scripts/setup-ubuntu.sh");
}

if (toolVersions.git) pass("Git", toolVersions.git);
else fail("Git", "not found", isWin ? "winget install Git.Git" : "sudo apt-get install -y git");

// --- OS-specific prerequisites ---
if (isLinux) {
  const webkit = run("pkg-config", ["--exists", "webkit2gtk-4.1"]);
  if (webkit.ok) pass("WebKitGTK 4.1 dev", "pkg-config webkit2gtk-4.1 found");
  else
    fail(
      "WebKitGTK 4.1 dev",
      "pkg-config webkit2gtk-4.1 failed",
      "sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential libssl-dev libayatana-appindicator3-dev librsvg2-dev patchelf",
    );

  const gtk = run("pkg-config", ["--exists", "gtk+-3.0"]);
  if (gtk.ok) pass("GTK 3 dev", "pkg-config gtk+-3.0 found");
  else fail("GTK 3 dev", "pkg-config gtk+-3.0 failed", "sudo apt-get install -y libgtk-3-dev");

  const secret = run("pkg-config", ["--exists", "libsecret-1"]);
  if (secret.ok) pass("libsecret dev", "pkg-config libsecret-1 found");
  else fail("libsecret dev", "pkg-config libsecret-1 failed", "sudo apt-get install -y libsecret-1-dev");

  const dbus = process.env.DBUS_SESSION_BUS_ADDRESS;
  let keyringOk = false;
  if (dbus) {
    const probe = run("gdbus", [
      "call",
      "--session",
      "--dest",
      "org.freedesktop.secrets",
      "--object-path",
      "/org/freedesktop/secrets",
      "--method",
      "org.freedesktop.DBus.Peer.Ping",
    ]);
    keyringOk = probe.ok;
  }
  if (keyringOk) pass("Secret Service (keyring)", "org.freedesktop.secrets reachable");
  else
    warn(
      "Secret Service (keyring)",
      dbus ? "org.freedesktop.secrets not reachable" : "no D-Bus session",
      "Start gnome-keyring (gnome-keyring-daemon --start --components=secrets) with a D-Bus session; " +
        "if unavailable, Forge offers an opt-in encrypted-file fallback in Settings",
    );

  const watches = run("sysctl", ["-n", "fs.inotify.max_user_watches"]);
  const n = Number(watches.out);
  if (Number.isFinite(n) && n >= 8192) pass("inotify watches", String(n));
  else
    warn(
      "inotify watches",
      watches.out || "unknown",
      "echo 'fs.inotify.max_user_watches=524288' | sudo tee -a /etc/sysctl.conf && sudo sysctl -p",
    );
} else if (isWin) {
  const candidates = [
    process.env["ProgramFiles(x86)"],
    process.env.ProgramFiles,
  ].filter(Boolean);
  const webview = candidates.some((base) =>
    existsSync(path.join(base, "Microsoft", "EdgeWebView", "Application")),
  );
  if (webview) pass("WebView2 runtime", "EdgeWebView Application folder found");
  else
    fail(
      "WebView2 runtime",
      "Microsoft\\EdgeWebView\\Application not found",
      "winget install Microsoft.EdgeWebView2Runtime",
    );

  let msvc = Boolean(run("where", ["link.exe"]).ok);
  if (!msvc) {
    const vswhere = path.join(
      process.env["ProgramFiles(x86)"] || "C:\\Program Files (x86)",
      "Microsoft Visual Studio",
      "Installer",
      "vswhere.exe",
    );
    if (existsSync(vswhere)) {
      const loc = run(vswhere, ["-latest", "-products", "*", "-property", "installationPath"]);
      if (loc.ok && loc.out) {
        const msvcDir = path.join(loc.out.trim(), "VC", "Tools", "MSVC");
        if (existsSync(msvcDir)) {
          msvc = readdirSync(msvcDir).some((v) =>
            existsSync(path.join(msvcDir, v, "bin", "Hostx64", "x64", "link.exe")),
          );
        }
      }
    }
  }
  if (msvc) pass("MSVC linker", "link.exe found");
  else
    fail(
      "MSVC linker",
      "link.exe not found",
      "winget install Microsoft.VisualStudio.2022.BuildTools --override \"--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended\"",
    );

  const cred = run("cmdkey", ["/list"]);
  if (cred.ok) pass("Credential Manager", "cmdkey available");
  else warn("Credential Manager", "cmdkey failed", "Check Windows Credential Manager service");
} else if (isMac) {
  pass("macOS", "prerequisites are not scripted for macOS yet");
} else {
  warn("OS", process.platform, "no specific prerequisite checks for this platform");
}

// --- Summary ---
const failed = results.filter((r) => r.status === "FAIL");
console.log("\nChecklist:");
for (const r of results) {
  console.log(`  [${r.status}] ${r.name}: ${r.detail}`);
  if (r.fix && r.status !== "PASS") console.log(`         fix: ${r.fix}`);
}
console.log(
  `\n${failed.length === 0 ? "PASS" : "FAIL"} — ${results.filter((r) => r.status === "PASS").length} passed, ` +
    `${results.filter((r) => r.status === "WARN").length} warnings, ${failed.length} failed`,
);
process.exit(failed.length === 0 ? 0 : 1);
