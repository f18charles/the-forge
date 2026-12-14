import { useCallback, useEffect, useRef, useState } from "react";
import {
  acceptFile,
  devStageFile,
  formatError,
  listStaged,
  rejectFile,
  type PendingFile,
} from "./bridge";
import { bootWorkbench, openStagedDiff } from "./workbench";
import { reportError } from "./bridge";

type Tab = "agents" | "file" | "arch";

function ReviewDock() {
  const [staged, setStaged] = useState<PendingFile[]>([]);
  const [status, setStatus] = useState("");
  const [error, setError] = useState(false);
  const mounted = useRef(true);

  const refresh = useCallback(async () => {
    try {
      const next = await listStaged();
      if (mounted.current) setStaged(next);
    } catch (e) {
      if (mounted.current) {
        setStatus(formatError(e));
        setError(true);
      }
    }
  }, []);

  useEffect(() => {
    mounted.current = true;
    void refresh();
    const timer = window.setInterval(() => void refresh(), 1500);
    return () => {
      mounted.current = false;
      window.clearInterval(timer);
    };
  }, [refresh]);

  const accept = async (file: PendingFile) => {
    try {
      await acceptFile(file.path, file.proposedHash);
      setStatus(`Accepted ${file.path}`);
      setError(false);
    } catch (e) {
      setStatus(
        `Accept failed (${file.path}): ${formatError(e)} — the file changed since review; reopen the diff`,
      );
      setError(true);
    }
    await refresh();
  };

  const reject = async (file: PendingFile) => {
    try {
      await rejectFile(file.path);
      setStatus(`Rejected ${file.path}`);
      setError(false);
    } catch (e) {
      setStatus(`Reject failed: ${formatError(e)}`);
      setError(true);
    }
    await refresh();
  };

  const stageDemo = async () => {
    try {
      await devStageFile(
        "src/spike-demo.ts",
        `// staged by the spike at ${new Date().toISOString()}\nexport const spike = true\n`,
      );
      setStatus("Staged src/spike-demo.ts");
      setError(false);
    } catch (e) {
      setStatus(`Stage failed: ${formatError(e)}`);
      setError(true);
    }
    await refresh();
  };

  return (
    <div className="dock">
      <div className="dock-head">
        <strong>Agent review</strong>
        <span className="dock-count">{staged.length} staged</span>
        <button onClick={() => void stageDemo()}>Stage demo file</button>
        {status && <span className={error ? "dock-error" : "dock-status"}>{status}</span>}
      </div>
      <div className="dock-list">
        {staged.length === 0 && <span className="dock-empty">Nothing staged.</span>}
        {staged.map((file) => (
          <div key={file.path} className="dock-item">
            <span className={`kind kind-${file.kind}`}>{file.kind}</span>
            <button className="link" onClick={() => void openStagedDiff(file.path)}>
              {file.path}
            </button>
            <span className="hash">{file.proposedHash.slice(0, 7)}</span>
            <button onClick={() => void accept(file)}>Accept</button>
            <button onClick={() => void reject(file)}>Reject</button>
          </div>
        ))}
      </div>
    </div>
  );
}

export default function App() {
  const [tab, setTab] = useState<Tab>("file");
  const [root, setRoot] = useState("");

  useEffect(() => {
    bootWorkbench(setRoot).catch((e) => {
      console.error("workbench boot failed", e);
      setRoot(`boot failed: ${String(e)}`);
      void reportError(`workbench boot failed: ${String(e)}`);
    });
  }, []);

  useEffect(() => {
    if (tab === "file") {
      requestAnimationFrame(() => window.dispatchEvent(new Event("resize")));
    }
  }, [tab]);

  return (
    <div className="app">
      <header className="chrome">
        <span className="logo">FORGE WORKBENCH</span>
        <button>Placeholder</button>
        <button>Placeholder</button>
        <nav className="tabs">
          {(["agents", "file", "arch"] as Tab[]).map((t) => (
            <button
              key={t}
              className={tab === t ? "tab active" : "tab"}
              onClick={() => setTab(t)}
            >
              {t === "agents" ? "Agents" : t === "file" ? "File View" : "Architecture"}
            </button>
          ))}
        </nav>
        <span className="root" title={root}>
          {root}
        </span>
      </header>

      <div className="panes">
        <section className="pane" style={{ display: tab === "agents" ? "flex" : "none" }}>
          <div className="placeholder">Agents — placeholder</div>
        </section>

        <section className="pane" style={{ display: tab === "file" ? "flex" : "none" }}>
          <ReviewDock />
          <div className="wb-grid">
            <div id="wb-titlebar" className="wb-titlebar" />
            <div id="wb-banner" className="wb-banner" />
            <div id="wb-activity" className="wb-activity" />
            <div id="wb-sidebar" className="wb-sidebar" />
            <div id="wb-editor" className="wb-editor" />
            <div id="wb-aux" className="wb-aux" />
            <div id="wb-panel" className="wb-panel" />
            <div id="wb-status" className="wb-status" />
          </div>
        </section>

        <section className="pane" style={{ display: tab === "arch" ? "flex" : "none" }}>
          <div className="placeholder">Architecture — placeholder</div>
        </section>
      </div>
    </div>
  );
}
