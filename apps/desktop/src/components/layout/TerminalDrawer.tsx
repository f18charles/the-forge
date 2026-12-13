import "@xterm/xterm/css/xterm.css";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import { useEffect, useRef, useState } from "react";
import { getBridge } from "@/bridge";
import { cn } from "@/lib/cn";
import { terminalBus } from "@/store/subscribe";
import { useAppStore } from "@/store/useAppStore";
import type { ProcessState } from "@/types/protocol";

const DOT: Record<ProcessState, string> = {
  running: "text-secondary",
  exited: "text-faint",
  failed: "text-error",
};

function errMessage(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return String(e);
}

interface XTermViewProps {
  processId: string;
  /** Visible tab. Hidden terminals stay mounted so their output is kept. */
  active: boolean;
  /** Whole drawer visible. Used to refit after the drawer is shown again. */
  drawerOpen: boolean;
}

function XTermView({ processId, active, drawerOpen }: XTermViewProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  const termRef = useRef<Terminal | null>(null);
  const fitRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const bridge = getBridge();

    const term = new Terminal({
      fontFamily: "Consolas, Menlo, monospace",
      fontSize: 12,
      cursorBlink: true,
      theme: {
        background: "#0d0d0d",
        foreground: "#e0e0e0",
        cursor: "#BB86FC",
        selectionBackground: "#bb86fc44",
      },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(host);
    termRef.current = term;

    const doFit = () => {
      // Fitting a hidden (zero-size) element is a no-op, so this is safe.
      try {
        fit.fit();
        if (term.cols > 0 && term.rows > 0) {
          void bridge.termResize(processId, term.cols, term.rows).catch(() => {});
        }
      } catch {
        /* element not measurable yet */
      }
    };
    fitRef.current = doFit;

    const offOutput = terminalBus.on(processId, (data) => term.write(data));
    const onData = term.onData((data) => {
      void bridge.termInput(processId, data).catch(() => {});
    });
    const ro = new ResizeObserver(doFit);
    ro.observe(host);
    doFit();

    return () => {
      ro.disconnect();
      onData.dispose();
      offOutput();
      term.dispose();
      termRef.current = null;
      fitRef.current = null;
    };
  }, [processId]);

  useEffect(() => {
    if (active && drawerOpen) {
      const id = requestAnimationFrame(() => {
        fitRef.current?.();
        termRef.current?.focus();
      });
      return () => cancelAnimationFrame(id);
    }
  }, [active, drawerOpen]);

  return <div ref={hostRef} className={cn("h-full w-full px-2 pt-1", active ? "block" : "hidden")} />;
}

export default function TerminalDrawer() {
  const open = useAppStore((s) => s.terminalOpen);
  const processes = useAppStore((s) => s.processes);
  const activeTerminalId = useAppStore((s) => s.activeTerminalId);
  const toggleTerminal = useAppStore((s) => s.toggleTerminal);
  const setStatus = useAppStore((s) => s.setStatus);
  const [closed, setClosed] = useState<string[]>([]);

  const tabs = processes.filter((p) => !closed.includes(p.id));
  const active = tabs.find((p) => p.id === activeTerminalId) ?? tabs[0] ?? null;

  async function openShell() {
    try {
      const p = await getBridge().termOpen("shell", "");
      useAppStore.setState((s) => ({
        activeTerminalId: p.id,
        processes: s.processes.some((x) => x.id === p.id) ? s.processes : [...s.processes, p],
      }));
    } catch (e) {
      setStatus(`Could not open terminal: ${errMessage(e)}`);
    }
  }

  async function closeTab(id: string) {
    setClosed((c) => [...c, id]);
    if (activeTerminalId === id) {
      const next = tabs.find((p) => p.id !== id);
      useAppStore.setState({ activeTerminalId: next ? next.id : null });
    }
    try {
      await getBridge().termClose(id);
    } catch (e) {
      setStatus(`Could not close terminal: ${errMessage(e)}`);
    }
  }

  // Always mounted (hidden when closed) so terminal output survives closing the drawer.
  return (
    <div
      className={cn(
        "h-44 shrink-0 flex-col bg-[#0d0d0d] border-t border-line",
        open ? "flex" : "hidden",
      )}
    >
      <div className="flex items-center justify-between bg-panel text-[11px] text-muted shrink-0">
        <div className="flex items-center min-w-0 overflow-x-auto">
          <span className="px-3 tracking-widest shrink-0">TERMINAL</span>
          {tabs.map((p) => (
            <div
              key={p.id}
              className={cn(
                "flex items-center gap-1.5 px-3 py-1 border-b-2 cursor-pointer whitespace-nowrap",
                active?.id === p.id
                  ? "text-primary border-primary"
                  : "border-transparent hover:text-text",
              )}
              onClick={() => useAppStore.setState({ activeTerminalId: p.id })}
            >
              <span className={DOT[p.state]}>●</span>
              <span>{p.label}</span>
              {p.errorCount > 0 && <span className="text-error">{p.errorCount} err</span>}
              <button
                type="button"
                className="ml-1 text-faint hover:text-text"
                title="Close terminal"
                onClick={(e) => {
                  e.stopPropagation();
                  void closeTab(p.id);
                }}
              >
                ✕
              </button>
            </div>
          ))}
          <button
            type="button"
            className="px-3 py-1 text-primary hover:text-text"
            title="New shell"
            onClick={() => void openShell()}
          >
            ＋
          </button>
        </div>
        <button
          type="button"
          className="px-3 py-1 hover:text-text shrink-0"
          onClick={() => toggleTerminal(false)}
        >
          ✕ close
        </button>
      </div>

      <div className="relative flex-1 min-h-0">
        {tabs.map((p) => (
          <div key={p.id} className={cn("absolute inset-0", active?.id === p.id ? "block" : "hidden")}>
            <XTermView processId={p.id} active={active?.id === p.id} drawerOpen={open} />
          </div>
        ))}
        {tabs.length === 0 && (
          <div className="h-full flex items-center justify-center gap-3 text-faint text-[12px]">
            No terminals open.
            <button
              type="button"
              className="text-primary hover:underline"
              onClick={() => void openShell()}
            >
              Open a shell
            </button>
          </div>
        )}
      </div>
    </div>
  );
}