// User-initiated file operations exposed through the workbench command service
// and File menu (spec 13 W3). Agent writes still go only through the overlay.

import * as vscode from "vscode";
import { getBridge } from "@/bridge";
import { workspaceRoot } from "./bridge";

function message(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) {
    return String((e as { message: unknown }).message);
  }
  return String(e);
}

async function activeRel(): Promise<string | null> {
  const ed = vscode.window.activeTextEditor;
  if (!ed) return null;
  const root = (await workspaceRoot()).replace(/^\/+/, "").replace(/\/+$/, "");
  const path = ed.document.uri.path.replace(/^\/+/, "");
  if (path === root) return "";
  if (path.startsWith(root + "/")) return path.slice(root.length + 1);
  return path;
}

async function refreshExplorer(): Promise<void> {
  try {
    await vscode.commands.executeCommand("workbench.files.action.refreshFilesExplorer");
  } catch {
    /* explorer not ready */
  }
}

async function openRel(rel: string): Promise<void> {
  const root = (await workspaceRoot()).replace(/\/+$/, "");
  const uri = vscode.Uri.file(`${root}/${rel}`);
  const doc = await vscode.workspace.openTextDocument(uri);
  await vscode.window.showTextDocument(doc);
}

async function input(prompt: string, value = ""): Promise<string | null> {
  const answer = await vscode.window.showInputBox({ prompt, value });
  return answer === undefined ? null : answer.trim();
}

export function registerFileCommands(): void {
  const bridge = () => getBridge();
  const run = (id: string, fn: () => Promise<void>) => {
    vscode.commands.registerCommand(id, async () => {
      try {
        await fn();
      } catch (e) {
        await vscode.window.showErrorMessage(message(e));
      }
    });
  };

  run("forge.file.newFile", async () => {
    const rel = await input("New file path (project-relative)");
    if (!rel) return;
    await bridge().fsCreateFile(rel);
    await refreshExplorer();
    await openRel(rel);
  });

  run("forge.file.newFolder", async () => {
    const rel = await input("New folder path (project-relative)");
    if (!rel) return;
    await bridge().fsCreateDir(rel);
    await refreshExplorer();
  });

  run("forge.file.rename", async () => {
    const current = await activeRel();
    if (!current) throw new Error("Open a file to rename it");
    const to = await input("Rename to", current);
    if (!to || to === current) return;
    await bridge().fsRename(current, to);
    await refreshExplorer();
    await openRel(to);
  });

  run("forge.file.delete", async () => {
    const current = await activeRel();
    if (!current) throw new Error("Open a file to delete it");
    try {
      await bridge().fsDelete(current, false);
    } catch (e) {
      if (!message(e).includes("confirm permanent delete")) throw e;
      const answer = await vscode.window.showWarningMessage(
        `Move to trash failed for ${current}. Delete permanently?`,
        { modal: true },
        "Delete permanently",
      );
      if (answer !== "Delete permanently") return;
      await bridge().fsDelete(current, true);
    }
    await refreshExplorer();
  });

  run("forge.file.copy", async () => {
    const current = await activeRel();
    if (!current) throw new Error("Open a file to copy it");
    const to = await input("Copy to", `${current}.copy`);
    if (!to) return;
    await bridge().fsCopy(current, to);
    await refreshExplorer();
  });

  run("forge.file.reveal", async () => {
    const current = (await activeRel()) ?? "";
    await bridge().fsReveal(current);
  });

  run("forge.file.save", async () => {
    await vscode.commands.executeCommand("workbench.action.files.save");
  });
}
