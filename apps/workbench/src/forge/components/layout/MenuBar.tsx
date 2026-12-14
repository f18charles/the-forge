import { useEffect, useRef, useState } from "react";
import Menu, { type MenuItem } from "./Menu";
import { useAppStore } from "@/store/useAppStore";
import { appWindow } from "@/lib/window";
import { executeCommand } from "./workbenchCommands";

type MenuName = "File" | "Edit" | "View" | "Agent" | "Help";
const NAMES: MenuName[] = ["File", "Edit", "View", "Agent", "Help"];

function exec(cmd: string) {
  void executeCommand(`forge.edit.${cmd}`, () => {
    try {
      document.execCommand(cmd);
    } catch {
      /* the focused element does not support this command */
    }
  });
}

function commandEnabled(cmd: string): boolean {
  try {
    return document.queryCommandEnabled(cmd);
  } catch {
    return false;
  }
}

export default function MenuBar() {
  const [open, setOpen] = useState<MenuName | null>(null);
  const [modal, setModal] = useState<"about" | "shortcuts" | null>(null);
  const ref = useRef<HTMLDivElement | null>(null);

  const setMainTab = useAppStore((s) => s.setMainTab);
  const toggleTerminal = useAppStore((s) => s.toggleTerminal);
  const stopAll = useAppStore((s) => s.stopAll);
  const createSession = useAppStore((s) => s.createSession);
  const openProjectViaDialog = useAppStore((s) => s.openProjectViaDialog);
  const projectRoot = useAppStore((s) => s.projectRoot);
  const setStatus = useAppStore((s) => s.setStatus);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(null);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(null);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const build = (name: MenuName): MenuItem[] => {
    switch (name) {
      case "File":
        return [
          { label: "Open project…", action: () => void openProjectViaDialog() },
          { label: "", separator: true },
          { label: "New File…", action: () => void executeCommand("forge.file.newFile") },
          { label: "New Folder…", action: () => void executeCommand("forge.file.newFolder") },
          { label: "Rename…", action: () => void executeCommand("forge.file.rename") },
          { label: "Delete", action: () => void executeCommand("forge.file.delete") },
          { label: "Copy As…", action: () => void executeCommand("forge.file.copy") },
          { label: "Reveal in File Manager", action: () => void executeCommand("forge.file.reveal") },
          { label: "Save", shortcut: "Ctrl+S", action: () => void executeCommand("forge.file.save") },
          { label: "", separator: true },
          { label: "Open settings", shortcut: "Ctrl+,", action: () => setMainTab("settings") },
          { label: "", separator: true },
          { label: "Quit", action: () => void appWindow().then((w) => w?.close()) },
        ];
      case "Edit":
        return [
          { label: "Command Palette…", shortcut: "Ctrl+Shift+P", action: () => void executeCommand("workbench.action.showCommands") },
          { label: "", separator: true },
          { label: "Undo", shortcut: "Ctrl+Z", disabled: !commandEnabled("undo"), action: () => exec("undo") },
          { label: "Redo", shortcut: "Ctrl+Shift+Z", disabled: !commandEnabled("redo"), action: () => exec("redo") },
          { label: "", separator: true },
          { label: "Cut", shortcut: "Ctrl+X", disabled: !commandEnabled("cut"), action: () => exec("cut") },
          { label: "Copy", shortcut: "Ctrl+C", disabled: !commandEnabled("copy"), action: () => exec("copy") },
          { label: "Paste", shortcut: "Ctrl+V", disabled: !commandEnabled("paste"), action: () => exec("paste") },
          { label: "Select all", shortcut: "Ctrl+A", action: () => exec("selectAll") },
        ];
      case "View":
        return [
          { label: "Agents", shortcut: "Ctrl+1", action: () => setMainTab("agents") },
          { label: "File View", shortcut: "Ctrl+2", action: () => setMainTab("files") },
          {
            label: "Architecture & Context",
            shortcut: "Ctrl+3",
            action: () => setMainTab("arch"),
          },
          { label: "Settings", shortcut: "Ctrl+,", action: () => setMainTab("settings") },
          { label: "", separator: true },
          { label: "Quick Open…", shortcut: "Ctrl+P", action: () => void executeCommand("forge.search.files") },
          { label: "Search Text…", shortcut: "Ctrl+Shift+F", action: () => void executeCommand("forge.search.text") },
          { label: "Toggle panel", shortcut: "", action: () => void executeCommand("workbench.action.togglePanel") },
          { label: "Toggle terminal", shortcut: "Ctrl+`", action: () => toggleTerminal() },
        ];
      case "Agent":
        return [
          {
            label: "New session…",
            action: () => void createSession("architect", "Architect"),
          },
          { label: "Stop all", action: () => void stopAll() },
          { label: "", separator: true },
          {
            label: "Open audit log folder",
            disabled: !projectRoot,
            action: () =>
              projectRoot
                ? setStatus(`Audit log: ${projectRoot}/.forge/audit.log`)
                : undefined,
          },
        ];
      case "Help":
        return [
          { label: "About Forge", action: () => setModal("about") },
          { label: "Keyboard shortcuts", action: () => setModal("shortcuts") },
        ];
    }
  };

  return (
    <div ref={ref} className="flex items-center gap-1 text-[12px] text-muted">
      {NAMES.map((name) => (
        <div key={name} className="relative">
          <button
            type="button"
            onClick={() => setOpen((o) => (o === name ? null : name))}
            onMouseEnter={() => {
              if (open) setOpen(name);
            }}
            className={
              "px-2 py-1 rounded hover:bg-white/10 " +
              (open === name ? "bg-white/10 text-text" : "")
            }
          >
            {name}
          </button>
          {open === name && (
            <Menu
              items={build(name)}
              onPick={(item) => {
                setOpen(null);
                item.action?.();
              }}
            />
          )}
        </div>
      ))}

      {modal && (
        <div
          className="fixed inset-0 z-[100] bg-black/60 flex items-center justify-center"
          onMouseDown={() => setModal(null)}
        >
          <div
            className="w-[420px] rounded-lg border border-line bg-card p-5 shadow-2xl"
            onMouseDown={(e) => e.stopPropagation()}
          >
            {modal === "about" ? (
              <>
                <div className="text-primary font-bold text-[15px] mb-3">◆ FORGE</div>
                <div className="space-y-1 text-[12px]">
                  <div>Version: 0.1.0</div>
                  <div>Core: 0.1.0</div>
                  <div>Platform: {navigator.platform || "unknown"}</div>
                </div>
              </>
            ) : (
              <>
                <div className="font-bold mb-3">Keyboard shortcuts</div>
                <div className="space-y-1 text-[12px]">
                  {[
                    ["Ctrl+1 / 2 / 3", "Agents / File View / Architecture"],
                    ["Ctrl+,", "Settings"],
                    ["Ctrl+`", "Toggle terminal"],
                    ["Enter / Shift+Enter", "Send prompt / newline"],
                  ].map(([keys, what]) => (
                    <div key={keys} className="flex justify-between gap-6">
                      <span className="text-muted">{what}</span>
                      <span className="text-faint">{keys}</span>
                    </div>
                  ))}
                </div>
              </>
            )}
            <div className="mt-4 text-right">
              <button
                type="button"
                className="px-3 py-1 rounded bg-primary text-black font-bold"
                onClick={() => setModal(null)}
              >
                Close
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
