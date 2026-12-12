import OpenFileTabs from "./OpenFileTabs";
import ReviewBanner from "./ReviewBanner";
import FileToolbar from "./FileToolbar";
import EditorPane from "./EditorPane";
import DiffPane from "./DiffPane";
import { useAppStore } from "@/store/useAppStore";

export default function FileViewTab() {
  const activeFile = useAppStore((s) => s.activeFile);
  const fileView = useAppStore((s) => s.fileView);
  const pending = useAppStore((s) =>
    s.activeFile ? s.pending.find((p) => p.path === s.activeFile) : undefined,
  );

  return (
    <div className="flex flex-col h-full min-h-0">
      <OpenFileTabs />
      {pending && <ReviewBanner />}
      {activeFile ? (
        <>
          <FileToolbar />
          <div className="flex-1 min-h-0">
            {fileView === "changes" && pending ? <DiffPane /> : <EditorPane />}
          </div>
        </>
      ) : (
        <div className="flex-1 flex items-center justify-center text-faint">
          Select a file from the explorer
        </div>
      )}
    </div>
  );
}