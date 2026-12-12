import ErrorCard from "./ErrorCard";
import ChangesList from "./ChangesList";
import { useAppStore } from "@/store/useAppStore";
import { selectUndismissedErrors } from "@/store/selectors";
import { getBridge } from "@/bridge";

export default function ProcessesPanel() {
  const errors = useAppStore(selectUndismissedErrors);
  const processes = useAppStore((s) => s.processes);
  const sessions = useAppStore((s) => s.sessions);
  const toggleTerminal = useAppStore((s) => s.toggleTerminal);

  const openProcess = async (id: string) => {
    useAppStore.setState({ activeTerminalId: id });
    await getBridge().termResize(id, 80, 24).catch(() => {});
    toggleTerminal(true);
  };

  return (
    <div className="flex flex-col">
      {errors.length > 0 && (
        <>
          <div className="px-3 pt-3 pb-2 text-[11px] tracking-widest text-error">
            ERRORS ({errors.length})
          </div>
          <div className="px-3 space-y-2">
            {errors.map((e) => (
              <ErrorCard key={e.id} error={e} />
            ))}
          </div>
        </>
      )}
      <div className="px-3 pt-4 pb-2 text-[11px] tracking-widest text-muted">
        ONGOING PROCESSES
      </div>
      <div className="px-3 space-y-2">
        {sessions.map((s) => (
          <div key={s.id} className="bg-card border border-line rounded-lg p-2">
            <div className="flex justify-between text-[12px]">
              <span>
                <span
                  className={
                    s.state === "running"
                      ? "text-secondary"
                      : s.state === "queued"
                        ? "text-warn"
                        : s.state === "error"
                          ? "text-error"
                          : "text-faint"
                  }
                >
                  ●
                </span>{" "}
                {s.name}
              </span>
              <span className="text-muted">{s.state}</span>
            </div>
            <div className="h-1 rounded bg-line mt-2 overflow-hidden">
              <div
                className="h-full rounded bg-secondary"
                style={{ width: `${Math.round(s.progress * 100)}%` }}
              />
            </div>
            {s.stepLabel && (
              <div className="text-[11px] text-muted mt-1">{s.stepLabel}</div>
            )}
          </div>
        ))}
        {processes.map((p) => (
          <button
            key={p.id}
            className="w-full text-left bg-card border border-line rounded-lg p-2 font-mono text-[12px] hover:border-primary/40"
            onClick={() => void openProcess(p.id)}
          >
            <span className="text-secondary">▶</span> {p.command}
            <span className="float-right">
              {p.errorCount > 0 ? (
                <span className="text-error">
                  {p.errorCount} error{p.errorCount === 1 ? "" : "s"}
                </span>
              ) : p.port ? (
                <span className="text-secondary">:{p.port}</span>
              ) : null}
            </span>
          </button>
        ))}
      </div>
      <div className="px-3 pt-4 pb-2 text-[11px] tracking-widest text-muted">CHANGES</div>
      <div className="px-3 pb-3">
        <ChangesList />
      </div>
    </div>
  );
}