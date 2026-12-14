import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { reportError } from "./bridge";
import "./forge/forge.css";
import "./style.css";

window.addEventListener("error", (e) => {
  void reportError(`${e.message} @ ${e.filename}:${e.lineno}`);
});
window.addEventListener("unhandledrejection", (e) => {
  void reportError(`unhandled rejection: ${String(e.reason)}`);
});

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
