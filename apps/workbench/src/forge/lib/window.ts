import { getCurrentWindow, type Window } from "@tauri-apps/api/window";

export function isTauri(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window)
  );
}

/** The Tauri window handle, or null when the UI runs in a plain browser. */
export async function appWindow(): Promise<Window | null> {
  if (!isTauri()) return null;
  return getCurrentWindow();
}
