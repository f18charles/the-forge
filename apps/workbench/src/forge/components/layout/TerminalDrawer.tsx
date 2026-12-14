import { useEffect, useRef, useState } from "react";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import { useAppStore } from "@/store/useAppStore";
import { getBridge } from "@/bridge";
import { terminalBus } from "@/store/subscribe";
import type { ShellProfile } from "@/types/protocol";

export default function TerminalDrawer() {
  const open = useAppStore((s) => s.terminalOpen);
  const processes = useAppStore((s) => s.processes);
  const activeTerminalId = useAppStore((s) => s.activeTerminalId);
  const setActiveTerminal = useAppStore((s) => s.setActiveTerminal);
  const toggleTerminal = useAppStore((s) => s.toggleTerminal);
  const term = useRef<Terminal | null>(null);
  const fit = useRef<FitAddon | null>(null);
  const hostRef = useRef<HTMLDivElement | null>(null);
  const [profiles, setProfiles] = useState<ShellProfile[]>([]);
  const defaultProfile = useAppStore((s) => s.settings.terminal?.defaultProfile ?? "");
  const [profileId, setProfileId] = useState(defaultProfile);

  const tabs = processes.filter((p) => p.state !== "exited");
  const active = tabs.find((p) => p.id === activeTerminalId) ?? tabs[0];

  useEffect(() => {
    let cancelled = false;
    getBridge()
      .listShellProfiles()
      .then((list) => {
        if (cancelled) return;
        setProfiles(list);
        setProfileId((cur) => cur || defaultProfile || list[0]?.id || "");
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [defaultProfile]);

  useEffect(() => {
    if (!open || !active || !hostRef.current) return;
    const el = hostRef.current;
    const instance = new Terminal({
      fontFamily: "Consolas, Menlo, monospace",
      fontSize: 12,
      theme: { background: "#0d0d0d", foreground: "#e0e0e0" },
      cursorBlink: true,
      convertEol: true,
    });
    const addon = new FitAddon();
    instance.loadAddon(addon);
    instance.open(el);
    addon.fit();
    term.current = instance;
    fit.current = addon;

    terminalBus.replay(active.id, (data) => instance.write(data));
    const offOutput = terminalBus.on(active.id, (data) => instance.write(data));
    const offInput = instance.onData((data) => {
      void getBridge()
        .termInput(active.id, data)
        .catch(() => undefined);
    });

    const observer = new ResizeObserver(() => {
      addon.fit();
      void getBridge()
        .termResize(active.id, instance.cols, instance.rows)
        .catch(() => undefined);
    });
    observer.observe(el);

    return () => {
      observer.disconnect();
      offInput.dispose();
      offOutput();
      instance.dispose();
      term.current = null;
      fit.current = null;
    };
  }, [open, active?.id]);

  const openShell = async () => {
    try {
      const selected = profileId || profiles[0]?.id || "";
      const info = await getBridge().termOpen("shell", "", selected || undefined);
      setActiveTerminal(info.id);
      toggleTerminal(true);
    } catch {
      /* surfaced by the status bar */
    }
  };

  if (!open) return null;

  return (
    <div data-testid="terminal" className="h-44 shrink-0 bg-[#0d0d0d] border-t border-line flex flex-col">
      <div className="flex items-center gap-1 h-7 px-2 bg-panel2 border-b border-line text-[11px]">
        <span className="text-faint tracking-wide mr-2">TERMINAL</span>
        <select
          aria-label="Shell profile"
          value={profileId}
          onChange={(e) => setProfileId(e.target.value)}
          className="bg-[#2a2a2a] border border-[#383838] rounded px-1 text-[11px] text-text"
        >
          {profiles.length === 0 && <option value="">Default shell</option>}
          {profiles.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>
        {tabs.map((p) => (
          <button
            key={p.id}
            type="button"
            data-testid="terminal-tab"
            onClick={() => setActiveTerminal(p.id)}
            className={
              "px-2 h-full " +
              (active?.id === p.id ? "text-primary border-b border-primary" : "text-muted")
            }
          >
            {p.label}
          </button>
        ))}
        <button
          type="button"
          data-testid="terminal-new"
          onClick={() => void openShell()}
          className="px-2 text-muted hover:text-text"
          title="New shell"
        >
          +
        </button>
        <div className="flex-1" />
        <button
          type="button"
          onClick={() => toggleTerminal(false)}
          className="px-2 text-muted hover:text-error"
          title="Close terminal"
        >
          ✕
        </button>
      </div>
      <div className="flex-1 min-h-0">
        {active ? (
          <div ref={hostRef} className="h-full w-full px-1" />
        ) : (
          <div className="h-full flex items-center justify-center text-faint text-[12px]">
            No terminal open. Press + to start a shell.
          </div>
        )}
      </div>
    </div>
  );
}
