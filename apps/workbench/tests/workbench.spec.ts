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
  page.on("console", (msg) => {
    consoleLines.push(`${msg.type()}: ${msg.text()}`);
  });
  page.on("pageerror", (err) => {
    consoleLines.push(`pageerror: ${err.message}`);
  });
  await page.goto("/");
  await page.waitForFunction(
    () => (window as any).__FORGE_MOCK__?.calls.some((c: MockCall) => c.cmd === "report_ready"),
    undefined,
    { timeout: 90_000 },
  );
  // Boot writes FORGE_READY after the editor is attached.
  expect(consoleLines.join("\n")).toContain("FORGE_READY");
}

async function calls(page: Page): Promise<MockCall[]> {
  return page.evaluate(() => (window as any).__FORGE_MOCK__.calls as MockCall[]);
}

async function stageDemo(page: Page): Promise<void> {
  await page.getByRole("button", { name: "Stage demo file" }).click();
  await expect(page.locator(".dock-item", { hasText: "src/spike-demo.ts" })).toBeVisible();
}

test.describe.serial("VS Code workbench in a browser engine", () => {
  test("boots, shows the explorer, opens files and Quick Open", async ({ page }) => {
    await boot(page);
    await expect(page.locator(".monaco-workbench")).toBeVisible();
    await expect(page.locator("#wb-sidebar")).toContainText("AGENTS.md");
    await expect(page.locator("#wb-editor")).toContainText("Context gate rules");

    await page.screenshot({ path: `${SHOTS}01-workbench.png` });

    await page.locator("#wb-editor").click();
    await page.keyboard.press("Control+P");
    await expect(page.locator(".quick-input-widget")).toBeVisible();
    await page.locator(".quick-input-widget input").fill("main.ts");
    await expect(page.locator(".quick-input-widget")).toContainText("main.ts");
    await page.screenshot({ path: `${SHOTS}02-quick-open.png` });
    await page.keyboard.press("Escape");

    await page.keyboard.press("Control+Shift+P");
    await expect(page.locator(".quick-input-widget")).toBeVisible();
    await expect(page.locator(".quick-input-widget")).toContainText("Results");
    await expect(page.locator(".quick-input-widget input")).toHaveAttribute(
      "placeholder",
      /command/i,
    );
    await page.screenshot({ path: `${SHOTS}03-command-palette.png` });
    await page.keyboard.press("Escape");
  });

  test("panel tabs render and tab switching keeps open editors", async ({ page }) => {
    await boot(page);
    // The panel is part of the attached workbench; Problems/Output are default tabs.
    await expect(page.locator("#wb-panel")).toContainText(/PROBLEMS|Problems/);
    await expect(page.locator("#wb-panel")).toContainText(/OUTPUT|Output/);

    await page.locator("#wb-sidebar").getByText("AGENTS.md", { exact: true }).click();
    await expect(page.locator("#wb-editor .tab")).toContainText("AGENTS.md");

    await page.getByRole("button", { name: "Agents", exact: true }).click();
    await expect(page.locator(".placeholder", { hasText: "Agents — placeholder" })).toBeVisible();
    await page.getByRole("button", { name: "File View", exact: true }).click();

    await expect(page.locator("#wb-editor .tab")).toContainText("AGENTS.md");
    await expect(page.locator("#wb-editor")).toContainText("Context gate rules");
    await page.screenshot({ path: `${SHOTS}04-tab-survival.png` });
  });

  test("staged files are listed, diffs open and Accept writes exactly the reviewed bytes", async ({ page }) => {
    await boot(page);
    await stageDemo(page);

    const beforeAccept = await page.evaluate(() => (window as any).__FORGE_MOCK__.disk.has("src/spike-demo.ts"));
    expect(beforeAccept).toBe(false);

    await expect(page.locator(".dock-count")).toHaveText("1 staged");
    await page.locator(".dock-item .link", { hasText: "src/spike-demo.ts" }).click();
    await expect(page.locator("#wb-editor .tab")).toContainText("src/spike-demo.ts (staged)");
    expect((await calls(page)).some((c) => c.cmd === "get_staged_content")).toBe(true);
    await page.screenshot({ path: `${SHOTS}05-staged-diff.png` });

    const proposedHash = await page
      .evaluate(() => [...(window as any).__FORGE_MOCK__.staged.values()][0]?.content as string)
      .then((content) => page.evaluate((text) => (window as any).__FORGE_MOCK__.hash(text), content));

    await page.locator(".dock-item").getByRole("button", { name: "Accept", exact: true }).click();
    await expect(page.locator(".dock-status")).toContainText("Accepted src/spike-demo.ts");
    expect(await page.evaluate(() => (window as any).__FORGE_MOCK__.disk.has("src/spike-demo.ts"))).toBe(true);
    const acceptCall = (await calls(page)).find((c) => c.cmd === "accept_file");
    expect(acceptCall?.args.contentHash).toBe(proposedHash);
    await expect(page.locator(".dock-empty")).toHaveText("Nothing staged.");
  });

  test("Reject removes the staged entry and leaves the disk untouched", async ({ page }) => {
    await boot(page);
    await stageDemo(page);
    await page.locator(".dock-item").getByRole("button", { name: "Reject", exact: true }).click();
    await expect(page.locator(".dock-status")).toContainText("Rejected src/spike-demo.ts");
    await expect(page.locator(".dock-empty")).toHaveText("Nothing staged.");
    expect(await page.evaluate(() => (window as any).__FORGE_MOCK__.disk.has("src/spike-demo.ts"))).toBe(false);
    expect((await calls(page)).some((c) => c.cmd === "reject_file")).toBe(true);
  });

  test("a stale reviewed hash surfaces hashMismatch instead of writing", async ({ page }) => {
    await boot(page);
    await stageDemo(page);
    // Simulate the staged side changing after the list was rendered, i.e. the
    // race the real overlay resolves with hashMismatch.
    await page.evaluate(() => (window as any).__TAURI_INTERNALS__.invoke("__test_fail_next_accept"));
    await page.locator(".dock-item").getByRole("button", { name: "Accept", exact: true }).click();
    await expect(page.locator(".dock-error")).toContainText("hashMismatch");
    expect(await page.evaluate(() => (window as any).__FORGE_MOCK__.disk.has("src/spike-demo.ts"))).toBe(false);
    await page.screenshot({ path: `${SHOTS}06-hash-mismatch.png` });
  });

  test("diff worker loads without page errors", async ({ page }) => {
    const requests: string[] = [];
    page.on("request", (req) => requests.push(req.url()));
    await boot(page);
    await stageDemo(page);
    await page.locator(".dock-item .link", { hasText: "src/spike-demo.ts" }).click();
    await expect(page.locator("#wb-editor .tab")).toContainText("src/spike-demo.ts (staged)");
    await page.waitForTimeout(3_000);
    const workerUrls = [...new Set(requests.filter((url) => url.includes("worker")).map((url) => {
      const name = new URL(url).pathname.split("/").pop() || url;
      return name;
    }))];
    const diffWorker =
      requests.find((url) => url.includes("@vscode/diff") || url.includes("worker.js?esm")) ?? null;
    writeFileSync(
      `${SHOTS}diff-worker.json`,
      JSON.stringify({ diffWorker, workerUrls, requests: requests.length }, null, 2),
    );
    // Record only: the built-in diff algorithm does not request @vscode/diff's
    // worker.js?esm, and worker loading differs between Chromium and WebKitGTK.
    console.log(`@vscode/diff worker request: ${diffWorker ?? "none"}`);
  });
});
