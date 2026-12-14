// Runs before the workbench modules so boot failures are visible in stdout.
import { reportError } from "./bridge";

window.addEventListener("error", (e) => {
  void reportError(`window error: ${e.message} @ ${e.filename}:${e.lineno}`);
});
window.addEventListener("unhandledrejection", (e) => {
  void reportError(`unhandled rejection: ${String(e.reason)}`);
});

void import("./boot").catch((e) => {
  void reportError(`module import failed: ${String(e)}`);
});
