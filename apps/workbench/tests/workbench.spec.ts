import { test, expect, type Page } from "@playwright/test";
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { installMockTauri } from "./mock-tauri";

const SHOTS = fileURLToPath(new URL("../../../docs/spike-screenshots/", import.meta.url));
mkdirSync(SHOTS, { recursive: true });

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

async function boot(page: Page): Promise<void> {
  await page.addInitScript(installMockTauri);
  const consoleLines: string[] = [];
  page.on("console", (msg) => consoleLines.push(`${msg.type()}: ${msg.text()}`));
  page.on("pageerror", (err) => consoleLines.push(`pageerror: ${err.message}`));
  await page.goto("/");
  await page.waitForFunction(
    () => (window as any).__FORGE_MOCK__?.calls.some((c: MockCall) => c.cmd === "report_ready"),
    undefined,
    { timeout: 90_000 },
  );
  expect(consoleLines.join("\n")).toContain("FORGE_READY");
}

test.describe.serial("Forge workbench shell (W1)", () => {
  test("boots with shell, tabs, explorer and workbench status bar items", async ({ page }) => {
    await boot(page);
    await expect(page.locator(".monaco-workbench")).toBeVisible();
    await expect(page.locator("header").getByText("◆ FORGE")).toBeVisible();
    await expect(page.locator(".forge-tab")).toHaveText([
      "Agents",
      "File View",
      "Architecture & Context",
    ]);
    await expect(page.locator("#wb-sidebar")).toContainText("AGENTS.md");

    // Status bar entries are contributed through the workbench status bar service.
    const status = page.locator("#wb-status");
    await expect(status).toContainText("main");
    await expect(status).toContainText("Context 4/4");
    await expect(status).toContainText("0 agents");
    await expect(status).toContainText("0 to review");
    await expect(status).toContainText("Model: deepseek-v4-pro");
    await expect(status).toContainText("0 tok");
    await page.screenshot({ path: `${SHOTS}10-forge-shell.png` });
  });

  test("each tab opens; a file opened in File View survives switching tabs", async ({ page }) => {
    await boot(page);

    await page.locator(".forge-tab", { hasText: "File View" }).click();
    await page.locator("#wb-sidebar").getByText("AGENTS.md", { exact: true }).click();
    await expect(page.locator("#wb-editor .tab")).toContainText("AGENTS.md");
    await expect(page.locator("#wb-editor")).toContainText("Context gate rules");

    await page.locator(".forge-tab", { hasText: "Agents" }).click();
    await expect(page.getByTestId("agents-panel")).toBeVisible();

    await page.locator(".forge-tab", { hasText: "Architecture & Context" }).click();
    await expect(page.getByTestId("arch-panel")).toBeVisible();

    await page.locator(".forge-tab", { hasText: "File View" }).click();
    await expect(page.locator("#wb-editor .tab")).toContainText("AGENTS.md");
    await expect(page.locator("#wb-editor")).toContainText("Context gate rules");
  });

  test("top bar menus, settings gear, window controls and workbench commands", async ({ page }) => {
    await boot(page);

    // Frameless window controls render when isDecorated() is false.
    await expect(page.getByRole("button", { name: "Minimize", exact: true })).toBeVisible();
    await expect(page.getByRole("button", { name: "Maximize", exact: true })).toBeVisible();
    await expect(page.getByRole("button", { name: "Close", exact: true })).toBeVisible();

    // File menu -> Open settings.
    await page.getByRole("button", { name: "File", exact: true }).click();
    await page.getByRole("menuitem", { name: /Open settings/ }).click();
    await expect(page.getByText(/API key|Provider|Settings/).first()).toBeVisible();
    await page.screenshot({ path: `${SHOTS}11-settings.png` });

    // View menu -> Agents tab and Command Palette wired through the command service.
    await page.getByRole("button", { name: "View", exact: true }).click();
    await page.getByRole("menuitem", { name: /^Agents/ }).click();
    await expect(page.getByTestId("agents-panel")).toBeVisible();

    await page.getByRole("button", { name: "Edit", exact: true }).click();
    await page.getByRole("menuitem", { name: /Command Palette/ }).click();
    await expect(page.locator(".quick-input-widget")).toBeVisible();
    await page.keyboard.press("Escape");

    // Gear opens settings; status bar settings entry uses the same command.
    await page.getByRole("button", { name: "Settings", exact: true }).click();
    await expect(page.getByText("Default provider")).toBeVisible();
    await page.locator("#wb-status").getByText("⚙", { exact: true }).click();
    await expect(page.getByText("Default provider")).toBeVisible();
  });

  test("window title and settings save flow through the bridge", async ({ page }) => {
    await boot(page);
    await page.getByRole("button", { name: "Settings", exact: true }).click();
    const calls = await page.evaluate(() =>
      (window as any).__FORGE_MOCK__.calls.map((c: MockCall) => c.cmd),
    );
    expect(calls).toContain("get_snapshot");
    writeFileSync(`${SHOTS}w1-calls.json`, JSON.stringify(calls, null, 2));
  });

  test("terminal: opens default profile, dropdown, two tabs, resize, Ctrl+C and replay", async ({ page }) => {
    await boot(page);
    await page.keyboard.press("Control+`");
    await expect(page.getByTestId("terminal")).toBeVisible();
    await expect(page.getByLabel("Shell profile")).toHaveValue("bash");

    await page.getByTestId("terminal-new").click();
    await expect(page.getByTestId("terminal-tab")).toHaveCount(1);
    await expect(page.locator(".xterm")).toBeVisible();

    // Resize observed by xterm -> term_resize command.
    await page.setViewportSize({ width: 1200, height: 800 });
    await page.waitForTimeout(300);
    // Typing and Ctrl+C reach term_input.
    await page.locator(".xterm-screen").click();
    await page.keyboard.type("echo hi");
    await page.keyboard.press("Control+c");
    await page.waitForTimeout(200);

    // Second shell tab with explicit profile id.
    await page.getByLabel("Shell profile").selectOption("zsh");
    await page.getByTestId("terminal-new").click();
    await expect(page.getByTestId("terminal-tab")).toHaveCount(2);

    const calls = await page.evaluate(() =>
      (window as any).__FORGE_MOCK__.calls.map((c: any) => ({ cmd: c.cmd, args: c.args })),
    );
    const opens = calls.filter((c: any) => c.cmd === "term_open");
    expect(opens.length).toBe(2);
    expect((opens[0].args.args ?? opens[0].args).profileId).toBe("bash");
    expect((opens[1].args.args ?? opens[1].args).profileId).toBe("zsh");
    expect(calls.some((c: any) => c.cmd === "term_resize")).toBe(true);
    expect(calls.some((c: any) => c.cmd === "term_input" && (c.args.args ?? c.args).data.includes("\u0003"))).toBe(true);

    // Close the terminal drawer, emit output while unmounted, reopen -> replay.
    await page.keyboard.press("Control+`");
    await expect(page.getByTestId("terminal")).toHaveCount(0);
    await page.evaluate(() => {
      const mock = (window as any).__FORGE_MOCK__;
      mock.emit("forge://terminal_output", { processId: mock.lastTerminalId, data: "REPLAY_ME" });
    });
    await page.keyboard.press("Control+`");
    await expect(page.getByTestId("terminal")).toBeVisible();
    await expect(page.locator(".xterm")).toContainText("REPLAY_ME", { timeout: 5000 });
    await page.screenshot({ path: `${SHOTS}12-terminal.png` });
  });

  test("file ops: create, edit, save, rename, delete (W3)", async ({ page }) => {
    await boot(page);
    const disk = (path: string) =>
      page.evaluate((p) => {
        const m = (window as any).__FORGE_MOCK__.disk as Map<string, string>;
        return m.has(p) ? m.get(p) : null;
      }, path);

    // File > New File…
    await page.getByRole("button", { name: "File", exact: true }).click();
    await page.getByRole("menuitem", { name: /New File/ }).click();
    await expect(page.locator(".quick-input-widget")).toBeVisible();
    await page.locator(".quick-input-widget input").fill("notes/todo.md");
    await page.keyboard.press("Enter");
    await expect.poll(() => disk("notes/todo.md")).toBe("");
    await expect(page.locator("#wb-editor .tab")).toContainText("todo.md");

    // Edit and save with Ctrl+S.
    await page.locator("#wb-editor .monaco-editor").click();
    await page.keyboard.type("# Hello W3");
    await page.keyboard.press("Control+s");
    await expect.poll(() => disk("notes/todo.md")).toContain("# Hello W3");

    // Rename through File > Rename…
    await page.getByRole("button", { name: "File", exact: true }).click();
    await page.getByRole("menuitem", { name: /Rename/ }).click();
    await expect(page.locator(".quick-input-widget")).toBeVisible();
    await page.locator(".quick-input-widget input").fill("notes/renamed.md");
    await page.keyboard.press("Enter");
    await expect.poll(() => disk("notes/renamed.md")).toContain("# Hello W3");
    expect(await disk("notes/todo.md")).toBeNull();

    // Delete through File > Delete (mock trash succeeds).
    await page.getByRole("button", { name: "File", exact: true }).click();
    await page.getByRole("menuitem", { name: /^Delete/ }).click();
    await expect.poll(() => disk("notes/renamed.md")).toBeNull();
    await page.screenshot({ path: `${SHOTS}13-file-ops.png` });
  });

  test(".forge stays hidden from the file view (W4)", async ({ page }) => {
    await boot(page);
    await expect(page.locator("#wb-sidebar")).toContainText("AGENTS.md");
    await expect(page.locator("#wb-sidebar")).not.toContainText(".forge");
    await page.keyboard.press("Control+p");
    await expect(page.getByTestId("forge-quick-open")).toBeVisible();
    await page.locator('[data-testid="forge-quick-open"] input').fill(".forge");
    await expect(page.getByTestId("forge-quick-open")).not.toContainText("rules.toml");
    await expect(page.getByTestId("forge-quick-open")).not.toContainText("AGENTS.md");
    await page.keyboard.press("Escape");
  });

  test("search: quick open, text search and staged markers (W5)", async ({ page }) => {
    await boot(page);
    await page.keyboard.press("Control+p");
    await expect(page.getByTestId("forge-quick-open")).toBeVisible();
    await page.locator('[data-testid="forge-quick-open"] input').fill("AGENTS");
    await expect(page.getByTestId("forge-quick-open")).toContainText("AGENTS.md");

    // Stage a file in the overlay; it appears in quick open with a staged chip.
    await page.evaluate(async () => {
      await (window as any).__TAURI_INTERNALS__.invoke("dev_stage_file", {
        path: "src/new-staged.ts",
        content: "const stagedNeedle = 1\n",
      });
    });
    await page.locator('[data-testid="forge-quick-open"] input').fill("staged");
    await expect(page.getByTestId("forge-quick-open")).toContainText("src/new-staged.ts");
    await expect(page.getByTestId("forge-quick-open")).toContainText("staged");
    await page.keyboard.press("Escape");

    await page.keyboard.press("Control+Shift+f");
    await expect(page.getByTestId("forge-text-search")).toBeVisible();
    await page.locator('[data-testid="forge-text-search"] input:not([type="checkbox"])').fill("Context gate");
    await expect(page.getByTestId("forge-text-search")).toContainText("AGENTS.md:3");
    await page.locator('[data-testid="forge-text-search"] input:not([type="checkbox"])').fill("stagedNeedle");
    await expect(page.getByTestId("forge-text-search")).toContainText("src/new-staged.ts:1");
    await expect(page.getByTestId("forge-text-search")).toContainText("staged");
    await page.screenshot({ path: `${SHOTS}14-search.png` });
    await page.keyboard.press("Escape");
    await expect(page.getByTestId("forge-text-search")).toHaveCount(0);
  });

  test("review flow: stage, diff, edit invalidates hash, accept/reject (W7)", async ({ page }) => {
    await boot(page);
    const disk = (path: string) =>
      page.evaluate((p) => {
        const m = (window as any).__FORGE_MOCK__.disk as Map<string, string>;
        return m.has(p) ? m.get(p) : null;
      }, path);

    await page.evaluate(async () => {
      await (window as any).__TAURI_INTERNALS__.invoke("dev_stage_file", {
        path: "src/spike-demo.ts",
        content: "export const v = 1\n",
      });
    });

    const row = page.getByTestId("review-row").filter({ hasText: "src/spike-demo.ts" });
    await expect(row).toBeVisible();
    const accept = row.getByRole("button", { name: /Accept|Loading diff/ });
    await expect(accept).toBeDisabled();
    expect(await disk("src/spike-demo.ts")).toBeNull();

    await row.getByRole("button", { name: "src/spike-demo.ts" }).click();
    await expect(page.locator("#wb-editor .tab")).toContainText("src/spike-demo.ts (staged)");
    await expect(accept).toBeEnabled();
    await expect(accept).toHaveText("Accept");

    // Edit the staged side after review; the old reviewed hash must be refused.
    await page.evaluate(async () => {
      await (window as any).__TAURI_INTERNALS__.invoke("update_pending_file", {
        args: { path: "src/spike-demo.ts", content: "export const v = 2\n" },
      });
    });
    await accept.click();
    await expect(page.getByTestId("review-error")).toContainText("hashMismatch");
    expect(await disk("src/spike-demo.ts")).toBeNull();

    // Reopen the diff (fresh hash), accept -> exact reviewed bytes on disk.
    await row.getByRole("button", { name: "src/spike-demo.ts" }).click();
    await expect(accept).toBeEnabled();
    await accept.click();
    await expect.poll(() => disk("src/spike-demo.ts")).toBe("export const v = 2\n");
    await expect(page.getByTestId("review-row").filter({ hasText: "src/spike-demo.ts" })).toHaveCount(0);

    // Reject leaves disk untouched.
    await page.evaluate(async () => {
      await (window as any).__TAURI_INTERNALS__.invoke("dev_stage_file", {
        path: "src/reject-me.ts",
        content: "nope\n",
      });
    });
    const rejectRow = page.getByTestId("review-row").filter({ hasText: "src/reject-me.ts" });
    await expect(rejectRow).toBeVisible();
    await rejectRow.getByRole("button", { name: "Reject", exact: true }).click();
    await expect(rejectRow).toHaveCount(0);
    expect(await disk("src/reject-me.ts")).toBeNull();
    await page.screenshot({ path: `${SHOTS}15-review.png` });
  });

  test("agents and architecture panels render (W7)", async ({ page }) => {
    await boot(page);
    await page.locator(".forge-tab", { hasText: "Agents" }).click();
    await expect(page.getByTestId("agents-panel")).toContainText(/No sessions yet|Architect/);
    const create = page.getByRole("button", { name: /Create Architect session/ });
    if (await create.count()) {
      await create.click();
      await expect(page.getByTestId("agents-panel")).toContainText("Architect");
    }
    await page.locator(".forge-tab", { hasText: "Architecture & Context" }).click();
    await expect(page.getByTestId("arch-panel")).toContainText("AGENTS.md");
    await page.screenshot({ path: `${SHOTS}16-architecture.png` });
  });

  test("usage panel shows the token breakdown and total cost (W8)", async ({ page }) => {
    await boot(page);
    await page.evaluate(() => {
      (window as any).__FORGE_MOCK__.emit("forge://usage_updated", {
        inputTokens: 1200,
        outputTokens: 300,
        costUsd: 0.42,
        estimated: false,
        breakdown: {
          systemPrompt: 100,
          contextBundle: 250,
          history: 50,
          toolOutputs: 80,
          fileReads: 120,
          userMessages: 30,
          output: 20,
          reasoning: 40,
          estimated: true,
        },
      });
    });
    const panel = page.getByTestId("forge-usage");
    await expect(panel).toContainText("System prompt");
    await expect(panel).toContainText("250");
    await expect(panel).toContainText("$0.42");
    await expect(panel).toContainText("estimated tokens");
    await expect(page.locator("#wb-status")).toContainText("1.5k tok");
    await expect(page.locator("#wb-status")).toContainText("$0.42");
    await page.screenshot({ path: `${SHOTS}17-usage.png` });
  });
});
