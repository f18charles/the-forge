import * as vscode from "vscode";

/** Execute a workbench command when the workbench is up, else run a fallback. */
export async function executeCommand(id: string, fallback?: () => void): Promise<void> {
  try {
    if (id.startsWith("forge.") || id.startsWith("workbench.")) {
      await vscode.commands.executeCommand(id);
      return;
    }
  } catch {
    /* workbench not ready or command absent */
  }
  fallback?.();
}
