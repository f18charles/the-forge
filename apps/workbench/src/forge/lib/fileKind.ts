import type { PendingFile } from "@/types/protocol";

export type FileKind = "modified" | "new" | "deleted" | "plain";

/** What kind of pending change the active file has. */
export function fileKind(pending: PendingFile | undefined): FileKind {
  return pending ? pending.kind : "plain";
}
