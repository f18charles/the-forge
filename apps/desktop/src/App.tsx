import { useEffect } from "react";
import TopBar from "@/components/layout/TopBar";
import LeftSidebar from "@/components/layout/LeftSidebar";
import RightSidebar from "@/components/layout/RightSidebar";
import MainTabs from "@/components/layout/MainTabs";
import TerminalDrawer from "@/components/layout/TerminalDrawer";
import StatusBar from "@/components/layout/StatusBar";
import ResizeHandles from "@/components/layout/ResizeHandles";
import { initBridge } from "@/store/subscribe";
import { ensureMonaco } from "@/lib/monaco";
import { useAppStore } from "@/store/useAppStore";
import { appWindow } from "@/lib/window";

export default function App() {
  const setMainTab = useAppStore((s) => s.setMainTab);
  const toggleTerminal = useAppStore((s) => s.toggleTerminal);
  const projectName = useAppStore((s) => s.projectName);

  useEffect(() => {
    void appWindow().then((w) =>
      w?.setTitle(projectName ? `${projectName} — Forge` : "Forge").catch(() => undefined),
    );
  }, [projectName]);

  useEffect(() => {
    let cleanup: (() => void) | undefined;
    void ensureMonaco();
    initBridge()
      .then((fn) => {
        cleanup = fn;
      })
      .catch((e) => {
        // eslint-disable-next-line no-console
        console.error("bridge init failed", e);
      });
    return () => {
      if (cleanup) cleanup();
    };
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      if (!mod) return;
      if (e.key === "1") {
        e.preventDefault();
        setMainTab("agents");
      } else if (e.key === "2") {
        e.preventDefault();
        setMainTab("files");
      } else if (e.key === "3") {
        e.preventDefault();
        setMainTab("arch");
      } else if (e.key === "`") {
        e.preventDefault();
        toggleTerminal();
      } else if (e.key === ",") {
        e.preventDefault();
        setMainTab("settings");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setMainTab, toggleTerminal]);

  return (
    <div className="flex flex-col h-full min-w-[1000px] overflow-hidden">
      <ResizeHandles />
      <TopBar />
      <div className="flex flex-1 min-h-0">
        <LeftSidebar />
        <div className="flex flex-col flex-1 min-w-0 min-h-0">
          <MainTabs />
          <TerminalDrawer />
        </div>
        <RightSidebar />
      </div>
      <StatusBar />
    </div>
  );
}