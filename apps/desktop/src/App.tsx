import { useEffect } from "react";
import TopBar from "@/components/layout/TopBar";
import LeftSidebar from "@/components/layout/LeftSidebar";
import RightSidebar from "@/components/layout/RightSidebar";
import MainTabs from "@/components/layout/MainTabs";
import TerminalDrawer from "@/components/layout/TerminalDrawer";
import StatusBar from "@/components/layout/StatusBar";
import { initBridge } from "@/store/subscribe";
import { ensureMonaco } from "@/lib/monaco";

export default function App() {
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

  return (
    <div className="flex flex-col h-full">
      <TopBar />
      <div className="flex flex-1 min-h-0">
        <LeftSidebar />
        <MainTabs />
        <RightSidebar />
      </div>
      <TerminalDrawer />
      <StatusBar />
    </div>
  );
}