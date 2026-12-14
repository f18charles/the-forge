// Read-only `file:` provider over Tauri commands, plus the `forge-staged:`
// scheme used for the review diff. Writes to `file:` are refused by design.

import * as vscode from "vscode";
import {
  FileSystemProviderCapabilities,
  FileSystemProviderError,
  FileSystemProviderErrorCode,
  FileType,
  type IFileChange,
  type IFileSystemProviderWithFileReadWriteCapability,
  type IStat,
  type IWatchOptions,
} from "@codingame/monaco-vscode-api/vscode/vs/platform/files/common/files";
import type { IDisposable } from "@codingame/monaco-vscode-api/vscode/vs/base/common/lifecycle";
import { Emitter } from "@codingame/monaco-vscode-api/vscode/vs/base/common/event";
import {
  fsReadDir,
  fsReadFile,
  fsStat,
  getStagedContent,
  listStaged,
  updatePendingFile,
} from "./bridge";

const encoder = new TextEncoder();
const decoder = new TextDecoder();

export function toRelative(uri: { path: string }, root: string): string {
  const path = uri.path.replace(/^\/+/, "");
  const normalizedRoot = root.replace(/^\/+/, "");
  if (path === normalizedRoot) return "";
  if (path.startsWith(normalizedRoot + "/")) {
    return path.slice(normalizedRoot.length + 1);
  }
  return path;
}

function notFound(path: string): FileSystemProviderError {
  return FileSystemProviderError.create(
    `not found: ${path}`,
    FileSystemProviderErrorCode.FileNotFound,
  );
}

/** Implements VSCode's internal read-write provider interface, read-only. */
export class ReadOnlyFileSystemProvider
  implements IFileSystemProviderWithFileReadWriteCapability
{
  readonly capabilities = FileSystemProviderCapabilities.FileReadWrite;
  readonly onDidChangeCapabilities = new Emitter<void>().event;
  private readonly changes = new Emitter<readonly IFileChange[]>();
  readonly onDidChangeFile = this.changes.event;
  openCount = 0;

  constructor(private readonly root: string) {}

  watch(_resource: unknown, _opts: IWatchOptions): IDisposable {
    return { dispose: () => undefined };
  }

  async stat(resource: { path: string }): Promise<IStat> {
    const rel = toRelative(resource, this.root);
    try {
      const s = await fsStat(rel);
      return {
        type: s.isDir ? FileType.Directory : FileType.File,
        ctime: 0,
        mtime: 0,
        size: s.size,
      };
    } catch {
      throw notFound(rel);
    }
  }

  async mkdir(): Promise<void> {
    throw FileSystemProviderError.create(
      "read-only spike provider",
      FileSystemProviderErrorCode.NoPermissions,
    );
  }

  async readdir(resource: { path: string }): Promise<[string, FileType][]> {
    const rel = toRelative(resource, this.root);
    const entries = await fsReadDir(rel);
    return entries.map((e) => [
      e.name,
      e.isDir ? FileType.Directory : FileType.File,
    ]) as [string, FileType][];
  }

  async readFile(resource: { path: string }): Promise<Uint8Array> {
    this.openCount += 1;
    const rel = toRelative(resource, this.root);
    try {
      return encoder.encode(await fsReadFile(rel));
    } catch {
      throw notFound(rel);
    }
  }

  async writeFile(): Promise<void> {
    throw FileSystemProviderError.create(
      "the spike file provider is read-only; writes go through the overlay",
      FileSystemProviderErrorCode.NoPermissions,
    );
  }

  async delete(): Promise<void> {
    throw FileSystemProviderError.create(
      "read-only spike provider",
      FileSystemProviderErrorCode.NoPermissions,
    );
  }

  async rename(): Promise<void> {
    throw FileSystemProviderError.create(
      "read-only spike provider",
      FileSystemProviderErrorCode.NoPermissions,
    );
  }
}

export class StagedFileSystemProvider implements vscode.FileSystemProvider {
  private readonly changes = new vscode.EventEmitter<vscode.FileChangeEvent[]>();
  readonly onDidChangeFile = this.changes.event;

  watch(): vscode.Disposable {
    return new vscode.Disposable(() => undefined);
  }

  private async find(rel: string) {
    const staged = await listStaged();
    return staged.find((f) => f.path === rel);
  }

  async stat(uri: vscode.Uri): Promise<vscode.FileStat> {
    const rel = toRelative(uri, "");
    if (!(await this.find(rel))) {
      throw vscode.FileSystemError.FileNotFound(rel);
    }
    return { type: vscode.FileType.File, ctime: 0, mtime: 0, size: 0 };
  }

  async readDirectory(): Promise<[string, vscode.FileType][]> {
    const staged = await listStaged();
    return staged.map((f) => [f.path.split("/").pop()!, vscode.FileType.File]);
  }

  async readFile(uri: vscode.Uri): Promise<Uint8Array> {
    const rel = toRelative(uri, "");
    return encoder.encode(await getStagedContent(rel));
  }

  /** Editing the staged side updates the overlay and invalidates the old hash. */
  async writeFile(uri: vscode.Uri, content: Uint8Array): Promise<void> {
    const rel = toRelative(uri, "");
    await updatePendingFile(rel, decoder.decode(content));
    this.changes.fire([{ type: vscode.FileChangeType.Changed, uri }]);
  }

  async delete(): Promise<void> {
    throw vscode.FileSystemError.NoPermissions("reject staged files instead");
  }

  async rename(): Promise<void> {
    throw vscode.FileSystemError.NoPermissions("reject staged files instead");
  }

  async createDirectory(): Promise<void> {
    throw vscode.FileSystemError.NoPermissions("not supported");
  }
}
