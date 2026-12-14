import { useEffect, useState } from "react";
import TopBar from "@/components/layout/TopBar";
import ResizeHandles from "@/components/layout/ResizeHandles";
import SettingsPage from "@/components/settings/SettingsPage";
import AgentsTab from "@/components/agents/AgentsTab";
import ArchitectureTab from "@/components/architecture/ArchitectureTab";
import ForgeReview from "./ForgeReview";
import ForgeUsage from "./ForgeUsage";
import TerminalDrawer from "@/components/layout/TerminalDrawer";
import { initBridge } from "@/store/subscribe";
import { useAppStore } from "@/store/useAppStore";
import { bootWorkbench } from "./workbench";
import { reportError } from "./bridge";
import ForgeSearch, { openSearch, type SearchMode } from "./ForgeSearch";

type Tab = "agents" | "files" | "arch";

const TABS: { id: Tab; label: string }[] = [
  { id: "agents", label: "Agents" },
  { id: "files", label: "File View" },
  { id: "arch", label: "Architecture & Context" },
];

export default function App() {
  const mainTab = useAppStore((s) => s.mainTab);
  const setMainTab = useAppStore((s) => s.setMainTab);
  const projectRoot = useAppStore((s) => s.projectRoot);
  const toggleTerminal = useAppStore((s) => s.toggleTerminal);
  const [searchMode, setSearchMode] = useState<SearchMode | null>(null);

  useEffect(() => {
    let cleanup: (() => void) | undefined;
    void initBridge()
      .then((fn) => {
        cleanup = fn;
      })
      .catch((e) => void reportError(`bridge init failed: ${String(e)}`));
    bootWorkbench().catch((e) => {
      console.error("workbench boot failed", e);
      void reportError(`workbench boot failed: ${String(e)}`);
    });
    return () => {
      if (cleanup) cleanup();
    };
  }, []);

  useEffect(() => {
    const onSearch = (e: Event) => setSearchMode((e as CustomEvent<SearchMode>).detail);
    window.addEventListener("forge-search", onSearch);
    return () => window.removeEventListener("forge-search", onSearch);
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key === "`") {
        e.preventDefault();
        toggleTerminal();
      } else if (mod && !e.shiftKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        e.stopPropagation();
        openSearch("files");
      } else if (mod && e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        e.stopPropagation();
        openSearch("text");
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [toggleTerminal]);

  useEffect(() => {
    if (mainTab === "files") {
      requestAnimationFrame(() => window.dispatchEvent(new Event("resize")));
    }
  }, [mainTab]);

  return (
    <div className="forge-app">
      <TopBar />
      <nav className="forge-tabs" aria-label="Forge tabs">
        {TABS.map((t) => (
          <button
            key={t.id}
            type="button"
            data-tab={t.id}
            className={mainTab === t.id ? "forge-tab active" : "forge-tab"}
            onClick={() => setMainTab(t.id)}
          >
            {t.label}
          </button>
        ))}
        <span className="forge-root" title={projectRoot ?? ""}>
          {projectRoot ?? ""}
        </span>
      </nav>

      <div className="panes">
        <section className="pane" style={{ display: mainTab === "agents" ? "flex" : "none" }}>
          <div className="forge-panel" data-testid="agents-panel">
            <AgentsTab />
          </div>
        </section>

        <section className="pane" style={{ display: mainTab === "files" ? "flex" : "none" }}>
          <ForgeReview />
          <div className="flex flex-1 min-h-0">
          <div className="wb-grid">
            <div id="wb-titlebar" className="wb-titlebar" />
            <div id="wb-banner" className="wb-banner" />
            <div id="wb-activity" className="wb-activity" />
            <div id="wb-sidebar" className="wb-sidebar" />
            <div id="wb-editor" className="wb-editor" />
            <div id="wb-aux" className="wb-aux" />
            <div id="wb-panel" className="wb-panel" />
          </div>
          <ForgeUsage />
          </div>
        </section>

        <section className="pane" style={{ display: mainTab === "arch" ? "flex" : "none" }}>
          <div className="forge-panel" data-testid="arch-panel">
            <ArchitectureTab />
          </div>
        </section>

        <section className="pane" style={{ display: mainTab === "settings" ? "flex" : "none" }}>
          <SettingsPage />
        </section>
      </div>

      <TerminalDrawer />
      {searchMode && <ForgeSearch mode={searchMode} onClose={() => setSearchMode(null)} />}
      <div id="wb-status" className="wb-status" />
    </div>
  );
}
