import type {
  ArchGraph,
  Conflict,
  ContextStatus,
  FileDiff,
  PendingFile,
  ProcessInfo,
  ProviderConfig,
  SessionInfo,
  Settings,
  Snapshot,
  TranscriptItem,
} from "@/types/protocol";

const now = Date.now();

const routesContent = `import { Router } from 'express';
import { createOrder, listOrders, cancelOrder } from './orders';

export const router = Router();

// Create a new order
router.post('/orders', async (req, res) => {
  const order = await createOrder(req.body);
  res.status(201).json(order);
});

// List orders (supports ?status=)
router.get('/orders', async (req, res) => {
  res.json(await listOrders(req.query.status as string));
});

// Cancel an order
router.delete('/orders/:id', async (req, res) => {
  await cancelOrder(req.params.id);
  res.status(204).end();
});
`;

const ordersOriginal = `import { db } from '../db/schema';

export async function createOrder(data: any) {
  return db.orders.insert(data);
}

export async function getOrders() {
  return db.orders.all();
}
`;

const ordersProposed = `import { db } from '../db/schema';

export async function createOrder(data: any) {
  return db.orders.insert(data);
}

export async function listOrders(status?: string) {
  return db.orders.find(status ? { status } : {});
}

export async function cancelOrder(id: string) {
  return db.orders.update(id, { status: 'cancelled' });
}
`;

export const sessionArchitect: SessionInfo = {
  id: "s-arch",
  name: "Architect",
  role: "architect",
  state: "running",
  model: "deepseek-v4-pro",
  provider: "deepseek",
  progress: 0.6,
  stepLabel: "Step 3 of 4",
  startedAt: now - 72_000,
};
export const sessionBackend: SessionInfo = {
  id: "s-back",
  name: "Backend",
  role: "backend",
  state: "queued",
  model: "deepseek-flash",
  provider: "deepseek",
  progress: 0,
  stepLabel: "Waiting on Architect",
  startedAt: now - 5_000,
};
export const sessionTests: SessionInfo = {
  id: "s-tests",
  name: "Tests",
  role: "tests",
  state: "idle",
  model: "deepseek-flash",
  provider: "deepseek",
  progress: 0,
  stepLabel: "",
  startedAt: now - 1_000,
};

export const conflictArch: Conflict = {
  id: "c-arch-1",
  sessionId: "s-arch",
  ruleSource: "ARCHITECTURE.md",
  rule: "handlers → business logic → db",
  description:
    "Proposal breaks a rule in ARCHITECTURE.md: handlers → business logic → db. The agent wants handlers in orders.ts to call the db directly.",
  evidence: ["src/api/orders.ts:3"],
  proposedFlow: [
    "Skip a service layer for now (3 simple CRUD calls)",
    "Call db.orders from handlers",
    "Extract a service when logic grows",
  ],
  reasoning: "Fewer files, but it breaks layering and the Tests agent would need db mocks.",
  status: "open",
  createdAt: now - 30_000,
};

export const pending: PendingFile[] = [
  {
    path: "src/api/routes.ts",
    kind: "new",
    status: "pending",
    sessionId: "s-arch",
    originalHash: null,
    proposedHash: "routefile-hash",
    additions: 24,
    deletions: 0,
    mentionedInSummary: true,
  },
  {
    path: "src/api/orders.ts",
    kind: "modified",
    status: "pending",
    sessionId: "s-arch",
    originalHash: "orders-orig-hash",
    proposedHash: "orders-new-hash",
    additions: 8,
    deletions: 2,
    mentionedInSummary: false,
  },
];

export const transcriptArchitect: TranscriptItem[] = [
  {
    type: "contextLoaded",
    id: "t-ctx",
    files: ["AGENTS.md", "skills.md", "ARCHITECTURE.md", "conventions.md"],
    tokens: 2100,
    ts: now - 71_000,
  },
  {
    type: "userMessage",
    id: "t-u1",
    text: "Add a REST layer for orders: create, list, cancel. Use the existing schema and keep handlers thin.",
    ts: now - 70_000,
  },
  {
    type: "agentMessage",
    id: "t-a1",
    text:
      "I'll split this into routing, handlers and persistence. Plan:\n1. Read schema.ts\n2. Create routes.ts\n3. Update orders.ts handlers\n4. Delegate tests to the Tests agent",
    ts: now - 69_000,
  },
  {
    type: "toolCall",
    id: "t-tc1",
    name: "read_file",
    summary: "src/db/schema.ts",
    status: "ok",
    durationMs: 100,
    ts: now - 68_000,
  },
  {
    type: "reviewRequest",
    id: "t-rr1",
    path: "src/api/routes.ts",
    additions: 24,
    deletions: 0,
    kind: "new",
    ts: now - 60_000,
  },
  {
    type: "reviewRequest",
    id: "t-rr2",
    path: "src/api/orders.ts",
    additions: 8,
    deletions: 2,
    kind: "modified",
    ts: now - 59_000,
  },
  {
    type: "conflictRaised",
    id: "t-cr1",
    conflictId: "c-arch-1",
    ts: now - 30_000,
  },
];

export const contextStatus: ContextStatus = {
  files: [
    { name: "AGENTS.md", path: "context/AGENTS.md", order: 0, enabled: true, loaded: true },
    { name: "skills.md", path: "context/skills.md", order: 1, enabled: true, loaded: true },
    {
      name: "ARCHITECTURE.md",
      path: "context/ARCHITECTURE.md",
      order: 2,
      enabled: true,
      loaded: true,
    },
    {
      name: "conventions.md",
      path: "context/conventions.md",
      order: 3,
      enabled: true,
      loaded: true,
    },
  ],
  allLoaded: true,
  tokens: 2100,
  mode: "hard",
};

export const arch: ArchGraph = {
  nodes: [
    { id: "api", label: "api", kind: "layer", status: "modified", path: null },
    { id: "handlers", label: "handlers", kind: "layer", status: "unchanged", path: null },
    { id: "db", label: "db", kind: "layer", status: "unchanged", path: null },
    { id: "tests", label: "tests", kind: "layer", status: "planned", path: null },
  ],
  edges: [
    { from: "api", to: "handlers" },
    { from: "handlers", to: "db" },
  ],
};

export const processes: ProcessInfo[] = [
  {
    id: "p-dev",
    label: "npm run dev",
    command: "npm run dev",
    state: "running",
    port: 3000,
    errorCount: 0,
    startedAt: now - 120_000,
  },
  {
    id: "p-tsc",
    label: "tsc --watch",
    command: "tsc --watch",
    state: "running",
    port: null,
    errorCount: 1,
    startedAt: now - 120_000,
  },
];

export const providers: ProviderConfig[] = [
  {
    id: "deepseek",
    name: "DeepSeek",
    kind: "openai",
    baseUrl: "https://api.deepseek.com",
    headers: {},
    models: [
      {
        id: "deepseek-flash",
        name: "DeepSeek Flash",
        contextWindow: 1_000_000,
        supportsTools: true,
        supportsReasoning: true,
      },
      {
        id: "deepseek-v4-pro",
        name: "DeepSeek V4 Pro",
        contextWindow: 1_000_000,
        supportsTools: true,
        supportsReasoning: true,
      },
    ],
    apiKeySet: true,
  },
  {
    id: "anthropic",
    name: "Anthropic",
    kind: "anthropic",
    baseUrl: "https://api.anthropic.com",
    headers: {},
    models: [],
    apiKeySet: false,
  },
];

export const settings: Settings = {
  provider: "deepseek",
  providers,
  models: {
    architect: { provider: "deepseek", model: "deepseek-v4-pro" },
    builder: { provider: "deepseek", model: "deepseek-flash" },
  },
  reasoning: { architect: "high", builder: "off" },
  sessionBudgetUsd: 5.0,
  gateMode: "hard",
  rereadContext: true,
  approveShellCommands: true,
  protectedPaths: ["src/db/schema.ts"],
  editor: { fontSize: 13, wordWrap: false, defaultView: "changes" },
  terminal: { defaultProfile: "" },
  theme: "materialDark",
};

export function initialSnapshot(): Snapshot {
  return {
    projectRoot: "/home/you/orders-service",
    projectName: "orders-service",
    git: { branch: "main", dirty: true },
    sessions: [sessionArchitect, sessionBackend, sessionTests],
    transcripts: {
      "s-arch": transcriptArchitect.map((it) => ({ ...it })),
      "s-back": [],
      "s-tests": [],
    },
    pending: pending.map((p) => ({ ...p })),
    conflicts: [{ ...conflictArch }],
    processes: processes.map((p) => ({ ...p })),
    errors: [
      {
        id: "e-1",
        source: "agent",
        title: "Agent error · Backend",
        detail: "Tool call failed: could not parse schema.ts",
        sessionId: "s-back",
        processId: null,
        ts: now - 40_000,
      },
      {
        id: "e-2",
        source: "terminal",
        title: "Terminal · tsc",
        detail: "TS2345 orders.ts:4",
        sessionId: null,
        processId: "p-tsc",
        ts: now - 35_000,
      },
    ],
    usage: { inputTokens: 14_200, outputTokens: 4_200, costUsd: 0.21, estimated: false },
    context: contextStatus,
    settings,
    arch,
  };
}

export const fileContents: Record<string, string> = {
  "src/api/routes.ts": routesContent,
  "src/api/orders.ts": ordersProposed,
  "src/db/schema.ts":
    "export const db = {\n  orders: {\n    // id, customerId, total, status, createdAt\n  }\n};\n",
  "src/index.ts":
    "import express from 'express';\nimport { router } from './api/routes';\n\nconst app = express();\napp.use(express.json());\napp.use(router);\napp.listen(3000);\n",
  "package.json":
    '{\n  "name": "orders-service",\n  "version": "0.1.0",\n  "scripts": { "dev": "tsx watch src/index.ts" }\n}\n',
  "AGENTS.md":
    "# AGENTS.md\n\nYou are working on orders-service.\n- Read all context files before touching code.\n- Never edit db/schema.ts without asking.\n- Keep handlers thin; logic lives in services.\n",
  "skills.md":
    "# Skills\n\n- REST design: resource nouns, proper status codes\n- Testing: vitest, one file per module\n",
  "ARCHITECTURE.md":
    "# Architecture\n\napi/       routing\nhandlers   business logic\ndb/        persistence\n",
  "conventions.md":
    "# Conventions\n\n- TypeScript strict\n- No default exports\n- Errors via Result type\n",
};

export const originalContents: Record<string, string> = {
  "src/api/orders.ts": ordersOriginal,
};

export function mockDiffFor(path: string): FileDiff {
  const original = originalContents[path] ?? "";
  const proposed = fileContents[path] ?? "";
  const o = original.split("\n");
  const p = proposed.split("\n");
  const lines: FileDiff["lines"] = [];
  let additions = 0;
  let deletions = 0;
  let oldNo = 1;
  let newNo = 1;
  for (let i = 0; i < Math.max(o.length, p.length); i++) {
    const lo = o[i];
    const lp = p[i];
    if (lo === lp) {
      lines.push({ op: "context", oldNo, newNo, text: lo ?? "" });
      oldNo++;
      newNo++;
    } else {
      if (lo !== undefined) {
        lines.push({ op: "remove", oldNo, newNo: null, text: lo });
        deletions++;
        oldNo++;
      }
      if (lp !== undefined) {
        lines.push({ op: "add", oldNo: null, newNo, text: lp });
        additions++;
        newNo++;
      }
    }
  }
  return {
    path,
    original,
    proposed,
    proposedHash: `${path}-proposed-hash`,
    lines,
    additions,
    deletions,
  };
}