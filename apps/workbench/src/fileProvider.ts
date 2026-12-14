// Read-only `file:` provider over Tauri commands, plus the `forge-staged:`
// scheme used for the review diff. Writes to `file:` are refused by design.

import * as vscode from "vscode";
import {
  FileSystemProviderCapabilities,
  FileChangeType,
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
  fsCopy,
  fsCreateDir,
  fsDelete,
  fsReadDir,
  fsReadFile,
  fsRename,
  fsStat,
  fsWriteFile,
  formatError,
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

/** Writable `file:` provider for user actions (spec 13 W3). */
export class WritableFileSystemProvider
  implements IFileSystemProviderWithFileReadWriteCapability
{
  readonly capabilities =
    FileSystemProviderCapabilities.FileReadWrite |
    FileSystemProviderCapabilities.FileFolderCopy;
  private readonly openHashes = new Map<string, string>();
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

  async mkdir(resource: { path: string }): Promise<void> {
    const rel = toRelative(resource, this.root);
    await fsCreateDir(rel);
    this.changes.fire([{ type: FileChangeType.ADDED, resource: resource as never }]);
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
      const file = await fsReadFile(rel);
      this.openHashes.set(rel, file.hash);
      return encoder.encode(file.content);
    } catch (e) {
      const msg = formatError(e);
      if (msg.includes("Architecture tab")) {
        throw FileSystemProviderError.create(msg, FileSystemProviderErrorCode.NoPermissions);
      }
      throw notFound(rel);
    }
  }

  async writeFile(resource: { path: string }, content: Uint8Array): Promise<void> {
    const rel = toRelative(resource, this.root);
    const expected = this.openHashes.get(rel);
    try {
      const hash = await fsWriteFile(rel, decoder.decode(content), expected);
      this.openHashes.set(rel, hash);
      this.changes.fire([{ type: FileChangeType.UPDATED, resource: resource as never }]);
    } catch (e) {
      const msg = formatError(e);
      if (msg.includes("hashMismatch")) {
        await vscode.window.showErrorMessage(
          `Save conflict for ${rel}: ${msg}. Reopen the file to review the disk version.`,
        );
      }
      throw FileSystemProviderError.create(msg, FileSystemProviderErrorCode.Unknown);
    }
  }

  async delete(resource: { path: string }): Promise<void> {
    const rel = toRelative(resource, this.root);
    try {
      await fsDelete(rel, false);
    } catch (e) {
      const msg = formatError(e);
      if (!msg.includes("confirm permanent delete")) {
        throw FileSystemProviderError.create(msg, FileSystemProviderErrorCode.Unknown);
      }
      const answer = await vscode.window.showWarningMessage(
        `Move to trash failed for ${rel}. Delete permanently?`,
        { modal: true },
        "Delete permanently",
      );
      if (answer !== "Delete permanently") {
        throw FileSystemProviderError.create("delete cancelled", FileSystemProviderErrorCode.NoPermissions);
      }
      await fsDelete(rel, true);
    }
    this.openHashes.delete(rel);
    this.changes.fire([{ type: FileChangeType.DELETED, resource: resource as never }]);
  }

  async rename(from: { path: string }, to: { path: string }): Promise<void> {
    const relFrom = toRelative(from, this.root);
    const relTo = toRelative(to, this.root);
    await fsRename(relFrom, relTo);
    const hash = this.openHashes.get(relFrom);
    if (hash) {
      this.openHashes.delete(relFrom);
      this.openHashes.set(relTo, hash);
    }
    this.changes.fire([
      { type: FileChangeType.DELETED, resource: from as never },
      { type: FileChangeType.ADDED, resource: to as never },
    ]);
  }

  async copy(from: { path: string }, to: { path: string }): Promise<void> {
    await fsCopy(toRelative(from, this.root), toRelative(to, this.root));
    this.changes.fire([{ type: FileChangeType.ADDED, resource: to as never }]);
  }

  /** Called when the core watcher reports external changes. */
  notifyChanged(paths: string[]): void {
    const changes = paths
      .map((p) => ({
        type: FileChangeType.UPDATED,
        resource: { path: `${this.root.replace(/\/+$/, "")}/${p}` } as never,
      }));
    if (changes.length > 0) this.changes.fire(changes);
    for (const p of paths) this.openHashes.delete(p);
  }
}

export { WritableFileSystemProvider as ReadOnlyFileSystemProvider };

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
