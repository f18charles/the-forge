import { useEffect, useState } from "react";
import Button from "@/components/ui/Button";
import MenuBar from "./MenuBar";
import { useAppStore } from "@/store/useAppStore";
import { appWindow } from "@/lib/window";

type WinControlsProps = {
  maximized: boolean;
  onMinimize: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
};

function WindowControls({
  maximized,
  onMinimize,
  onToggleMaximize,
  onClose,
}: WinControlsProps) {
  return (
    <div className="hidden sm:flex items-center h-10 -mr-3 ml-1">
      <button
        type="button"
        aria-label="Minimize"
        onClick={onMinimize}
        className="w-11 h-full hover:bg-white/10"
      >
        –
      </button>
      <button
        type="button"
        aria-label={maximized ? "Restore" : "Maximize"}
        onClick={onToggleMaximize}
        className="w-11 h-full hover:bg-white/10"
      >
        {maximized ? "❐" : "▢"}
      </button>
      <button
        type="button"
        aria-label="Close"
        onClick={onClose}
        className="w-11 h-full hover:bg-error hover:text-black"
      >
        ✕
      </button>
    </div>
  );
}

export default function TopBar() {
  const projectRoot = useAppStore((s) => s.projectRoot);
  const settings = useAppStore((s) => s.settings);
  const saveSettings = useAppStore((s) => s.saveSettings);
  const stopAll = useAppStore((s) => s.stopAll);
  const setMainTab = useAppStore((s) => s.setMainTab);
  const openProjectViaDialog = useAppStore((s) => s.openProjectViaDialog);

  const [frameless, setFrameless] = useState(false);
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void (async () => {
      const win = await appWindow();
      if (!win) return;
      try {
        setFrameless(!(await win.isDecorated()));
        setMaximized(await win.isMaximized());
        unlisten = await win.onResized(async () => {
          setMaximized(await win.isMaximized());
        });
      } catch {
        /* window API unavailable */
      }
    })();
    return () => unlisten?.();
  }, []);

  const withWin = (fn: (w: NonNullable<Awaited<ReturnType<typeof appWindow>>>) => void) =>
    void appWindow().then((w) => {
      if (w) fn(w);
    });

  return (
    <header className="flex items-center justify-between h-10 px-3 bg-card border-b border-line shrink-0 select-none">
      <div className="flex items-center gap-3 h-full">
        <span
          className="font-bold text-primary tracking-wide"
          data-tauri-drag-region
        >
          ◆ FORGE
        </span>
        <div className="hidden lg:flex">
          <MenuBar />
        </div>
      </div>

      <div
        className="flex-1 h-full"
        data-tauri-drag-region
        onDoubleClick={() => withWin((w) => void w.toggleMaximize())}
      />

      <div className="flex items-center gap-2 text-muted">
        {!projectRoot && (
          <Button variant="outline" size="sm" onClick={openProjectViaDialog}>
            Open project…
          </Button>
        )}
        {projectRoot && (
          <>
            <span>Model:</span>
            <select
              className="bg-[#2a2a2a] border border-[#383838] rounded px-2 py-1 text-text"
              value={settings.models.architect}
              onChange={(e) =>
                saveSettings({
                  ...settings,
                  models: { ...settings.models, architect: e.target.value },
                })
              }
            >
              <option value="deepseek-v4-pro">deepseek-v4-pro</option>
              <option value="deepseek-flash">deepseek-flash</option>
              <option value="claude-opus">claude-opus</option>
              <option value="claude-sonnet">claude-sonnet</option>
            </select>
            <Button variant="danger" size="sm" onClick={stopAll}>
              ■ Stop all
            </Button>
          </>
        )}
        <Button
          variant="ghost"
          size="sm"
          aria-label="Settings"
          onClick={() => setMainTab("settings")}
        >
          ⚙
        </Button>
        {frameless && (
          <WindowControls
            maximized={maximized}
            onMinimize={() => withWin((w) => void w.minimize())}
            onToggleMaximize={() => withWin((w) => void w.toggleMaximize())}
            onClose={() => withWin((w) => void w.close())}
          />
        )}
      </div>
    </header>
  );
}
