import { afterEach, describe, expect, it } from "vitest";
import "@testing-library/jest-dom/vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { useAppStore } from "@/store/useAppStore";
import { fileKind } from "@/lib/fileKind";
import FileToolbar from "@/components/files/FileToolbar";
import type { FileDiff, PendingFile } from "@/types/protocol";

function pending(kind: PendingFile["kind"]): PendingFile {
  return {
    path: "src/api/routes.ts",
    kind,
    status: "pending",
    sessionId: "s1",
    originalHash: "a",
    proposedHash: "b",
    additions: 4,
    deletions: 2,
    mentionedInSummary: true,
  };
}

const diff: FileDiff = {
  path: "src/api/routes.ts",
  original: "a\n",
  proposed: "b\n",
  proposedHash: "b",
  lines: [],
  additions: 4,
  deletions: 2,
};

function seed(kind: PendingFile["kind"] | "plain") {
  useAppStore.setState({
    activeFile: "src/api/routes.ts",
    pending: kind === "plain" ? [] : [pending(kind)],
    diffCache: kind === "modified" ? { "src/api/routes.ts": diff } : {},
    fileViewByPath: { "src/api/routes.ts": "edit" },
  });
}

afterEach(() => {
  cleanup();
  useAppStore.setState({ activeFile: null, pending: [], diffCache: {}, fileViewByPath: {} });
});

describe("fileKind", () => {
  it("returns plain without a pending file", () => {
    expect(fileKind(undefined)).toBe("plain");
  });
  it("returns the pending kind", () => {
    expect(fileKind(pending("new"))).toBe("new");
    expect(fileKind(pending("modified"))).toBe("modified");
    expect(fileKind(pending("deleted"))).toBe("deleted");
  });
});

describe("FileToolbar", () => {
  it("modified shows the Edit/Changes toggle and diff stats", () => {
    seed("modified");
    render(<FileToolbar kind="modified" />);
    expect(screen.getByText("Edit")).toBeInTheDocument();
    expect(screen.getByText("Changes")).toBeInTheDocument();
    expect(screen.getByText("vs. original")).toBeInTheDocument();
    expect(screen.getByText("+4")).toBeInTheDocument();
    expect(screen.getByText("−2")).toBeInTheDocument();
  });

  it("new shows the NEW FILE pill and no toggle", () => {
    seed("new");
    render(<FileToolbar kind="new" />);
    expect(screen.getByText("NEW FILE")).toBeInTheDocument();
    expect(screen.queryByText("Edit")).not.toBeInTheDocument();
    expect(screen.queryByText("Changes")).not.toBeInTheDocument();
    expect(screen.getByText("every line is an addition")).toBeInTheDocument();
  });

  it("deleted shows the DELETED pill and no toggle", () => {
    seed("deleted");
    render(<FileToolbar kind="deleted" />);
    expect(screen.getByText("DELETED")).toBeInTheDocument();
    expect(screen.queryByText("Edit")).not.toBeInTheDocument();
    expect(screen.getByText("file will be removed")).toBeInTheDocument();
  });

  it("plain shows no toggle and no stats", () => {
    seed("plain");
    render(<FileToolbar kind="plain" />);
    expect(screen.getByText("no pending changes")).toBeInTheDocument();
    expect(screen.queryByText("Edit")).not.toBeInTheDocument();
    expect(screen.queryByText(/^\+/)).not.toBeInTheDocument();
  });
});
