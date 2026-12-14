// Boots the VS Code workbench in Custom Views mode and attaches its parts to
// the DOM islands rendered by React.

import "@codingame/monaco-vscode-theme-defaults-default-extension";
import "@codingame/monaco-vscode-javascript-default-extension";
import "@codingame/monaco-vscode-typescript-basics-default-extension";
import "@codingame/monaco-vscode-json-default-extension";
import "@codingame/monaco-vscode-css-default-extension";
import "@codingame/monaco-vscode-html-default-extension";

import * as vscode from "vscode";
import "vscode/localExtensionHost";
import { initialize } from "@codingame/monaco-vscode-api";
import getConfigurationServiceOverride from "@codingame/monaco-vscode-configuration-service-override";
import getDialogsServiceOverride from "@codingame/monaco-vscode-dialogs-service-override";
import getExtensionServiceOverride from "@codingame/monaco-vscode-extensions-service-override";
import getExplorerServiceOverride from "@codingame/monaco-vscode-explorer-service-override";
import getBannerServiceOverride from "@codingame/monaco-vscode-view-banner-service-override";
import getStatusBarServiceOverride from "@codingame/monaco-vscode-view-status-bar-service-override";
import getTitleBarServiceOverride from "@codingame/monaco-vscode-view-title-bar-service-override";
import getKeybindingsServiceOverride from "@codingame/monaco-vscode-keybindings-service-override";
import getLanguagesServiceOverride from "@codingame/monaco-vscode-languages-service-override";
import getMarkersServiceOverride from "@codingame/monaco-vscode-markers-service-override";
import getModelServiceOverride from "@codingame/monaco-vscode-model-service-override";
import getNotificationsServiceOverride from "@codingame/monaco-vscode-notifications-service-override";
import getOutputServiceOverride from "@codingame/monaco-vscode-output-service-override";
import getQuickAccessServiceOverride from "@codingame/monaco-vscode-quickaccess-service-override";
import getScmServiceOverride from "@codingame/monaco-vscode-scm-service-override";
import getSearchServiceOverride from "@codingame/monaco-vscode-search-service-override";
import getTextmateServiceOverride from "@codingame/monaco-vscode-textmate-service-override";
import getThemeServiceOverride from "@codingame/monaco-vscode-theme-service-override";
import getViewsServiceOverride, {
  attachPart,
  Parts,
} from "@codingame/monaco-vscode-views-service-override";
import { registerFileSystemOverlay } from "@codingame/monaco-vscode-files-service-override";

import { fsStat, listStaged, reportError, reportReady, workspaceRoot } from "./bridge";
import { ReadOnlyFileSystemProvider, StagedFileSystemProvider } from "./fileProvider";

const workerUrls: Record<string, string> = {
  editorWorkerService: new URL(
    "monaco-editor/esm/vs/editor/editor.worker.js",
    import.meta.url,
  ).toString(),
  extensionHostWorkerMain: new URL(
    "@codingame/monaco-vscode-api/workers/extensionHost.worker",
    import.meta.url,
  ).toString(),
  TextMateWorker: new URL(
    "@codingame/monaco-vscode-textmate-service-override/worker",
    import.meta.url,
  ).toString(),
  LocalFileSearchWorker: new URL(
    "@codingame/monaco-vscode-search-service-override/worker",
    import.meta.url,
  ).toString(),
  OutputLinkDetectionWorker: new URL(
    "@codingame/monaco-vscode-output-service-override/worker",
    import.meta.url,
  ).toString(),
};

(window as unknown as { MonacoEnvironment: unknown }).MonacoEnvironment = {
  getWorkerUrl(_: unknown, label: string) {
    return workerUrls[label];
  },
  getWorkerOptions(_: unknown, label: string) {
    return { type: "module", name: label };
  },
};

let booted = false;
let root = "";

export async function bootWorkbench(onReady: (root: string) => void): Promise<void> {
  if (booted) {
    onReady(root);
    return;
  }
  booted = true;
  root = await workspaceRoot();
  const rootUri = vscode.Uri.file(root);

  const fileProvider = new ReadOnlyFileSystemProvider(root);
  const stagedProvider = new StagedFileSystemProvider();
  // Must exist before initialize(): the workspace folder is resolved through it.
  registerFileSystemOverlay(1, fileProvider);

  await initialize(
    {
      ...getExtensionServiceOverride({ enableWorkerExtensionHost: true }),
      ...getExplorerServiceOverride(),
      ...getBannerServiceOverride(),
      ...getStatusBarServiceOverride(),
      ...getTitleBarServiceOverride(),
      ...getModelServiceOverride(),
      ...getNotificationsServiceOverride(),
      ...getKeybindingsServiceOverride(),
      ...getTextmateServiceOverride(),
      ...getThemeServiceOverride(),
      ...getLanguagesServiceOverride(),
      ...getConfigurationServiceOverride(),
      ...getDialogsServiceOverride(),
      ...getOutputServiceOverride(),
      ...getMarkersServiceOverride(),
      ...getSearchServiceOverride(),
      ...getScmServiceOverride(),
      ...getQuickAccessServiceOverride({}),
      ...getViewsServiceOverride(),
    },
    document.body,
    {
      enableWorkspaceTrust: true,
      workspaceProvider: {
        trusted: true,
        async open() {
          return true;
        },
        workspace: { folderUri: rootUri },
      },
      productConfiguration: {
        nameShort: "Forge Workbench",
        nameLong: "Forge Workbench",
      },
      configurationDefaults: {
        "window.title": "Forge Workbench${separator}${activeEditorShort}",
        "workbench.startupEditor": "none",
      },
      developmentOptions: { logLevel: 1 },
    } as never,
    { userHome: vscode.Uri.file("/") } as never,
  );

  // The public vscode API is only usable after initialize() resolves.
  vscode.workspace.registerFileSystemProvider("forge-staged", stagedProvider, {
    isReadonly: false,
  });

  const attach = (part: Parts, id: string) => {
    const el = document.getElementById(id);
    if (!el) {
      void reportError(`missing container ${id} for ${part}`);
      return;
    }
    try {
      attachPart(part, el);
    } catch (e) {
      void reportError(`attachPart ${part} failed: ${String(e)}`);
    }
  };
  attach(Parts.TITLEBAR_PART, "wb-titlebar");
  attach(Parts.BANNER_PART, "wb-banner");
  attach(Parts.ACTIVITYBAR_PART, "wb-activity");
  attach(Parts.SIDEBAR_PART, "wb-sidebar");
  attach(Parts.EDITOR_PART, "wb-editor");
  attach(Parts.PANEL_PART, "wb-panel");
  attach(Parts.STATUSBAR_PART, "wb-status");
  attach(Parts.AUXILIARYBAR_PART, "wb-aux");

  window.addEventListener("resize", () => {
    // VSCode lays out on window resize; the tab switch fires this too.
  });

  await openInitialFile(root);
  const ready = Math.round(performance.now());
  console.log("FORGE_READY " + ready);
  await reportReady(ready);
  onReady(root);
}

async function openInitialFile(root: string): Promise<void> {
  for (const candidate of ["AGENTS.md", "README.md", "package.json"]) {
    try {
      await fsStat(candidate);
      await vscode.commands.executeCommand(
        "vscode.open",
        vscode.Uri.file(`${root.replace(/\/+$/, "")}/${candidate}`),
      );
      return;
    } catch {
      /* try the next candidate */
    }
  }
}

export async function openStagedDiff(path: string): Promise<void> {
  const staged = vscode.Uri.from({ scheme: "forge-staged", path: `/${path}` });
  const entry = (await listStaged()).find((f) => f.path === path);
  const empty = await vscode.workspace.openTextDocument({ content: "" });
  const left =
    entry?.kind === "new"
      ? empty.uri
      : vscode.Uri.file(`${root.replace(/\/+$/, "")}/${path}`);
  const right = entry?.kind === "deleted" ? empty.uri : staged;
  await vscode.commands.executeCommand(
    "vscode.diff",
    left,
    right,
    `${path} (staged)`,
  );
}

export function workbenchRoot(): string {
  return root;
}
