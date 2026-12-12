import Button from "@/components/ui/Button";
import Pill from "@/components/ui/Pill";
import { useAppStore } from "@/store/useAppStore";

export default function TopBar() {
  const projectName = useAppStore((s) => s.projectName);
  const projectRoot = useAppStore((s) => s.projectRoot);
  const git = useAppStore((s) => s.git);
  const settings = useAppStore((s) => s.settings);
  const saveSettings = useAppStore((s) => s.saveSettings);
  const stopAll = useAppStore((s) => s.stopAll);
  const setMainTab = useAppStore((s) => s.setMainTab);
  const openProjectViaDialog = useAppStore((s) => s.openProjectViaDialog);

  return (
    <header className="flex items-center justify-between h-10 px-3 bg-card border-b border-line shrink-0">
      <div className="flex items-center gap-3">
        <span className="font-bold text-primary tracking-wide">◆ FORGE</span>
        {projectRoot && (
          <>
            <span className="text-muted">/ {projectName}</span>
            <Pill tone="secondary">
              ⎇ {git.branch}
              {git.dirty ? "*" : ""}
            </Pill>
          </>
        )}
      </div>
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
              <option value="deepseek-pro">deepseek-pro</option>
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
      </div>
    </header>
  );
}