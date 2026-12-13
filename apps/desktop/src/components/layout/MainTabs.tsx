import { cn } from "@/lib/cn";
import Pill from "@/components/ui/Pill";
import AgentsTab from "@/components/agents/AgentsTab";
import FileViewTab from "@/components/files/FileViewTab";
import ArchitectureTab from "@/components/architecture/ArchitectureTab";
import SettingsPage from "@/components/settings/SettingsPage";
import { useAppStore } from "@/store/useAppStore";

export default function MainTabs() {
  const mainTab = useAppStore((s) => s.mainTab);
  const setMainTab = useAppStore((s) => s.setMainTab);
  const pendingCount = useAppStore((s) => s.pending.length);

  const Tab = ({
    id,
    children,
  }: {
    id: "agents" | "files" | "arch";
    children: React.ReactNode;
  }) => (
    <button
      className={cn(
        "px-3.5 py-2 text-[13px] border-b-2 border-transparent transition-colors",
        mainTab === id
          ? "text-primary border-primary"
          : "text-muted hover:text-text hover:bg-white/5",
      )}
      onClick={() => setMainTab(id)}
    >
      {children}
    </button>
  );

  return (
    <main className="flex-1 min-w-0 min-h-0 flex flex-col bg-bg">
      <div className="flex bg-card border-b border-line shrink-0">
        <Tab id="agents">⚡ Agents</Tab>
        <Tab id="files">
          ▤ File View
          {pendingCount > 0 && (
            <Pill tone="primary" className="ml-1.5">
              {pendingCount}
            </Pill>
          )}
        </Tab>
        <Tab id="arch">◇ Architecture &amp; Context</Tab>
      </div>
      <div className="flex-1 min-h-0 relative">
        {mainTab === "agents" && <AgentsTab />}
        <div className={mainTab === "files" ? "contents" : "hidden"}>
          <FileViewTab />
        </div>
        {mainTab === "arch" && <ArchitectureTab />}
        {mainTab === "settings" && <SettingsPage />}
      </div>
    </main>
  );
}