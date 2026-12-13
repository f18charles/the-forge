import OpenFileTabs from "./OpenFileTabs";
import ReviewBanner from "./ReviewBanner";
import FileToolbar from "./FileToolbar";
import EditorPane from "./EditorPane";
import DiffPane from "./DiffPane";
import { useAppStore } from "@/store/useAppStore";
import { selectFileKind } from "@/store/selectors";

export default function FileViewTab() {
  const activeFile = useAppStore((s) => s.activeFile);
  const kind = useAppStore((s) => selectFileKind(s, s.activeFile));
  const fileView = useAppStore((s) =>
    s.activeFile ? (s.fileViewByPath[s.activeFile] ?? "edit") : "edit",
  );

  return (
    <div className="flex flex-col h-full min-h-0">
      <OpenFileTabs />
      {kind !== "plain" && <ReviewBanner />}
      {activeFile ? (
        <>
          <FileToolbar kind={kind} />
          <div className="flex-1 min-h-0">
            {fileView === "changes" && kind === "modified" ? <DiffPane /> : <EditorPane />}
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