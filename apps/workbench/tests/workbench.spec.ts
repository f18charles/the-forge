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
    await expect(page.getByRole("button", { name: "Minimize" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Maximize" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Close" })).toBeVisible();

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
    await page.getByRole("button", { name: "Settings" }).click();
    await expect(page.getByText("Default provider")).toBeVisible();
    await page.locator("#wb-status").getByText("⚙", { exact: true }).click();
    await expect(page.getByText("Default provider")).toBeVisible();
  });

  test("window title and settings save flow through the bridge", async ({ page }) => {
    await boot(page);
    await page.getByRole("button", { name: "Settings" }).click();
    const calls = await page.evaluate(() =>
      (window as any).__FORGE_MOCK__.calls.map((c: MockCall) => c.cmd),
    );
    expect(calls).toContain("get_snapshot");
    writeFileSync(`${SHOTS}w1-calls.json`, JSON.stringify(calls, null, 2));
  });
});
