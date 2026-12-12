import { useAppStore } from "@/store/useAppStore";
import { selectChangedFiles } from "@/store/selectors";

export default function ChangesList() {
  const changes = useAppStore(selectChangedFiles);
  const openFile = useAppStore((s) => s.openFile);

  if (changes.length === 0) {
    return <div className="text-[12px] text-faint">No pending changes</div>;
  }

  return (
    <div className="font-mono text-[12px] space-y-1">
      {changes.map((c) => {
        const letter = c.kind === "new" ? "A" : c.kind === "modified" ? "M" : "D";
        const color =
          c.kind === "new" ? "text-secondary" : c.kind === "modified" ? "text-warn" : "text-error";
        return (
          <button
            key={c.path}
            className="flex w-full items-center gap-2 text-left hover:bg-white/5 px-1 py-0.5 rounded"
            onClick={() => void openFile(c.path)}
          >
            <span className={color}>{letter}</span>
            <span className="truncate">{c.path}</span>
            <span className="ml-auto text-secondary">+{c.additions}</span>
            <span className="text-error">−{c.deletions}</span>
          </button>
        );
      })}
    </div>
  );
}